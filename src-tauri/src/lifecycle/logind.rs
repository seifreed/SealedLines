//! Vigilancia de sesión en Linux, sobre logind: encontrar la sesión propia,
//! seguir sus señales y retrasar la suspensión hasta haber revocado.
//!
//! Qué sesión se vigila lo decide [`choose_session`], sin bus: el bus solo
//! contesta a lo que se le pregunta ([`Sessions`]). También se compila en
//! las pruebas de macOS, que hablan con un logind de pega por una conexión
//! directa, sin bus del sistema.
use crate::session::reason;
use zbus::{OwnedFd, OwnedObjectPath};

const LOGIND: &str = "org.freedesktop.login1";
const MANAGER_PATH: &str = "/org/freedesktop/login1";
const MANAGER: &str = "org.freedesktop.login1.Manager";
const SESSION: &str = "org.freedesktop.login1.Session";
const USER: &str = "org.freedesktop.login1.User";
/// Variable con la que `pam_systemd` nombra la sesión de un proceso.
#[cfg(target_os = "linux")]
const SESSION_VARIABLE: &str = "XDG_SESSION_ID";
/// Nombre con el que logind resuelve la sesión de quien llama o, si su
/// proceso no pertenece a ninguna, la sesión gráfica de su usuario.
const AUTO_SESSION: &str = "auto";
/// Quién retrasa la suspensión y para qué, tal como lo enseña
/// `systemd-inhibit --list`.
const INHIBITOR_WHO: &str = "SealedLines";
const INHIBITOR_WHY: &str = "Cerrar el almacén antes de suspender";

/// Paso en el que falló la vigilancia de la sesión.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MonitorStep {
    /// Conectar con el bus del sistema.
    Connect,
    /// Encontrar la sesión propia.
    Session,
    /// Suscribirse a sus señales.
    Subscribe,
    /// El bus dejó de enviar señales.
    StreamEnded,
}
impl MonitorStep {
    /// Palabra fija para el diagnóstico.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Connect => "connect",
            Self::Session => "session",
            Self::Subscribe => "subscribe",
            Self::StreamEnded => "stream_ended",
        }
    }
}

/// Anota en qué paso falló la vigilancia, sin el texto del error del bus:
/// puede contener rutas del bus e identificadores de usuario.
fn monitor_failed(step: MonitorStep) -> MonitorStep {
    tracing::warn!(
        event_name = "session.monitor_failed",
        step = step.name(),
        "Falló la vigilancia de sesión"
    );
    step
}

/// Lo que logind dice de la sesión propia.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SessionSignal {
    /// El equipo va a suspenderse o acaba de volver.
    Sleep,
    /// Alguien pidió a logind bloquear la sesión (`loginctl lock-session`).
    Lock,
    /// La sesión es, o deja de ser, la activa.
    Active(bool),
    /// El escritorio dice que la pantalla está, o deja de estar, bloqueada.
    /// GNOME y KDE bloquean por su cuenta y lo anotan aquí: no pasan por
    /// la señal `Lock`.
    LockedHint(bool),
}

/// Por qué una señal de logind revoca la sesión, si la revoca: la persona
/// deja el equipo. Desbloquear o volver a ser la sesión activa no revoca.
pub(crate) fn revoking_signal(signal: SessionSignal) -> Option<&'static str> {
    match signal {
        SessionSignal::Sleep => Some(reason::SUSPEND),
        SessionSignal::Lock | SessionSignal::LockedHint(true) => Some(reason::SESSION_LOCK),
        SessionSignal::Active(false) => Some(reason::SESSION_INACTIVE),
        SessionSignal::Active(true) | SessionSignal::LockedHint(false) => None,
    }
}

/// Por dónde se encontró la sesión propia.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Route {
    /// La nombra el entorno del proceso (`XDG_SESSION_ID`).
    Named,
    /// logind la resolvió para quien llama (`GetSession("auto")`).
    Auto,
    /// Es la sesión gráfica del usuario (`User.Display`).
    Display,
}
impl Route {
    /// Palabra fija para el diagnóstico.
    fn name(self) -> &'static str {
        match self {
            Self::Named => "named",
            Self::Auto => "auto",
            Self::Display => "display",
        }
    }
}

