//! Los expedientes v1 que ya existen se abren, se amplían y se leen como
//! siempre, junto a los v2, en el mismo almacén. Sobre SQLCipher y disco
//! reales: la fuente reinicia y vuelve a leer lo guardado.
use super::*;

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
    let mut case = issue_v1(lines, "Destino ficticio anterior".into()).unwrap();
    let preview = case.preview_initial_now(&[3]).unwrap();
    let initial = case.decide_now(preview, APPROVE).unwrap().unwrap();
    let reservation = Reservation {
        operation_id: &OperationId::initial(),
        kind: Operation::Initial,
        bytes: &initial,
    };
    let store = probe::source_store(&mut desk.controller);
    store.save_source(&case, Some(reservation)).unwrap();
    (case.receipt_id().to_owned(), initial)
}
/// Fuente en disco con un expediente v1 sembrado y otro v2 recién creado.
struct Mixed {
    desk: Desk,
    /// Recibo del expediente v1.
    old: String,
    /// Entrega inicial del expediente v1, y el archivo en el que espera.
    initial: Vec<u8>,
    v1: PathBuf,
    /// Recibo del expediente v2 y archivo de su entrega.
    new: String,
    v2: PathBuf,
}
fn mixed_store() -> Mixed {
    let mut desk = Desk::disk();
    desk.unlock(DesktopMode::Source);
    let (old, initial) = seed_v1(&mut desk);
    let v1 = desk.write("inicial-v1.slines", &initial);
    let (new, v2) = deliver_last(&mut desk, 3, "nuevo");
    Mixed {
        desk,
        old,
        initial,
        v1,
        new: new.receipt_id,
        v2,
    }
}
/// El lector pide el mensaje anterior del expediente v1 que tiene delante.
/// Devuelve el archivo de la petición.
fn request_previous(desk: &mut Desk, accepted: &View) -> PathBuf {
    let position = previous_of(accepted);
    let request = desk.file("peticion-v1.slines");
    desk.save_to(request.clone());
    desk.run(Action::Request(Request {
        position,
        codes: false,
        file: None,
    }));
    request
}
/// La fuente concede la petición del expediente v1. Devuelve su expediente
/// tras decidir y el archivo de la ampliación.
fn source_grants_v1(desk: &mut Desk, request: PathBuf) -> (CaseView, PathBuf) {
    desk.unlock(DesktopMode::Source);
    desk.offer(request);
    let ticket = preview_id(desk.run(pick_exchange()));
    let grant = desk.file("ampliacion-v1.slines");
    desk.save_to(grant.clone());
    let case = case_of(desk.run(Action::Decide(Decide {
        preview_id: ticket,
        approve: true,
        confirm_all: false,
        codes: false,
        file: None,
    })));
    (case, grant)
}
/// Recorre el intercambio del expediente v1 hasta su ampliación: el lector
/// guarda las dos entregas y pide, y la fuente concede.
fn granted_v1(mixed: &mut Mixed) -> (CaseView, PathBuf) {
    let desk = &mut mixed.desk;
    desk.unlock(DesktopMode::Viewer);
    accept(desk, &mixed.v2);
    desk.run(Action::List(List { page: 0 }));
    let accepted = accept(desk, &mixed.v1);
    let request = request_previous(desk, &accepted);
    source_grants_v1(desk, request)
}

/// Tras reiniciar, la fuente tiene los dos expedientes y cada uno conserva
/// su versión y su numeración.
#[test]
fn v1_and_v2_cases_keep_their_format_after_a_restart() {
    let Mixed {
        mut desk, old, new, ..
    } = mixed_store();
    let (desk, old, new) = (&mut desk, old.as_str(), new.as_str());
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

/// El lector guarda en el mismo almacén una entrega v1 y otra v2, cada una
/// con su numeración.
#[test]
fn v1_and_v2_deliveries_are_read_into_the_same_viewer_store() {
    let Mixed {
        mut desk, v1, v2, ..
    } = mixed_store();
    let (desk, v1, v2) = (&mut desk, v1.as_path(), v2.as_path());
    desk.unlock(DesktopMode::Viewer);
    assert_eq!(case_of(accept(desk, v2)).lines.len(), 16);
    desk.run(Action::List(List { page: 0 }));
    let view = accept(desk, v1);
    let position = previous_of(&view);
    assert_eq!((case_of(view).lines.len(), position), (3, 2));
}

/// Ampliar un expediente v1 no lo migra: la ampliación sale en v1, con el
/// mismo recibo de tres posiciones.
#[test]
fn v1_case_granted_stays_v1() {
    let mut mixed = mixed_store();
    let (case, grant) = granted_v1(&mut mixed);
    let Mixed {
        mut desk,
        old,
        initial,
        ..
    } = mixed;
    assert_eq!((case.authorized, case.recipient.len()), (vec![2, 3], 3));
    let granted = opened(&std::fs::read(&grant).unwrap());
    assert_format(&granted, 1);
    assert_eq!(granted.receipt["n"], 3);
    assert_format(&opened(&initial), 1);
    assert_eq!(stored_format(&mut desk, &old), 1);
}

/// El lector la incorpora a su expediente v1; el v2 sigue a su lado.
#[test]
fn v1_grant_is_incorporated_next_to_the_v2_case() {
    let mut mixed = mixed_store();
    let (_, grant) = granted_v1(&mut mixed);
    let Mixed {
        mut desk, old, new, ..
    } = mixed;
    desk.unlock(DesktopMode::Viewer);
    desk.run(Action::OpenCase(OpenCase { id: old }));
    let case = case_of(accept(&mut desk, &grant));
    assert_eq!((revealed(&case.lines), case.lines.len()), (vec![2, 3], 3));
    let id = new;
    let case = case_of(desk.run(Action::OpenCase(OpenCase { id })));
    assert_eq!((revealed(&case.lines).len(), case.lines.len()), (1, 16));
}
