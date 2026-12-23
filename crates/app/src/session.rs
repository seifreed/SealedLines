//! Sesión: abrir o crear el almacén de un modo, frase de coacción y borrado
//! de pánico. Aquí están las reglas; la puerta solo ejecuta.
use super::{
    LOG_TARGET,
    error::{AppError, Confirmation, DuressError, VaultError},
    phrase::Phrase,
    ports::{Mode, OpenStore, StoreGate},
};
use zeroize::Zeroizing;

/// Hay un almacén creado para el modo.
pub fn store_exists(gate: &dyn StoreGate, mode: Mode) -> bool {
    gate.exists(mode)
}

/// Abre el almacén del modo si existe y, si no, lo crea. La frase debe
/// cumplir la política en los dos casos; crear exige además la frase
/// repetida, que abrir no usa.
pub fn open_or_create(
    gate: &dyn StoreGate,
    mode: Mode,
    phrase: Zeroizing<String>,
    confirmation: Option<Zeroizing<String>>,
) -> Result<OpenStore, AppError> {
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
        return Ok(gate.unlock(mode, phrase)?);
    }
    let confirmation = confirmation.ok_or(AppError::Unconfirmed(Confirmation::NewPhrase))?;
    let repeated = phrase.as_str() == confirmation.as_str();
    let phrase = Phrase::new(phrase).map_err(|error| create_refused(mode, error))?;
    if !repeated {
        return Err(create_refused(mode, VaultError::Phrase).into());
    }
    Ok(gate.create(mode, phrase)?)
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
/// con su confirmación y ser distinta de la frase real, que se exige para
/// comprobarlo: nunca se conserva tras abrir.
pub fn configure_duress(
    gate: &dyn StoreGate,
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
    gate.set_duress(mode, &current, &phrase)
}

/// Retira la frase de coacción del modo.
pub fn clear_duress(gate: &dyn StoreGate, mode: Mode) -> Result<(), DuressError> {
    gate.clear_duress(mode)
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
        gate.destroy(&self.targets)?;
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