/// Lo que hace falta saber de las sesiones para elegir la propia. Lo
/// contesta logind por el bus y, en las pruebas, una tabla.
pub(crate) trait Sessions {
    /// Ruta real del objeto de la sesión con ese identificador, si existe.
    async fn named(&self, id: &str) -> Option<OwnedObjectPath>;
    /// Ruta real de la sesión gráfica del usuario, si tiene una.
    async fn display(&self, uid: u32) -> Option<OwnedObjectPath>;
    /// Usuario al que pertenece la sesión.
    async fn owner(&self, session: &OwnedObjectPath) -> Option<u32>;
}

/// Elige la sesión que se vigila: la primera de estas que exista y sea del
/// usuario `uid`.
///
/// 1. La que nombra el entorno (`named`, de `XDG_SESSION_ID`): la sesión en
///    la que se lanzó la aplicación desde una terminal.
/// 2. La que logind resuelve para quien llama: la del proceso o, si no
///    pertenece a ninguna, la gráfica de su usuario. Es el caso de GNOME y
///    KDE con systemd, que lanzan las aplicaciones bajo `user@UID.service`,
///    fuera de toda sesión: `GetSessionByPID` falla para ellas.
/// 3. La sesión gráfica del usuario, preguntada directamente, para un
///    logind que no resuelva la anterior.
///
/// Ninguna vía se da por buena sin comprobar el dueño: un entorno heredado
/// de otra sesión o de otro usuario dejaría vigilando una sesión cuyo
/// bloqueo no es el de quien usa la aplicación. Siempre se devuelve la ruta
/// real del objeto, que es de donde salen las señales.
pub(crate) async fn choose_session(
    sessions: &impl Sessions,
    uid: u32,
    named: Option<&str>,
) -> Option<(Route, OwnedObjectPath)> {
    if let Some(id) = named.filter(|id| !id.is_empty())
        && let Some(path) = owned(sessions, uid, sessions.named(id).await).await
    {
        return Some((Route::Named, path));
    }
    if let Some(path) = owned(sessions, uid, sessions.named(AUTO_SESSION).await).await {
        return Some((Route::Auto, path));
    }
    let path = owned(sessions, uid, sessions.display(uid).await).await?;
    Some((Route::Display, path))
}

/// La sesión candidata, si pertenece a `uid`.
async fn owned(
    sessions: &impl Sessions,
    uid: u32,
    candidate: Option<OwnedObjectPath>,
) -> Option<OwnedObjectPath> {
    let path = candidate?;
    (sessions.owner(&path).await == Some(uid)).then_some(path)
}

/// logind en un bus: su gestor y la conexión para llegar a sus objetos.
struct Logind<'a> {
    connection: &'a zbus::Connection,
    manager: zbus::Proxy<'static>,
}
impl Logind<'_> {
    /// Un objeto de logind por su ruta.
    async fn object(
        &self,
        path: OwnedObjectPath,
        interface: &'static str,
    ) -> Option<zbus::Proxy<'static>> {
        zbus::Proxy::new(self.connection, LOGIND, path, interface)
            .await
            .ok()
    }
}
impl Sessions for Logind<'_> {
    async fn named(&self, id: &str) -> Option<OwnedObjectPath> {
        self.manager.call("GetSession", &(id,)).await.ok()
    }
    async fn display(&self, uid: u32) -> Option<OwnedObjectPath> {
        let user: OwnedObjectPath = self.manager.call("GetUser", &(uid,)).await.ok()?;
        let user = self.object(user, USER).await?;
        let (id, path): (String, OwnedObjectPath) = user.get_property("Display").await.ok()?;
        // Sin sesión gráfica logind contesta con un identificador vacío.
        (!id.is_empty()).then_some(path)
    }
    async fn owner(&self, session: &OwnedObjectPath) -> Option<u32> {
        let session = self.object(session.clone(), SESSION).await?;
        let (uid, _): (u32, OwnedObjectPath) = session.get_property("User").await.ok()?;
        Some(uid)
    }
}

/// Quién es la aplicación para logind.
pub(crate) struct Identity {
    /// Usuario con el que el bus conoce a esta conexión.
    pub(crate) uid: u32,
    /// Sesión que nombra el entorno del proceso, si nombra alguna.
    pub(crate) named: Option<String>,
}

