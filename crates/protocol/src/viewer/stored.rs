//! Marca por hilo de «se está comprobando de nuevo estado propio».
//!
//! Provisional: la retira el paquete que pasa el origen (`External` o
//! `Stored`) por parámetro. Hasta entonces la usan el almacén y el caso de
//! origen, y su firma no cambia.
use std::cell::Cell;

thread_local! {
    /// Este hilo está comprobando de nuevo datos que el propio almacén guardó.
    static RECHECKING_STORED_STATE: Cell<bool> = const { Cell::new(false) };
}

/// Mientras vive, los rechazos de verificación de este hilo bajan a DEBUG: lo
/// que se comprueba es estado propio y quien lo abrió deja el único evento de
/// integridad. Solo cambia el nivel del registro, nunca el resultado. Va por
/// hilo y no por parámetro porque la verificación se comparte con el caso de
/// origen y con la biblioteca de SD-JWT sin cambiar sus firmas.
pub(crate) struct StoredScope {
    /// Valor de la marca al abrir el ámbito: los ámbitos se pueden anidar.
    previous: bool,
}

pub(crate) fn stored_scope() -> StoredScope {
    StoredScope {
        previous: RECHECKING_STORED_STATE.replace(true),
    }
}

impl Drop for StoredScope {
    fn drop(&mut self) {
        RECHECKING_STORED_STATE.set(self.previous);
    }
}

/// Hay un [`StoredScope`] vivo en este hilo.
pub(super) fn rechecking_stored_state() -> bool {
    RECHECKING_STORED_STATE.get()
}
