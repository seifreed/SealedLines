//! Sesión: abrir o crear el almacén de un modo, frase de coacción y borrado
//! de pánico. Aquí están las reglas; la puerta solo ejecuta.
use super::{
    LOG_TARGET,
    error::{AppError, Confirmation, DuressError},
    phrase::validate_phrase,
    ports::{Mode, OpenStore, StoreGate},
};
use zeroize::Zeroizing;

/// Hay un almacén creado para el modo.
pub fn store_exists(gate: &dyn StoreGate, mode: Mode) -> bool {
    gate.exists(mode)
}

/// Abre el almacén del modo si existe y, si no, lo crea. Crear exige la
/// frase repetida; abrir no la usa.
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
        return Ok(gate.unlock(mode, phrase)?);
    }
    let confirmation = confirmation.ok_or(AppError::Unconfirmed(Confirmation::NewPhrase))?;
    Ok(gate.create(mode, phrase, confirmation)?)
}

/// Guarda la frase de coacción del modo. Debe cumplir la política, coincidir
/// con su confirmación y ser distinta de la frase real, que se exige para
/// comprobarlo: nunca se conserva tras abrir.
pub fn configure_duress(
    gate: &dyn StoreGate,
    mode: Mode,
    current: &Zeroizing<String>,
    phrase: &Zeroizing<String>,
    confirmation: &Zeroizing<String>,
) -> Result<(), DuressError> {
    if validate_phrase(phrase).is_err() || phrase.as_str() != confirmation.as_str() {
        return Err(DuressError::Phrase);
    }
    if phrase.as_str() == current.as_str() {
        return Err(DuressError::Same);
    }
    if validate_phrase(current).is_err() {
        return Err(DuressError::Current);
    }
    gate.set_duress(mode, current, phrase)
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
