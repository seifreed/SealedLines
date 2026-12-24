//! La sesión que se vigila en Linux: la elección, sin bus, y la vigilancia
//! entera contra un logind de pega por una conexión directa (sin bus del
//! sistema, así que corre igual en Linux y en macOS).
use super::*;
use crate::ipc::{Shared, reason};
use futures_util::StreamExt;
use sealedlines_diagnostics::testing::{capture, named};
use serde_json::Value;
use std::{
    collections::HashMap,
    io::Read,
    os::unix::net::UnixStream,
    sync::{
        Arc,
        mpsc::{Receiver, Sender, channel},
    },
    time::Duration,
};
use zbus::{Fd, ObjectPath, Structure, Variant};

const ME: u32 = 1000;
const OTHER: u32 = 1001;
const TERMINAL: &str = "/org/freedesktop/login1/session/_37";
const DESKTOP: &str = "/org/freedesktop/login1/session/_32";
const FOREIGN: &str = "/org/freedesktop/login1/session/c9";
const USER_PATH: &str = "/org/freedesktop/login1/user/_1000";
/// Margen para que una señal cruce la conexión.
const SOON: Duration = Duration::from_secs(10);

/// Ejecuta `work` hasta el final sin que la prueba pueda quedarse esperando:
/// corre en otro hilo y, si no termina dentro del margen, la prueba falla
/// diciendo en qué paso. Ninguna espera de estas pruebas carece de límite.
fn bounded<T: Send + 'static>(step: &str, work: impl Future<Output = T> + Send + 'static) -> T {
    let (done, finished) = channel();
    std::thread::spawn(move || {
        done.send(tauri::async_runtime::block_on(work)).ok();
    });
    match finished.recv_timeout(SOON) {
        Ok(result) => result,
        Err(_) => panic!("{step}: sin respuesta en {SOON:?}"),
    }
}

/// Los dos extremos de una conexión directa: el del logind de pega y el de
/// la vigilancia.
fn connected() -> (zbus::Connection, zbus::Connection) {
    let (ours, theirs) = UnixStream::pair().unwrap();
    let server = zbus::connection::Builder::unix_stream(ours)
        .server(zbus::Guid::generate())
        .p2p()
        .build();
    let client = zbus::connection::Builder::unix_stream(theirs).p2p().build();
    let joined = bounded("saludo de la conexión", async {
        futures_util::future::try_join(server, client).await
    });
    joined.unwrap()
}

fn path(text: &str) -> OwnedObjectPath {
    ObjectPath::try_from(text).unwrap().into()
}

/// Lo que un logind sabe de las sesiones.
#[derive(Clone, Default)]
struct Table {
    /// Identificador de sesión (o `auto`) y la ruta real que le corresponde.
    named: Vec<(&'static str, &'static str)>,
    /// Sesión gráfica del usuario.
    display: Option<&'static str>,
    /// Dueño de cada sesión.
    owners: Vec<(&'static str, u32)>,
    /// Niega el retraso de la suspensión, como un logind sin permiso para
    /// concederlo (el de un contenedor).
    refuses_delay: bool,
}
impl Table {
    fn session(&self, id: &str) -> Option<&'static str> {
        let found = self.named.iter().find(|(name, _)| *name == id)?;
        Some(found.1)
    }
    fn owner_of(&self, session: &str) -> Option<u32> {
        let found = self.owners.iter().find(|(path, _)| *path == session)?;
        Some(found.1)
    }
}
impl Sessions for Table {
    async fn named(&self, id: &str) -> Option<OwnedObjectPath> {
        self.session(id).map(path)
    }
    async fn display(&self, _: u32) -> Option<OwnedObjectPath> {
        self.display.map(path)
    }
    async fn owner(&self, session: &OwnedObjectPath) -> Option<u32> {
        self.owner_of(session.as_str())
    }
}
fn chosen(table: &Table, named: Option<&str>) -> Option<(Route, String)> {
    let found = tauri::async_runtime::block_on(choose_session(table, ME, named))?;
    Some((found.0, found.1.as_str().to_owned()))
}
/// Escritorio con systemd: la sesión gráfica es la 32 y una terminal de
/// texto abrió la 37; hay además una sesión de otra persona.
fn desktop() -> Table {
    Table {
        named: vec![("37", TERMINAL), ("32", DESKTOP), ("c9", FOREIGN)],
        display: Some(DESKTOP),
        owners: vec![(TERMINAL, ME), (DESKTOP, ME), (FOREIGN, OTHER)],
        refuses_delay: false,
    }
}

