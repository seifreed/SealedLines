//! Lectura de las pantallas que devuelve el controlador y de lo que deja en disco.
use super::*;

/// Identificador de la vista de consentimiento que hay en pantalla.
pub(super) fn preview_id(view: View) -> String {
    let Screen::Preview { preview } = view.screen else {
        panic!("Vista de consentimiento")
    };
    preview.id
}

/// Posiciones a la vista entre unas líneas, en orden.
pub(super) fn revealed(lines: &[Line]) -> Vec<u16> {
    lines
        .iter()
        .filter_map(|line| match line {
            Line::Revealed { position, .. } => Some(*position),
            Line::Private { .. } => None,
        })
        .collect()
}
/// Posición que pide «Pedir el anterior» de la primera línea a la vista del
/// expediente del lector que hay en pantalla. El recibo es v2: el lector no
/// sabe en qué posición empieza el tramo, solo cuál precede a lo que ve.
pub(super) fn previous_of(view: &View) -> u16 {
    let Screen::Case { case } = &view.screen else {
        panic!("Vista de expediente")
    };
    case.previous[0].request.unwrap()
}
pub(super) fn case_of(view: View) -> CaseView {
    let Screen::Case { case } = view.screen else {
        panic!("Vista de expediente")
    };
    case
}
/// Nombres de las salidas del expediente que se pueden exportar otra vez.
pub(super) fn retryable(case: &CaseView) -> Vec<&str> {
    let offered = case.operations.iter().filter(|output| output.retryable);
    offered.map(|output| output.name.as_str()).collect()
}
/// Posiciones cuya petición se puede cancelar ahora.
pub(super) fn cancellable(case: &CaseView) -> Vec<u16> {
    let offered = case.requests.iter().filter(|request| request.cancellable);
    offered.map(|request| request.position).collect()
}
/// Posiciones cuya petición se puede reactivar ahora.
pub(super) fn reactivable(case: &CaseView) -> Vec<u16> {
    let offered = case.requests.iter().filter(|request| request.reactivable);
    offered.map(|request| request.position).collect()
}
/// Las peticiones del expediente: posición y estado.
pub(super) fn request_states(case: &CaseView) -> Vec<(u16, RequestState)> {
    let requests = case.requests.iter();
    requests
        .map(|request| (request.position, request.state))
        .collect()
}
pub(super) fn slines_in(directory: &std::path::Path) -> usize {
    std::fs::read_dir(directory)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| {
            entry
                .path()
                .extension()
                .is_some_and(|extension| extension == "slines")
        })
        .count()
}
