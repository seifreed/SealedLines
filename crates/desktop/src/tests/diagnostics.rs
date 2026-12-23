//! El diagnóstico del controlador: qué registra cada acción y qué no puede contener.
use super::*;

mod consent;
mod dialogs;
mod exchange;
mod flow;
mod grant;
mod locks;
mod quiet;
mod refusals;

/// Avisos y errores propios de la acción, sin el cierre de la operación.
fn high(events: &[Value]) -> Vec<&Value> {
    events
        .iter()
        .filter(|event| event["level"] == "WARN" || event["level"] == "ERROR")
        .filter(|event| event["event_name"] != "operation.completed")
        .collect()
}
fn info_names(events: &[Value]) -> Vec<&str> {
    events
        .iter()
        .filter(|event| event["level"] == "INFO" && event["event_name"] != "operation.completed")
        .map(|event| event["event_name"].as_str().unwrap())
        .collect()
}