/// Lanzada desde una terminal, la sesión es la que nombra el entorno.
#[test]
fn session_named_by_the_environment_is_chosen_first() {
    let found = chosen(&desktop(), Some("37"));
    assert_eq!(found, Some((Route::Named, TERMINAL.to_owned())));
}

/// Auditoría 7, hallazgo 1: lanzada desde el menú de GNOME o KDE la
/// aplicación vive bajo `user@UID.service`, fuera de toda sesión, y el
/// entorno puede no nombrar ninguna. logind la resuelve para quien llama.
#[test]
fn session_resolved_by_logind_when_the_environment_names_none() {
    let mut logind = desktop();
    logind.named.push(("auto", DESKTOP));
    for named in [None, Some("")] {
        let found = chosen(&logind, named);
        assert_eq!(found, Some((Route::Auto, DESKTOP.to_owned())));
    }
}

/// Un logind que no resuelve la sesión de quien llama: queda la sesión
/// gráfica del usuario.
#[test]
fn display_session_of_the_user_is_the_last_resort() {
    let found = chosen(&desktop(), None);
    assert_eq!(found, Some((Route::Display, DESKTOP.to_owned())));
}

/// Un entorno heredado nombra una sesión que ya no existe, o la de otra
/// persona: no se vigila; se sigue con la siguiente vía.
#[test]
fn stale_or_foreign_session_in_the_environment_is_skipped() {
    for named in ["99", "c9"] {
        let found = chosen(&desktop(), Some(named));
        assert_eq!(found, Some((Route::Display, DESKTOP.to_owned())), "{named}");
    }
}

/// Ninguna vía da una sesión propia: no hay vigilancia, y sin ella el
/// núcleo no abre ningún almacén.
#[test]
fn no_session_of_the_user_means_no_watch() {
    let mut logind = desktop();
    logind.display = Some(FOREIGN);
    logind.named.push(("auto", FOREIGN));
    assert_eq!(chosen(&logind, Some("c9")), None);
    assert_eq!(chosen(&Table::default(), None), None);
}

/// Lo que el logind de pega cuenta a la prueba.
enum Told {
    /// Entregó un retraso de la suspensión; la prueba se queda el otro
    /// extremo para saber cuándo se suelta.
    Delay(UnixStream),
}

/// Lo que llega al logind de pega por su conexión. Hay que empezar a
/// escuchar antes de que la vigilancia pregunte nada: un mensaje que llega
/// sin nadie escuchando se pierde, y quien lo envió espera la respuesta para
/// siempre.
fn listen(connection: &zbus::Connection) -> zbus::MessageStream {
    zbus::MessageStream::from(connection)
}

