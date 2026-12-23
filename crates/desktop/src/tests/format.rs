//! Formato por defecto (decisión 0025): todo expediente que crea el
//! controlador es v2; los v1 que ya existen se abren, se amplían y se leen
//! como siempre, en el mismo almacén. Las propiedades de privacidad de la v2
//! se comprueban sobre los archivos que escribe la aplicación.
use super::*;
use sealedlines_protocol::test_support::read_compact;
use serde_json::json;
use std::collections::BTreeMap;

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
    })));
    (case, file)
}
/// El lector abre un archivo de intercambio y lo acepta.
fn accept(desk: &mut Desk, file: &std::path::Path) -> View {
    desk.offer(file.to_owned());
    let ticket = preview_id(desk.run(Action::ChooseExchange {}));
    desk.run(Action::AcceptDelivery(AcceptDelivery {
        preview_id: ticket,
    }))
}
/// Versión de formato del expediente de la fuente tal como está guardado.
fn stored_format(desk: &mut Desk, id: &str) -> u8 {
    let store = probe::store(&mut desk.controller);
    store.load_source(id).unwrap().format_version()
}

#[test]
fn v2_is_the_format_of_every_case_the_controller_creates() {
    let mut desk = Desk::disk();
    desk.unlock(DesktopMode::Source);
    let (case, file) = deliver_last(&mut desk, 3, "primero");
    let first = opened(&std::fs::read(&file).unwrap());
    assert_format(&first, 2);
    assert_eq!(first.receipt["n"], 16);
    assert_eq!(stored_format(&mut desk, &case.receipt_id), 2);
    // La fuente ve su tramo con las posiciones del recibo: tres contiguas,
    // la última autorizada. Quien recibe tiene delante las dieciséis.
    let own = revealed(&case.lines);
    assert_eq!(own, [own[0], own[0] + 1, own[0] + 2]);
    assert!(own[2] <= 16);
    assert_eq!(case.authorized, [own[2]]);
    assert_eq!(first.delivery["slots"], json!(case.authorized));
    assert_eq!(case.recipient.len(), 16);
    assert_eq!(revealed(&case.recipient), case.authorized);
    // Otro destinatario para el mismo tramo es otro expediente, también v2.
    desk.run(Action::ShareAgain {});
    let (other, file) = share(&mut desk, 1, "segundo", false);
    assert_ne!(other.receipt_id, case.receipt_id);
    assert_format(&opened(&std::fs::read(&file).unwrap()), 2);
    assert_eq!(stored_format(&mut desk, &other.receipt_id), 2);
}

