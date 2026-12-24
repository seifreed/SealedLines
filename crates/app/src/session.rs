//! Sesión: abrir o crear el almacén de un modo, frase de coacción y borrado
//! de pánico. Aquí están las reglas: qué frase se acepta, cuándo una frase
//! destruye en lugar de abrir, qué se destruye, en qué orden y qué constancia
//! queda, y que sin vigilancia de sesión no se abre ninguno. Los puertos
//! solo ofrecen las operaciones sueltas.
//!
//! Nada de lo que toca a la frase de coacción deja constancia en el
//! diagnóstico: ni configurarla, ni retirarla, ni usarla. Solo el borrado de
//! pánico voluntario se anuncia.
use super::{
    LOG_TARGET,
    error::{AppError, Confirmation, DuressError, VaultError},
    phrase::Phrase,
    ports::{
        DuressGuard, GuardUnsaved, Mode, OpenStore, SessionWatch, StoreGate, UnlockRecord, Vaults,
    },
};
use zeroize::Zeroizing;

/// Hay un almacén creado para el modo.
pub fn store_exists(gate: &dyn StoreGate, mode: Mode) -> bool {
    gate.exists(mode)
}

/// Puertos de los casos de uso que abren un almacén.
#[derive(Clone, Copy)]
pub struct Access<'a> {
    /// Puerta de los almacenes.
    pub gate: &'a dyn StoreGate,
    /// Registros de guarda.
    pub guard: &'a dyn DuressGuard,
    /// Constancia de los desbloqueos.
    pub record: &'a dyn UnlockRecord,
    /// Vigilancia de sesión del sistema.
    pub watch: &'a dyn SessionWatch,
}
impl<'a> Access<'a> {
    /// Puertos sobre un adaptador que los ofrece todos.
    pub fn over(vaults: &'a dyn Vaults, watch: &'a dyn SessionWatch) -> Self {
        Self {
            gate: vaults,
            guard: vaults,
            record: vaults,
            watch,
        }
    }
}

/// Abre el almacén del modo si existe y, si no, lo crea. La frase debe
/// cumplir la política en los dos casos; crear exige además la frase
/// repetida, que abrir no usa. Sin vigilancia de sesión no se abre ni se
/// crea nada: un almacén abierto que nadie cerraría al dejar el equipo es
/// peor que uno que no se abre.
pub fn open_or_create(
    access: &Access<'_>,
    mode: Mode,
    phrase: Zeroizing<String>,
    confirmation: Option<Zeroizing<String>>,
) -> Result<OpenStore, AppError> {
    if !access.watch.watching() {
        tracing::warn!(
            target: LOG_TARGET,
            event_name = "session.monitor_unavailable",
            "Apertura rechazada: no hay vigilancia de bloqueo del sistema"
        );
        return Err(AppError::Unwatched);
    }
    let gate = access.gate;
    gate.prepare().map_err(|_| AppError::Directory)?;
    let exists = gate.exists(mode);
    tracing::debug!(
        target: LOG_TARGET,
        event_name = "vault.unlock_requested",
        mode = mode.name(),
        step = if exists { "unlock" } else { "create" },
        "Apertura del almacén solicitada"
    );
    if exists {
        let phrase = Phrase::new(phrase).map_err(|error| open_refused(mode, error))?;
        return Ok(unlock(access, mode, phrase)?);
    }
    let confirmation = confirmation.ok_or(AppError::Unconfirmed(Confirmation::NewPhrase))?;
    let repeated = phrase.as_str() == confirmation.as_str();
    let phrase = Phrase::new(phrase).map_err(|error| create_refused(mode, error))?;
    if !repeated {
        return Err(create_refused(mode, VaultError::Phrase).into());
    }
    Ok(create(access, mode, phrase)?)
}

/// Crea el almacén del modo. Empieza sin frase de coacción: no hereda la de
/// un almacén anterior del mismo modo.
fn create(access: &Access<'_>, mode: Mode, phrase: Phrase) -> Result<OpenStore, VaultError> {
    let store = access.gate.create(mode, phrase)?;
    // Si no se puede escribir, el almacén funciona igual y el registro de
    // guarda se repone en el siguiente desbloqueo.
    let _: Result<(), GuardUnsaved> = access.guard.set_guard(mode, None);
    Ok(store)
}

