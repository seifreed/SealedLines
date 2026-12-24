//! Intercambio por códigos en pantalla y cámara: las mismas comprobaciones
//! que por archivo, sin diálogos ni archivos.
use super::*;

mod broken_store;
mod exchange;
mod reader;
mod shown;

/// Fuente desbloqueada con el tramo de ejemplo y la primera entrega a la vista: devuelve su tique.
fn initial_ticket(desk: &mut Desk) -> String {
    desk.unlock(DesktopMode::Source);
    desk.import(
        ".txt",
        include_bytes!("../../../../examples/whatsapp/android.txt"),
    );
    desk.run(Action::PrepareRange(PrepareRange { start: 2, end: 4 }));
    desk.run(Action::AcceptRange(AcceptRange {
        boundaries: true,
        participants: true,
        warnings: true,
    }));
    preview_id(desk.run(Action::PreviewInitial(PreviewInitial {
        label: "Redacción ficticia".into(),
        slots: vec![3],
    })))
}
/// La fuente decide mostrar la primera entrega como códigos. Devuelve la
/// pantalla de códigos y los eventos de esa acción.
fn show_initial_as_codes(desk: &mut Desk) -> (View, Vec<Value>) {
    let ticket = initial_ticket(desk);
    capture(|| {
        desk.run(Action::Commit(Commit {
            preview_id: ticket,
            confirm_all: false,
            codes: true,
            file: None,
        }))
    })
}
/// Al cerrar la pantalla de códigos la salida queda guardada, sin marcar
/// como escrita, y es lo que enseñaban los códigos. Devuelve el recibo y los
/// bytes guardados.
fn assert_closed_codes_leave_the_output_stored(
    desk: &mut Desk,
    initial: &[Matrix],
) -> (String, Vec<u8>) {
    let case = case_of(desk.run(Action::CodesDone {}));
    let id = case.receipt_id.clone();
    // La salida queda guardada y sin marcar como escrita.
    let [output] = &case.operations[..] else {
        panic!("Una sola salida")
    };
    assert_eq!((output.name.as_str(), output.written), ("initial", false));
    let stored = probe::store(&mut desk.controller)
        .reserved(&id, &OperationId::initial())
        .unwrap();
    assert_eq!(initial, matrices(&stored).unwrap());
    (id, stored)
}
/// Vuelve a mostrar la entrega inicial ya guardada como códigos.
fn retry_initial_as_codes(desk: &mut Desk) -> View {
    let ticket = preview_id(desk.run(Action::Retry(Retry {
        operation: "initial".into(),
    })));
    desk.run(Action::Commit(Commit {
        preview_id: ticket,
        confirm_all: false,
        codes: true,
        file: None,
    }))
}
/// Los códigos que enseñaría la pantalla para un archivo de intercambio.
fn codes_of(file: &std::path::Path) -> Vec<Matrix> {
    matrices(&std::fs::read(file).unwrap()).unwrap()
}
