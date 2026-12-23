//! Identificadores que genera la presentación: el de cada operación del
//! diagnóstico y el de cada vista de consentimiento. Es el único azar del
//! controlador y no decide nada: solo deben ser únicos e impredecibles.

/// Identificador de una operación, para correlacionar sus eventos.
pub(super) fn correlation_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

/// Identificador de una vista de consentimiento: la decisión debe citarlo.
pub(super) fn ticket_id() -> String {
    uuid::Uuid::new_v4().to_string()
}