/// Un logind de pega: contesta en `connection` como el de verdad a las
/// llamadas de `calls`, que son lo que la vigilancia pregunta, según `table`.
async fn serve(
    connection: zbus::Connection,
    mut calls: zbus::MessageStream,
    table: Table,
    told: Sender<Told>,
) {
    while let Some(Ok(call)) = calls.next().await {
        if call.message_type() != zbus::message::Type::MethodCall {
            continue;
        }
        let header = call.header();
        let member = header.member().map(|member| member.as_str().to_owned());
        let object = header.path().map(|path| path.as_str().to_owned());
        let answered = match member.as_deref().unwrap_or_default() {
            "GetSession" => {
                let (id,): (String,) = call.body().deserialize().unwrap();
                match table.session(&id) {
                    Some(session) => connection.reply(&header, &path(session)).await,
                    None => refuse(&connection, &header).await,
                }
            }
            "GetUser" => connection.reply(&header, &path(USER_PATH)).await,
            "Inhibit" if table.refuses_delay => refuse(&connection, &header).await,
            "Inhibit" => {
                let (ours, theirs) = UnixStream::pair().unwrap();
                told.send(Told::Delay(ours)).unwrap();
                let descriptor = Fd::from(std::os::fd::OwnedFd::from(theirs));
                connection.reply(&header, &descriptor).await
            }
            "GetAll" => {
                let all = properties(&table, object.as_deref().unwrap_or_default());
                connection.reply(&header, &all).await
            }
            "Get" => {
                let (_, name): (String, String) = call.body().deserialize().unwrap();
                let mut all = properties(&table, object.as_deref().unwrap_or_default());
                match all.remove(name.as_str()) {
                    Some(value) => connection.reply(&header, &value).await,
                    None => refuse(&connection, &header).await,
                }
            }
            _ => refuse(&connection, &header).await,
        };
        answered.unwrap();
    }
}
async fn refuse(
    connection: &zbus::Connection,
    header: &zbus::message::Header<'_>,
) -> zbus::Result<()> {
    let error = "org.freedesktop.login1.NoSuchSession";
    connection.reply_error(header, error, &"sintetico").await
}
/// Propiedades de un objeto del logind de pega: el usuario o una sesión.
fn properties(table: &Table, object: &str) -> HashMap<&'static str, Variant<'static>> {
    let mut all = HashMap::new();
    if object == USER_PATH {
        let display = match table.display {
            Some(session) => ("32".to_owned(), path(session)),
            None => (String::new(), path("/")),
        };
        all.insert("Display", Variant::from(Structure::from(display)));
    } else if let Some(uid) = table.owner_of(object) {
        let user = (uid, path(USER_PATH));
        all.insert("User", Variant::from(Structure::from(user)));
        all.insert("Active", Variant::from(true));
        all.insert("LockedHint", Variant::from(false));
    }
    all
}