/// Expediente v1 como los que emitía la aplicación antes de la decisión
/// 0025, guardado en el almacén abierto con su entrega inicial reservada.
/// Devuelve el recibo y la entrega.
fn seed_v1(desk: &mut Desk) -> (String, Vec<u8>) {
    let lines = ["La cita es el martes.", "Voy a denunciar.", "No vuelvas."]
        .map(|text| FrozenLine {
            alias: "A".into(),
            text: text.into(),
        })
        .to_vec();
    let mut case = SourceCase::new(lines, "Destino ficticio anterior".into()).unwrap();
    let preview = case.preview_initial_now(&[3]).unwrap();
    let initial = case.decide_now(preview, APPROVE).unwrap().unwrap();
    let reservation = Reservation {
        operation_id: &OperationId::initial(),
        kind: Operation::Initial,
        bytes: &initial,
    };
    let store = probe::store(&mut desk.controller);
    store.save_source(&case, Some(reservation)).unwrap();
    (case.receipt_id().to_owned(), initial)
}
/// Tras reiniciar, la fuente tiene los dos expedientes y cada uno conserva
/// su versión y su numeración.
fn source_keeps_both_formats(desk: &mut Desk, old: &str, new: &str) {
    desk.controller = disk_controller(desk.vaults());
    desk.unlock(DesktopMode::Source);
    let Screen::Cases { cases, .. } = desk.run(Action::List(List { page: 0 })).screen else {
        panic!("Lista de expedientes")
    };
    assert_eq!(cases.len(), 2);
    let open = |desk: &mut Desk, id: &str| {
        case_of(desk.run(Action::OpenCase(OpenCase { id: id.to_owned() })))
    };
    let case = open(desk, old);
    assert_eq!(revealed(&case.lines), [1, 2, 3]);
    assert_eq!((case.authorized, case.recipient.len()), (vec![3], 3));
    assert_eq!(open(desk, new).recipient.len(), 16);
    assert_eq!(
        [old, new].map(|id| stored_format(desk, id)),
        [1, 2],
        "cada expediente conserva su versión"
    );
}
/// El lector guarda en el mismo almacén una entrega v1 y otra v2, y pide el
/// mensaje anterior del expediente v1. Devuelve el archivo de la petición.
fn viewer_reads_both_formats(
    desk: &mut Desk,
    v1: &std::path::Path,
    v2: &std::path::Path,
) -> PathBuf {
    desk.unlock(DesktopMode::Viewer);
    assert_eq!(case_of(accept(desk, v2)).lines.len(), 16);
    desk.run(Action::List(List { page: 0 }));
    let view = accept(desk, v1);
    let position = previous_of(&view);
    assert_eq!((case_of(view).lines.len(), position), (3, 2));
    let request = desk.file("peticion-v1.slines");
    desk.save_to(request.clone());
    desk.run(Action::Request(Request {
        position,
        codes: false,
    }));
    request
}
/// La fuente concede la petición del expediente v1. Devuelve la ampliación.
fn source_grants_v1(desk: &mut Desk, request: PathBuf) -> PathBuf {
    desk.unlock(DesktopMode::Source);
    desk.offer(request);
    let ticket = preview_id(desk.run(Action::ChooseExchange {}));
    let grant = desk.file("ampliacion-v1.slines");
    desk.save_to(grant.clone());
    let case = case_of(desk.run(Action::Decide(Decide {
        preview_id: ticket,
        approve: true,
        confirm_all: false,
        codes: false,
    })));
    assert_eq!((case.authorized, case.recipient.len()), (vec![2, 3], 3));
    grant
}

#[test]
fn v1_cases_keep_their_format_next_to_v2_ones_in_the_same_store() {
    let mut desk = Desk::disk();
    desk.unlock(DesktopMode::Source);
    let (old, initial) = seed_v1(&mut desk);
    let v1 = desk.write("inicial-v1.slines", &initial);
    let (new, v2) = deliver_last(&mut desk, 3, "nuevo");
    source_keeps_both_formats(&mut desk, &old, &new.receipt_id);
    let request = viewer_reads_both_formats(&mut desk, &v1, &v2);
    // Ampliar un expediente v1 no lo migra: la ampliación sale en v1, con el
    // mismo recibo de tres posiciones.
    let grant = source_grants_v1(&mut desk, request);
    let granted = opened(&std::fs::read(&grant).unwrap());
    assert_format(&granted, 1);
    assert_eq!(granted.receipt["n"], 3);
    assert_format(&opened(&initial), 1);
    assert_eq!(stored_format(&mut desk, &old), 1);
    // El lector la incorpora a su expediente v1; el v2 sigue a su lado.
    desk.unlock(DesktopMode::Viewer);
    desk.run(Action::OpenCase(OpenCase { id: old }));
    let case = case_of(accept(&mut desk, &grant));
    assert_eq!((revealed(&case.lines), case.lines.len()), (vec![2, 3], 3));
    let id = new.receipt_id;
    let case = case_of(desk.run(Action::OpenCase(OpenCase { id })));
    assert_eq!((revealed(&case.lines).len(), case.lines.len()), (1, 16));
}

