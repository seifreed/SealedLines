//! Límites con el recibo v2: lo que ocupa una entrega en archivo y en códigos.
use super::*;

/// Entrega de un mensaje breve de un tramo de `size` mensajes: tamaño del
/// archivo, posiciones del recibo y códigos que ocupa al mostrarla.
fn delivery_cost(size: usize) -> (usize, Value, usize) {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let (_, file) = deliver_last(&mut desk, size, "limite");
    let bytes = std::fs::read(&file).unwrap();
    let ticket = preview_id(desk.run(Action::Retry(Retry {
        operation: "initial".into(),
    })));
    let shown = desk.run(Action::Commit(Commit {
        preview_id: ticket,
        confirm_all: false,
        codes: true,
        file: None,
    }));
    let frames = frames_of(shown, OperationKind::Initial).len();
    (bytes.len(), opened(&bytes).receipt["n"].clone(), frames)
}

/// Límites con el recibo v2: el caso que más crece (un mensaje pasa de una
/// posición a dieciséis), el de más relleno (129 mensajes en el cubo de 256)
/// y el tramo máximo, que llena el cubo y mide lo mismo que en la v1.
#[test]
fn v2_deliveries_fit_in_a_file_and_in_codes_up_to_the_largest_receipt() {
    for (size, positions, max_bytes, max_frames) in [
        (1, 16, 3 * 1024, 16),
        (129, 256, 30 * 1024, 160),
        (256, 256, 30 * 1024, 160),
    ] {
        let (bytes, total, frames) = delivery_cost(size);
        assert_eq!(total, positions, "{size} mensajes");
        assert!(bytes <= max_bytes, "{size} mensajes: {bytes} bytes");
        assert!(frames <= max_frames, "{size} mensajes: {frames} códigos");
        // Queda sitio para texto dentro de lo que cabe en códigos.
        assert!(bytes < codes::MAX_TRANSFER * 2 / 3);
    }
}