/// La vigilancia de producción en marcha contra un logind de pega, lanzada
/// como en `lifecycle::start`: sobre el estado compartido del adaptador, que
/// es quien revoca.
struct Watched {
    /// El lado del logind de pega: desde aquí salen las señales.
    logind: zbus::Connection,
    /// Estado compartido que la vigilancia mantiene al día.
    shared: Arc<Shared>,
    /// Aviso de que la vigilancia quedó establecida.
    is_ready: Receiver<()>,
    /// Motivos de revocación, en orden.
    revoked: Receiver<&'static str>,
    told: Receiver<Told>,
    /// Lo que la vigilancia dejó en el registro, cuando termina.
    ended: Receiver<Vec<Value>>,
}
impl Watched {
    /// Arranca el logind de pega y la vigilancia, y espera a que esta
    /// quede establecida.
    fn start(table: Table, named: Option<&str>) -> Self {
        let watched = Self::launch(table, named);
        let ready = watched.is_ready.recv_timeout(SOON);
        ready.expect("vigilancia establecida");
        watched
    }
    /// Arranca el logind de pega y la vigilancia, sin esperar a nada.
    fn launch(table: Table, named: Option<&str>) -> Self {
        let (logind, connection) = connected();
        let (tell, told) = channel();
        let (serving, calls) = (logind.clone(), listen(&logind));
        std::thread::spawn(move || {
            tauri::async_runtime::block_on(serve(serving, calls, table, tell));
        });
        let (ready, is_ready) = channel();
        let (revoke, revoked) = channel();
        let (end, ended) = channel();
        let identity = Identity {
            uid: ME,
            named: named.map(str::to_owned),
        };
        // Ningún almacén se abre aquí: la carpeta no llega a crearse.
        let root = std::env::temp_dir().join("sealedlines-vigilancia-sin-almacenes");
        let shared = Arc::new(Shared::new(root, None));
        let watching = shared.clone();
        std::thread::spawn(move || {
            let ready = || {
                watching.set_monitor_ready(true);
                ready.send(()).ok();
            };
            let revoke = |reason| {
                watching.revoke_unannounced(reason);
                revoke.send(reason).ok();
            };
            let watch = watch_on(&connection, identity, ready, &revoke);
            let session = crate::lifecycle::watch_session(&watching, watch, &revoke);
            let ((), events) = capture(|| tauri::async_runtime::block_on(session));
            end.send(events).ok();
        });
        Self {
            logind,
            shared,
            is_ready,
            revoked,
            told,
            ended,
        }
    }
    /// logind deja de hablar: su extremo de la conexión se cierra.
    fn hang_up(&self) {
        let closed = self.logind.clone().close();
        bounded("cierre de la conexión", closed).unwrap();
    }
    /// Lo que la vigilancia dejó en el registro al terminar.
    fn log(&self) -> Vec<Value> {
        self.ended.recv_timeout(SOON).expect("vigilancia terminada")
    }
    fn emit<B>(&self, object: &str, interface: &str, signal: &str, body: B)
    where
        B: serde::Serialize + zbus::DynamicType + Send + Sync + 'static,
    {
        let logind = self.logind.clone();
        let (object, interface, signal) =
            (object.to_owned(), interface.to_owned(), signal.to_owned());
        let sent = bounded("envío de una señal", async move {
            let none = None::<&str>;
            logind
                .emit_signal(none, object, interface, signal, &body)
                .await
        });
        sent.unwrap();
    }
    /// El escritorio anota que la pantalla de `session` está bloqueada.
    fn lock_screen(&self, session: &str) {
        let changed = HashMap::from([("LockedHint", Variant::from(true))]);
        let properties = "org.freedesktop.DBus.Properties";
        let body = (SESSION, changed, Vec::<String>::new());
        self.emit(session, properties, "PropertiesChanged", body);
    }
    fn prepare_for_sleep(&self, starting: bool) {
        self.emit(MANAGER_PATH, MANAGER, "PrepareForSleep", starting);
    }
    fn next_revocation(&self) -> Option<&'static str> {
        self.revoked.recv_timeout(SOON).ok()
    }
    fn next_delay(&self) -> UnixStream {
        let Told::Delay(end) = self.told.recv_timeout(SOON).expect("retraso pedido");
        end
    }
}
/// Lo que se lee del extremo de la prueba sin esperar: nada todavía
/// (`None`), o el final porque el otro extremo se cerró (`Some(0)`).
fn peek(delay: &mut UnixStream) -> Option<usize> {
    delay.set_nonblocking(true).unwrap();
    delay.read(&mut [0u8; 1]).ok()
}
/// El otro extremo del retraso se cerró: quien lo tenía lo soltó.
fn released(delay: &mut UnixStream) -> bool {
    let deadline = std::time::Instant::now() + SOON;
    while std::time::Instant::now() < deadline {
        if peek(delay) == Some(0) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    false
}
/// El otro extremo sigue abierto.
fn held(delay: &mut UnixStream) -> bool {
    peek(delay).is_none()
}

/// Las tres vías, de punta a punta con el código de producción: la sesión
/// encontrada es la que revoca cuando su pantalla se bloquea, y las señales
/// salen de su ruta real.
#[test]
fn watch_follows_the_session_found_by_each_route() {
    let mut resolving = desktop();
    resolving.named.push(("auto", DESKTOP));
    for (logind, named, session) in [
        (desktop(), Some("37"), TERMINAL),
        (resolving, None, DESKTOP),
        (desktop(), None, DESKTOP),
    ] {
        let watched = Watched::start(logind, named);
        watched.lock_screen(session);
        assert_eq!(watched.next_revocation(), Some(reason::SESSION_LOCK));
        watched.emit(session, SESSION, "Lock", ());
        assert_eq!(watched.next_revocation(), Some(reason::SESSION_LOCK));
    }
}

/// El bloqueo de otra sesión, aunque sea del mismo usuario, no revoca.
#[test]
fn watch_ignores_the_lock_of_another_session() {
    let watched = Watched::start(desktop(), Some("37"));
    watched.lock_screen(DESKTOP);
    watched.lock_screen(TERMINAL);
    assert_eq!(watched.next_revocation(), Some(reason::SESSION_LOCK));
    assert!(watched.revoked.try_recv().is_err(), "una sola revocación");
}

/// Sin sesión propia la vigilancia no se establece y dice en qué paso.
/// Se lanza como las demás, en su hilo: si el logind de pega no contestara,
/// la prueba fallaría al agotar el margen en vez de esperar para siempre.
#[test]
fn watch_without_a_session_of_the_user_fails_at_the_session_step() {
    let watched = Watched::launch(Table::default(), None);
    let events = watched.log();
    let failed = named(&events, "session.monitor_failed");
    assert_eq!(failed.len(), 1, "{events:?}");
    assert_eq!(failed[0]["step"], MonitorStep::Session.name());
    assert!(watched.is_ready.try_recv().is_err());
}

/// Auditoría 7, hallazgo 5: la suspensión espera a la revocación. El
/// retraso se toma al establecer la vigilancia, se suelta después de
/// revocar y se vuelve a tomar al reanudar.
#[test]
fn sleep_is_delayed_until_the_session_is_revoked() {
    let watched = Watched::start(desktop(), Some("37"));
    let mut delay = watched.next_delay();
    assert!(held(&mut delay), "retraso tomado antes de cualquier aviso");
    watched.prepare_for_sleep(true);
    assert_eq!(watched.next_revocation(), Some(reason::SUSPEND));
    assert!(released(&mut delay), "soltado tras revocar");
    watched.prepare_for_sleep(false);
    let mut again = watched.next_delay();
    assert!(held(&mut again), "otro retraso para la próxima suspensión");
    watched.prepare_for_sleep(true);
    assert_eq!(watched.next_revocation(), Some(reason::SUSPEND));
    assert_eq!(watched.next_revocation(), Some(reason::SUSPEND));
    assert!(released(&mut again));
}

/// Auditoría 8, B6: logind deja de enviar señales. La vigilancia termina
/// en `StreamEnded`, y el arranque de producción apaga el testigo y revoca
/// con `monitor_lost`: sin vigilancia nadie avisaría del bloqueo.
#[test]
fn losing_the_signal_stream_ends_the_watch_and_revokes() {
    let watched = Watched::start(desktop(), Some("37"));
    assert!(watched.shared.monitor_is_ready());
    watched.hang_up();
    assert_eq!(watched.next_revocation(), Some(reason::MONITOR_LOST));
    assert!(!watched.shared.monitor_is_ready());
    let events = watched.log();
    let failed = named(&events, "session.monitor_failed");
    assert_eq!(failed.len(), 1, "{events:?}");
    assert_eq!(failed[0]["step"], MonitorStep::StreamEnded.name());
    assert_eq!(failed[0]["level"], "WARN");
    let revoked = named(&events, "session.revoked");
    assert_eq!(revoked.len(), 1);
    assert_eq!(revoked[0]["reason"], "monitor_lost");
}

/// Auditoría 8, B6: una vigilancia que no llega a establecerse también
/// revoca con `monitor_lost`, y el testigo nunca se enciende.
#[test]
fn watch_that_is_never_established_revokes_as_lost() {
    let watched = Watched::launch(Table::default(), None);
    assert_eq!(watched.next_revocation(), Some(reason::MONITOR_LOST));
    assert!(!watched.shared.monitor_is_ready());
    assert!(watched.is_ready.try_recv().is_err());
    let events = watched.log();
    assert_eq!(
        named(&events, "session.monitor_failed")[0]["step"],
        MonitorStep::Session.name()
    );
    assert!(named(&events, "session.monitor_ready").is_empty());
}

/// Auditoría 8, B6: logind niega el retraso de la suspensión, que es lo
/// observado en un contenedor. La vigilancia queda establecida y revoca
/// igual; solo queda anotado que el almacén podría cerrarse al reanudar.
#[test]
fn denied_sleep_delay_keeps_the_watch_running() {
    let mut logind = desktop();
    logind.refuses_delay = true;
    let watched = Watched::start(logind, Some("37"));
    assert!(watched.shared.monitor_is_ready());
    watched.lock_screen(TERMINAL);
    assert_eq!(watched.next_revocation(), Some(reason::SESSION_LOCK));
    watched.prepare_for_sleep(true);
    assert_eq!(watched.next_revocation(), Some(reason::SUSPEND));
    assert!(watched.told.try_recv().is_err(), "ningún retraso concedido");
    watched.hang_up();
    let events = watched.log();
    let unavailable = named(&events, "session.sleep_delay_unavailable");
    assert_eq!(unavailable.len(), 1, "{events:?}");
    assert_eq!(unavailable[0]["level"], "WARN");
    assert_eq!(named(&events, "session.monitor_ready").len(), 1);
}