/// El recibo sin sus valores aleatorios. Comprueba de paso que cada
/// posición, sea un mensaje o relleno, es un único resumen de 32 octetos.
fn masked(mut receipt: Value) -> String {
    use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
    let total = u16::try_from(receipt["n"].as_u64().unwrap()).unwrap();
    let mut digests = BTreeSet::new();
    for position in 1..=total {
        let slot = receipt[format!("m{position:03}")].as_object_mut().unwrap();
        assert_eq!(slot.len(), 1);
        let list = slot["_sd"].as_array_mut().unwrap();
        assert_eq!(list.len(), 1);
        let digest = list[0].as_str().unwrap().to_owned();
        assert_eq!(BASE64_URL_SAFE_NO_PAD.decode(&digest).unwrap().len(), 32);
        assert!(digests.insert(digest), "resúmenes distintos");
        list[0] = "RESUMEN".into();
    }
    receipt["iss"] = "EMISOR".into();
    serde_json::to_string(&receipt).unwrap()
}

/// Propiedad de privacidad de la v2 sobre archivos que escribe la
/// aplicación: con el mismo mensaje entregado, ni el recibo ni el tamaño del
/// archivo dependen de cuántos mensajes tiene el tramo, y la posición del
/// mensaje no dice cuántos lo preceden.
#[test]
fn v2_desktop_delivery_tells_neither_the_span_size_nor_where_it_starts() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let mut receipts = BTreeSet::new();
    // Tamaño del archivo según las cifras de la posición entregada, que es
    // lo único que puede variar.
    let mut sizes: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    // Posiciones en las que cayó el segundo y último mensaje de un tramo de dos.
    let mut places = BTreeSet::new();
    for round in 0..6 {
        for size in [1, 2, 9, 15, 16] {
            let (case, file) = deliver_last(&mut desk, size, &format!("{size}-{round}"));
            let bytes = std::fs::read(&file).unwrap();
            let file = opened(&bytes);
            assert_format(&file, 2);
            assert_eq!(file.receipt["n"], 16, "{size} mensajes");
            let position = case.authorized[0];
            assert_eq!(file.delivery["slots"], json!([position]));
            // Viaja una sola revelación: la del mensaje entregado.
            let presentation = file.delivery["presentation"].as_str().unwrap();
            assert_eq!(presentation.matches('~').count(), 2);
            let digits = position.to_string().len();
            sizes.entry(digits).or_default().insert(bytes.len());
            receipts.insert(masked(file.receipt));
            if size == 2 {
                places.insert(position);
            }
        }
    }
    assert_eq!(receipts.len(), 1, "el recibo no depende del tramo");
    assert!(
        sizes.values().all(|lengths| lengths.len() == 1),
        "{sizes:?}"
    );
    assert!(places.len() > 1 && places.iter().all(|place| (2..=16).contains(place)));
}

/// Lo que el lector tiene delante tras aceptar la entrega de un tramo de
/// `size` mensajes: posiciones, huecos y huecos que puede pedir.
fn viewer_reading(size: usize) -> [usize; 3] {
    let mut source = Desk::unlocked(DesktopMode::Source);
    let (_, file) = deliver_last(&mut source, size, "lector");
    let mut viewer = Desk::unlocked(DesktopMode::Viewer);
    let case = case_of(accept(&mut viewer, &file));
    let holes = case.lines.len() - revealed(&case.lines).len();
    [case.lines.len(), holes, case.requestable.len()]
}

#[test]
fn v2_viewer_sees_the_same_holes_whatever_the_span_size() {
    // Quince huecos iguales y los quince se pueden pedir: el lector no
    // distingue un mensaje retenido de una posición de relleno.
    for size in [1, 2, 9, 16] {
        assert_eq!(viewer_reading(size), [16, 15, 15], "{size} mensajes");
    }
    // Un mensaje más cambia de cubo: es lo único que se filtra.
    assert_eq!(viewer_reading(17), [32, 31, 31]);
}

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
