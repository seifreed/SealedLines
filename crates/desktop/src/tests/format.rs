//! Formato por defecto (decisión 0025): todo expediente que crea el
//! controlador es v2; los v1 que ya existen se abren, se amplían y se leen
//! como siempre, en el mismo almacén. Las propiedades de privacidad de la v2
//! se comprueban sobre los archivos que escribe la aplicación.
use super::*;
use sealedlines_protocol::test_support::read_compact;
use serde_json::json;
use std::collections::BTreeMap;

mod limits;
mod mixed_store;
mod new_cases;
mod privacy;

/// Texto del único mensaje que se entrega en estas pruebas.
const SHARED: &str = "Texto ficticio compartido";
/// Aprobar sin confirmar el tramo entero.
const APPROVE: Decision = Decision::Approve { confirm_all: false };

/// Lo que lleva firmado un archivo de entrega, sin verificar nada.
struct Opened {
    /// Versión del sobre, de la entrega firmada y del recibo.
    versions: [Value; 3],
    delivery: Value,
    receipt: Value,
}
fn opened(file: &[u8]) -> Opened {
    let envelope = read_document(Document::Envelope, file).unwrap();
    let (_, payload) = read_compact(envelope["delivery"].as_str().unwrap()).unwrap();
    let delivery = read_document(Document::Delivery, &payload).unwrap();
    let presentation = delivery["presentation"].as_str().unwrap();
    let (_, payload) = read_compact(presentation.split('~').next().unwrap()).unwrap();
    let receipt = read_document(Document::Receipt, &payload).unwrap();
    Opened {
        versions: [&envelope, &delivery, &receipt].map(|document| document["v"].clone()),
        delivery,
        receipt,
    }
}
/// Las tres capas de un archivo llevan esa versión.
fn assert_format(opened: &Opened, version: u8) {
    assert_eq!(opened.versions, [version; 3].map(Value::from));
}
/// La fuente prepara, por el camino de la persona, un tramo de `size`
/// mensajes y entrega solo el último, cuyo texto es siempre el mismo.
/// Devuelve el expediente y el archivo escrito.
fn deliver_last(desk: &mut Desk, size: usize, name: &str) -> (CaseView, PathBuf) {
    let texts: Vec<String> = (1..size)
        .map(|number| format!("Mensaje ficticio retenido {number}"))
        .chain([SHARED.to_owned()])
        .collect();
    let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
    desk.draft_of(&texts);
    share(desk, size, name, size == 1)
}
/// Entrega como archivo el mensaje número `ordinal` del borrador que hay.
fn share(desk: &mut Desk, ordinal: usize, name: &str, confirm_all: bool) -> (CaseView, PathBuf) {
    let ticket = preview_id(desk.run(Action::PreviewInitial(PreviewInitial {
        label: format!("Destino ficticio {name}"),
        slots: vec![u16::try_from(ordinal).unwrap()],
    })));
    let file = desk.file(&format!("{name}.slines"));
    desk.save_to(file.clone());
    let case = case_of(desk.run(Action::Commit(Commit {
        preview_id: ticket,
        confirm_all,
        codes: false,
        file: None,
    })));
    (case, file)
}
/// El lector abre un archivo de intercambio y lo acepta.
fn accept(desk: &mut Desk, file: &std::path::Path) -> View {
    desk.offer(file.to_owned());
    let ticket = preview_id(desk.run(pick_exchange()));
    desk.run(Action::AcceptDelivery(AcceptDelivery {
        preview_id: ticket,
    }))
}
/// Versión de formato del expediente de la fuente tal como está guardado.
fn stored_format(desk: &mut Desk, id: &str) -> u8 {
    let store = probe::source_store(&mut desk.controller);
    store.load_source(id).unwrap().format_version()
}