/// Usuario de esta conexión, tal como lo ve el bus: el mismo con el que
/// logind resuelve la sesión de quien llama.
async fn own_uid(connection: &zbus::Connection) -> Option<u32> {
    let name = connection.unique_name()?.as_str();
    let bus = zbus::Proxy::new(
        connection,
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
    )
    .await
    .ok()?;
    bus.call("GetConnectionUnixUser", &(name,)).await.ok()
}

/// Pide a logind que espere a la aplicación antes de suspender. Mientras el
/// descriptor siga abierto, logind avisa (`PrepareForSleep`) y aguarda, con
/// su propio plazo, a que se suelte. Si logind lo niega la vigilancia sigue:
/// el aviso llega igual, pero la revocación puede ejecutarse al reanudar.
async fn delay_sleep(manager: &zbus::Proxy<'_>) -> Option<OwnedFd> {
    let request = ("sleep", INHIBITOR_WHO, INHIBITOR_WHY, "delay");
    let taken = manager.call("Inhibit", &request).await;
    if taken.is_err() {
        tracing::warn!(
            event_name = "session.sleep_delay_unavailable",
            "No se pudo retrasar la suspensión; el almacén podría cerrarse al reanudar"
        );
    }
    taken.ok()
}

/// Una señal de la sesión y, si es la de suspensión, hacia dónde va.
struct Heard {
    signal: SessionSignal,
    /// `Some(true)` al ir a suspender y `Some(false)` al volver.
    going_to_sleep: Option<bool>,
}
impl Heard {
    fn of(signal: SessionSignal) -> Self {
        Self {
            signal,
            going_to_sleep: None,
        }
    }
    /// El aviso de suspensión. Si no se entiende, cuenta como ir a
    /// suspender: se revoca y se suelta el retraso.
    fn sleep(message: &zbus::Message) -> Self {
        Self {
            signal: SessionSignal::Sleep,
            going_to_sleep: Some(message.body().deserialize::<bool>().unwrap_or(true)),
        }
    }
}

