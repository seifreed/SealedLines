//! Identificadores que genera la presentación: el de cada operación del
//! diagnóstico y el de cada vista de consentimiento. No deciden nada: solo
//! deben ser únicos e impredecibles, y por eso no pasan por el puerto de
//! azar del dominio, que puede fallar (decisión 0033).
//!
//! Qué lo sostiene y qué no. `uuid` es la única fuente de azar que este
//! crate declara (ni `rand` ni `getrandom`), y la lista exacta de sus
//! dependencias la mide `scripts/architecture.sh`: el controlador no puede
//! abrir otro azar. Que `uuid` solo se llame desde este archivo no lo impone
//! ninguna medida: es una convención que se revisa (decisión 0031).

/// Identificador de una operación, para correlacionar sus eventos.
pub(super) fn correlation_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

/// Identificador de una vista de consentimiento: la decisión debe citarlo.
pub(super) fn ticket_id() -> String {
    uuid::Uuid::new_v4().to_string()
}