/// Abre el almacén del modo, que ya existe. Si la frase es la de coacción,
/// en lugar de abrirlo lo destruye y entrega uno vacío, sin que nada lo
/// distinga de un desbloqueo corriente. Es privada: la única entrada es
/// [`open_or_create`], que antes exige la vigilancia de sesión.
fn unlock(access: &Access<'_>, mode: Mode, phrase: Phrase) -> Result<OpenStore, VaultError> {
    // La comprobación se hace siempre y cuesta siempre lo mismo: el tiempo
    // no dice si hay una frase de coacción configurada.
    if access.guard.guard_matches(mode, &phrase) {
        return coerced(access, mode, phrase);
    }
    let store = access.gate.unlock(mode, phrase)?;
    access.guard.refresh_guard(mode);
    Ok(store)
}

/// Desbloqueo bajo coacción: destruye los almacenes de los dos modos, el
/// elegido primero, y entrega uno nuevo y vacío de ese modo cifrado con la
/// frase de coacción, que pasa a ser su frase corriente y ya no destruye
/// nada. Todo consta como un desbloqueo corriente; si no puede terminar,
/// como una frase que no abre.
///
/// Unos restos ya sobrescritos no impiden terminar (decisión 0034): el
/// contenido está destruido, que es lo que la frase prometía, y negar el
/// almacén vacío solo cambiaría lo que ve quien coacciona, de un desbloqueo
/// corriente a una frase que no abre, sin proteger nada más. Si los restos
/// ocupan el sitio del almacén nuevo, crearlo falla y consta igualmente
/// como una frase que no abre.
fn coerced(access: &Access<'_>, mode: Mode, phrase: Phrase) -> Result<OpenStore, VaultError> {
    let (gate, guard) = (access.gate, access.guard);
    access.record.as_plain_unlock(
        mode,
        Box::new(move || {
            let others = Mode::ALL.into_iter().filter(|other| *other != mode);
            content_destroyed(destroy_all(gate, [mode].into_iter().chain(others)))?;
            let store = gate.create(mode, phrase)?;
            guard
                .set_guard(mode, None)
                .map_err(|GuardUnsaved| VaultError::Open)?;
            Ok(store)
        }),
    )
}

/// Cuánto pesa lo que deja un borrado que no se completó.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Gravity {
    /// Quedan restos ya sobrescritos: nada que se abra.
    Residue,
    /// El almacén sigue entero porque no se pudo tocar.
    Untouched,
    /// Puede quedar material que aún se abre.
    Live,
}
impl Gravity {
    fn of(error: VaultError) -> Self {
        match error {
            VaultError::WipeResidue => Self::Residue,
            VaultError::Wipe => Self::Live,
            VaultError::Phrase
            | VaultError::Exists
            | VaultError::Open
            | VaultError::Engine
            | VaultError::Mode
            | VaultError::Locked
            | VaultError::Write => Self::Untouched,
        }
    }
}

/// Lo que la coacción exige de un borrado para seguir: que no quede
/// contenido que se abra. Unos restos ya sobrescritos lo cumplen; un almacén
/// que no se pudo tocar o material que aún puede abrirse, no.
fn content_destroyed(outcome: Result<(), VaultError>) -> Result<(), VaultError> {
    match outcome {
        Err(error) if Gravity::of(error) > Gravity::Residue => Err(error),
        Ok(()) | Err(_) => Ok(()),
    }
}

/// Destruye los almacenes de `modes`, en ese orden. Sigue con los demás si
/// uno falla y devuelve el fallo más grave, sea cual sea el orden en que
/// ocurran: que pueda quedar material que aún se abre pesa más que un
/// almacén que no se pudo tocar, y este más que unos restos ya sobrescritos.
/// Entre dos de igual peso queda el primero.
fn destroy_all(
    gate: &dyn StoreGate,
    modes: impl IntoIterator<Item = Mode>,
) -> Result<(), VaultError> {
    let mut gravest: Option<VaultError> = None;
    for mode in modes {
        if let Err(error) = gate.destroy(mode)
            && gravest.is_none_or(|worst| Gravity::of(error) > Gravity::of(worst))
        {
            gravest = Some(error);
        }
    }
    gravest.map_or(Ok(()), Err)
}