/// Sigue las señales de logind de la sesión propia en el bus del sistema.
/// Llama a `ready` cuando la vigilancia queda establecida y a `revoke` con
/// el motivo de cada señal que revoca ([`revoking_signal`]). Solo vuelve con
/// el paso que falló: que cualquiera de las fuentes deje de enviar es perder
/// la vigilancia.
#[cfg(target_os = "linux")]
pub(crate) async fn watch_linux(
    ready: impl Fn(),
    revoke: impl Fn(&'static str),
) -> Result<(), MonitorStep> {
    let named = std::env::var(SESSION_VARIABLE).ok();
    watch_bus(zbus::Connection::system(), named, ready, revoke).await
}

/// La vigilancia sobre el bus que `connecting` abra, para la sesión que el
/// entorno nombre (`named`). Sin bus, o si el bus no dice con qué usuario
/// conoce a esta conexión, no llega a establecerse.
async fn watch_bus(
    connecting: impl Future<Output = zbus::Result<zbus::Connection>>,
    named: Option<String>,
    ready: impl Fn(),
    revoke: impl Fn(&'static str),
) -> Result<(), MonitorStep> {
    let connection = connecting
        .await
        .map_err(|_| monitor_failed(MonitorStep::Connect))?;
    let uid = own_uid(&connection)
        .await
        .ok_or_else(|| monitor_failed(MonitorStep::Session))?;
    watch_on(&connection, Identity { uid, named }, ready, revoke).await
}

/// El gestor de logind y la sesión propia en una conexión, y por qué vía
/// se encontró.
async fn find_session(
    connection: &zbus::Connection,
    identity: &Identity,
) -> Result<(zbus::Proxy<'static>, zbus::Proxy<'static>, Route), MonitorStep> {
    let manager = zbus::Proxy::new(connection, LOGIND, MANAGER_PATH, MANAGER)
        .await
        .map_err(|_| monitor_failed(MonitorStep::Connect))?;
    let logind = Logind {
        connection,
        manager,
    };
    let (route, path) = choose_session(&logind, identity.uid, identity.named.as_deref())
        .await
        .ok_or_else(|| monitor_failed(MonitorStep::Session))?;
    let session = logind
        .object(path, SESSION)
        .await
        .ok_or_else(|| monitor_failed(MonitorStep::Session))?;
    Ok((logind.manager, session, route))
}

/// Todo lo que se oye de la sesión, en un solo flujo.
type Signals = futures_util::stream::BoxStream<'static, Result<Heard, MonitorStep>>;

/// Se suscribe a las señales del gestor y de la sesión. Cada fuente lleva
/// su final marcado: si una se agota, las demás no lo tapan.
async fn subscribe(
    manager: &zbus::Proxy<'static>,
    session: &zbus::Proxy<'static>,
) -> Result<Signals, MonitorStep> {
    use futures_util::{
        StreamExt,
        future::ready as now,
        stream::{once, select},
    };
    let sleep = manager
        .receive_signal("PrepareForSleep")
        .await
        .map_err(|_| monitor_failed(MonitorStep::Subscribe))?;
    let lock = session
        .receive_signal("Lock")
        .await
        .map_err(|_| monitor_failed(MonitorStep::Subscribe))?;
    // La primera lectura de una propiedad es la que suscribe a sus cambios
    // y la espera: se hace aquí, antes de dar la vigilancia por establecida,
    // para que un bloqueo inmediato no llegue antes que la suscripción.
    session
        .get_property::<bool>("LockedHint")
        .await
        .map_err(|_| monitor_failed(MonitorStep::Subscribe))?;
    let active = session.receive_property_changed::<bool>("Active").await;
    let locked = session.receive_property_changed::<bool>("LockedHint").await;
    let ended = || once(now(Err(MonitorStep::StreamEnded)));
    let sleep = sleep
        .map(|message| Ok(Heard::sleep(&message)))
        .chain(ended());
    let lock = lock
        .map(|_| Ok(Heard::of(SessionSignal::Lock)))
        .chain(ended());
    let active = active
        .then(|change| async move {
            let value = change.get().await.map_err(|_| MonitorStep::Session)?;
            Ok(Heard::of(SessionSignal::Active(value)))
        })
        .chain(ended());
    let locked = locked
        .then(|change| async move {
            let value = change.get().await.map_err(|_| MonitorStep::Session)?;
            Ok(Heard::of(SessionSignal::LockedHint(value)))
        })
        .chain(ended());
    Ok(select(select(sleep, lock), select(active, locked)).boxed())
}

/// La vigilancia sobre una conexión ya abierta con logind.
pub(crate) async fn watch_on(
    connection: &zbus::Connection,
    identity: Identity,
    ready: impl Fn(),
    revoke: impl Fn(&'static str),
) -> Result<(), MonitorStep> {
    use futures_util::StreamExt;
    let (manager, session, route) = find_session(connection, &identity).await?;
    let mut signals = subscribe(&manager, &session).await?;
    // Ya suscrita: un aviso de suspensión no puede llegar antes de tener
    // con qué atenderlo.
    let mut delay = delay_sleep(&manager).await;
    ready();
    monitor_established(route);
    loop {
        let heard = match signals.next().await {
            Some(Ok(heard)) => heard,
            Some(Err(step)) => return Err(monitor_failed(step)),
            None => return Err(monitor_failed(MonitorStep::StreamEnded)),
        };
        if let Some(reason) = revoking_signal(heard.signal) {
            revoke(reason);
        }
        match heard.going_to_sleep {
            // Tras revocar se deja suspender. `revoke` no vuelve hasta que
            // el almacén está cerrado o, si una acción tenía tomado el
            // controlador, hasta agotar su plazo de espera: solo entonces
            // puede cerrarse al reanudar, y consta como
            // `session.revoke_pending`.
            Some(true) => drop(delay.take()),
            // De vuelta: otro retraso para la próxima suspensión.
            Some(false) => delay = delay_sleep(&manager).await,
            None => {}
        }
    }
}

/// La vigilancia quedó establecida, y por qué vía se encontró la sesión.
/// La vía es una palabra fija: ni el identificador ni la ruta de la sesión
/// salen en el diagnóstico.
fn monitor_established(route: Route) {
    tracing::info!(
        event_name = "session.found",
        route = route.name(),
        "Sesión propia localizada en logind"
    );
    super::monitor_ready();
}

#[cfg(test)]
mod tests;
