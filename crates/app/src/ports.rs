//! Puertos de la aplicación: lo que los casos de uso piden al sistema. Cada
//! uno invierte una dependencia real (almacén cifrado, disco, reloj) y deja
//! probar los casos de uso sin ella. Son mínimos: las reglas viven en los
//! casos de uso, no en quien implementa el puerto. El azar es un puerto del
//! dominio ([`Entropy`]): las claves y los identificadores los construye él
//! con sus bibliotecas, a partir de los bytes que le llegan por ahí.
mod codes;
mod files;
mod gate;
mod store;

pub use codes::{CodeDrawer, CodeReader, Codes};
pub use files::{ExchangeFiles, ReadFailure, ReadStep, WriteFailure, WriteStep};
pub use gate::{
    DirectoryUnavailable, DuressGuard, GateSteps, GuardUnsaved, SessionWatch, StoreGate,
    UnlockRecord, Vaults,
};
pub use store::{
    AnyStore, CASES_PER_PAGE, CaseEntry, CaseIndex, Mode, OpenStore, SourceStore, ViewerStore,
};

use sealedlines_protocol::Entropy;
use std::time::{Duration, Instant};

/// Reloj del equipo.
pub trait Clock {
    /// Instante monótono: caducidad de las vistas de consentimiento.
    fn now(&self) -> Instant;
    /// Hora de pared, como tiempo desde la época Unix: mide la inactividad
    /// aunque el equipo se suspenda y delata un reloj que retrocede.
    fn wall(&self) -> Duration;
}

/// Puertos de un caso de uso de intercambio sobre el almacén `S`: el de la
/// fuente, el del lector o, para lo que vale en los dos, el que esté abierto.
pub struct Exchange<'a, S: ?Sized> {
    /// Almacén abierto del modo que exige el caso de uso.
    pub store: &'a mut S,
    /// Archivos de intercambio.
    pub files: &'a dyn ExchangeFiles,
    /// Reloj para las caducidades.
    pub clock: &'a dyn Clock,
    /// Fuente de azar para lo que se emite.
    pub entropy: &'a mut dyn Entropy,
}