/// Constancia, sin la frase, de que no se abre un almacén porque la frase
/// no cumple la política. Devuelve el mismo error.
fn open_refused(mode: Mode, error: VaultError) -> VaultError {
    tracing::warn!(
        target: LOG_TARGET,
        event_name = "vault.open_rejected",
        mode = mode.name(),
        reason = "phrase",
        error_code = error.code(),
        "No se ha abierto el almacén"
    );
    error
}

/// Constancia, sin la frase, de que no se crea un almacén porque la frase
/// no cumple la política o no coincide con su repetición.
fn create_refused(mode: Mode, error: VaultError) -> VaultError {
    tracing::warn!(
        target: LOG_TARGET,
        event_name = "vault.create_rejected",
        mode = mode.name(),
        error_code = error.code(),
        "No se ha creado el almacén"
    );
    error
}

/// Guarda la frase de coacción del modo. Debe cumplir la política, coincidir
/// con su confirmación y ser distinta de la frase real, que se exige y se
/// prueba contra el almacén: nunca se conserva tras abrir.
pub fn configure_duress(
    gate: &dyn StoreGate,
    guard: &dyn DuressGuard,
    mode: Mode,
    current: Zeroizing<String>,
    phrase: Zeroizing<String>,
    confirmation: &Zeroizing<String>,
) -> Result<(), DuressError> {
    let repeated = phrase.as_str() == confirmation.as_str();
    let phrase = Phrase::new(phrase).map_err(|_| DuressError::Phrase)?;
    if !repeated {
        return Err(DuressError::Phrase);
    }
    if phrase.as_str() == current.as_str() {
        return Err(DuressError::Same);
    }
    let current = Phrase::new(current).map_err(|_| DuressError::Current)?;
    if !gate.opens(mode, &current) {
        return Err(DuressError::Current);
    }
    guard
        .set_guard(mode, Some(&phrase))
        .map_err(|GuardUnsaved| DuressError::Write)
}

/// Retira la frase de coacción del modo.
pub fn clear_duress(guard: &dyn DuressGuard, mode: Mode) -> Result<(), DuressError> {
    guard
        .set_guard(mode, None)
        .map_err(|GuardUnsaved| DuressError::Write)
}

/// Alcance del borrado de pánico.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WipeScope {
    /// El almacén del modo elegido.
    Current,
    /// Los almacenes de los dos modos y su carpeta.
    All,
}

/// Borrado de pánico ya confirmado, a la espera de ejecutarse. Entre
/// confirmarlo y ejecutarlo, quien tenga un almacén abierto debe cerrarlo:
/// primero se vacía la memoria y después el disco.
#[derive(Debug, PartialEq, Eq)]
pub struct Wipe {
    scope: WipeScope,
    targets: Vec<Mode>,
}

impl Wipe {
    /// Exige la confirmación expresa y fija qué almacenes se destruyen.
    /// Borrar solo el del modo elegido necesita que haya uno elegido.
    pub fn confirm(
        scope: WipeScope,
        current: Option<Mode>,
        confirmed: bool,
    ) -> Result<Self, AppError> {
        if !confirmed {
            tracing::warn!(
                target: LOG_TARGET,
                event_name = "vault.wipe_refused",
                confirmed,
                "Borrado de pánico sin confirmación: no se ha borrado nada"
            );
            return Err(AppError::Unconfirmed(Confirmation::Wipe));
        }
        let targets = match scope {
            WipeScope::All => Mode::ALL.to_vec(),
            WipeScope::Current => vec![current.ok_or(AppError::ModeRequired)?],
        };
        Ok(Self { scope, targets })
    }
    /// Destruye los almacenes y, si eran todos, retira su carpeta.
    pub fn run(self, gate: &dyn StoreGate) -> Result<(), AppError> {
        destroy_all(gate, self.targets)?;
        if self.scope == WipeScope::All {
            gate.forget_directory();
        }
        tracing::info!(
            target: LOG_TARGET,
            event_name = "vault.wiped",
            "Borrado de pánico completado"
        );
        Ok(())
    }
}
