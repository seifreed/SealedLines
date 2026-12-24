//! El nombre que propone el diálogo de guardar: lo redacta la interfaz
//! según la clase de salida que el núcleo le dice, y el núcleo solo le pone
//! la extensión (decisión 0037; auditoría 8, B2).
use super::*;

/// Repite la salida `operation` del expediente abierto como archivo, con el
/// nombre `name`. El diálogo se cancela: solo importa qué propuso.
fn retry_to_file(desk: &mut Desk, operation: String, name: &str) -> PreviewView {
    let view = desk.run(Action::Retry(Retry { operation }));
    let Screen::Preview { preview } = view.screen else {
        panic!("Vista de consentimiento")
    };
    desk.run(Action::Commit(Commit {
        preview_id: preview.id.clone(),
        confirm_all: false,
        codes: false,
        file: output_name(name),
    }));
    preview
}
/// Nombre de la salida de la clase `kind` del expediente.
fn operation_of(case: &CaseView, kind: OperationKind) -> String {
    let found = case.operations.iter().find(|output| output.kind == kind);
    found.expect("salida de esa clase").name.clone()
}

/// Auditoría 8, B2: repetir una petición o una ampliación proponía
/// `entrega.slines`. La vista dice qué clase de salida es y el diálogo
/// propone el nombre que la interfaz redactó para ella.
#[test]
fn retry_of_each_kind_of_output_tells_its_kind_and_proposes_its_name() {
    let (mut desk, issued) = Desk::with_initial();
    let case = desk.open(DesktopMode::Source, &issued);
    let initial = operation_of(&case, OperationKind::Initial);
    let preview = retry_to_file(&mut desk, initial, "entrega");
    assert_eq!(preview.output, Some(OperationKind::Initial));
    assert_eq!(
        *desk.dialogs.proposed.borrow(),
        [Some("entrega.slines".to_owned())]
    );

    let (mut desk, requested) = Desk::with_request();
    let case = desk.open(DesktopMode::Viewer, &requested);
    let request = operation_of(&case, OperationKind::Request);
    let preview = retry_to_file(&mut desk, request, "solicitud");
    assert_eq!(preview.output, Some(OperationKind::Request));
    assert_eq!(
        *desk.dialogs.proposed.borrow(),
        ["solicitud.slines"].map(|name| Some(name.to_owned()))
    );

    let (mut desk, granted) = Desk::with_grant();
    let case = desk.open(DesktopMode::Source, &granted);
    let grant = operation_of(&case, OperationKind::Grant);
    let preview = retry_to_file(&mut desk, grant, "ampliacion");
    assert_eq!(preview.output, Some(OperationKind::Grant));
    assert_eq!(
        *desk.dialogs.proposed.borrow(),
        ["ampliacion.slines"].map(|name| Some(name.to_owned()))
    );
}

/// La entrega inicial y la concesión dicen su clase en la vista, y la
/// entrega recibida, que no escribe ningún archivo, ninguna.
#[test]
fn consent_views_tell_which_kind_of_output_they_would_write() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    desk.draft_of(&["Mensaje ficticio"]);
    let view = desk.run(Action::PreviewInitial(PreviewInitial {
        label: "Destino ficticio".into(),
        slots: vec![1],
    }));
    let Screen::Preview { preview } = &view.screen else {
        panic!("Vista de consentimiento")
    };
    assert_eq!(preview.output, Some(OperationKind::Initial));
    desk.run(Action::Commit(Commit {
        preview_id: preview.id.clone(),
        confirm_all: true,
        codes: false,
        file: output_name("lliurament"),
    }));
    assert_eq!(
        *desk.dialogs.proposed.borrow(),
        [Some("lliurament.slines".to_owned())]
    );

    let (mut desk, requested) = Desk::with_request();
    desk.open(DesktopMode::Source, &requested);
    desk.offer(requested.file.clone());
    let view = desk.run(pick_exchange());
    let Screen::Preview { preview } = &view.screen else {
        panic!("Vista de consentimiento")
    };
    assert_eq!(preview.output, Some(OperationKind::Grant));

    let (mut desk, issued) = Desk::with_initial();
    desk.unlock(DesktopMode::Viewer);
    desk.offer(issued.file.clone());
    let view = desk.run(pick_exchange());
    let Screen::Preview { preview } = &view.screen else {
        panic!("Vista de consentimiento")
    };
    assert_eq!(preview.output, None);
}

/// La petición y la concesión proponen el nombre que traen, y sin nombre el
/// diálogo no propone ninguno: el núcleo no escribe uno por su cuenta.
#[test]
fn request_and_grant_propose_the_name_the_interface_sent_or_none() {
    let (mut desk, requested) = Desk::with_request();
    desk.open(DesktopMode::Source, &requested);
    for file in [output_name("handitzea"), None] {
        desk.offer(requested.file.clone());
        let ticket = preview_id(desk.run(pick_exchange()));
        desk.run(Action::Decide(Decide {
            preview_id: ticket,
            approve: true,
            confirm_all: false,
            codes: false,
            file,
        }));
    }
    assert_eq!(
        *desk.dialogs.proposed.borrow(),
        [Some("handitzea.slines".to_owned()), None]
    );

    let (mut desk, issued) = Desk::with_initial();
    desk.unlock(DesktopMode::Viewer);
    desk.offer(issued.file.clone());
    let ticket = preview_id(desk.run(pick_exchange()));
    let accepted = desk.run(Action::AcceptDelivery(AcceptDelivery {
        preview_id: ticket,
    }));
    desk.run(Action::Request(Request {
        position: previous_of(&accepted),
        codes: false,
        file: output_name("peticion"),
    }));
    assert_eq!(
        *desk.dialogs.proposed.borrow(),
        [Some("peticion.slines".to_owned())]
    );
}

/// Como códigos no hay diálogo: el nombre no se usa.
#[test]
fn output_as_codes_opens_no_save_dialog() {
    let (mut desk, issued) = Desk::with_initial();
    let case = desk.open(DesktopMode::Source, &issued);
    let ticket = preview_id(desk.run(Action::Retry(Retry {
        operation: operation_of(&case, OperationKind::Initial),
    })));
    desk.run(Action::Commit(Commit {
        preview_id: ticket,
        confirm_all: false,
        codes: true,
        file: output_name("entrega"),
    }));
    assert!(desk.dialogs.proposed.borrow().is_empty());
}

/// El nombre llega acotado: una línea escrita, sin separadores de ruta ni
/// punto inicial, de 64 caracteres como mucho. Lo demás no es una acción.
#[test]
fn output_name_that_could_point_elsewhere_is_not_an_action() {
    let request = |file: &str| {
        let json = serde_json::json!({"type": "request", "position": 1, "file": file});
        serde_json::from_value::<Action>(json).is_ok()
    };
    assert!(request("sol·licitud"));
    assert!(request(&"n".repeat(64)));
    for refused in [
        "",
        "   ",
        "../entrega",
        "carpeta/entrega",
        "carpeta\\entrega",
        "C:entrega",
        ".oculto",
        "dos\nlíneas",
        &"n".repeat(65),
    ] {
        assert!(!request(refused), "{refused:?}");
    }
}

/// El nombre no deja rastro: ni en el registro ni en la proyección.
#[test]
fn output_name_is_neither_logged_nor_projected() {
    const WRITTEN: &str = "nombre-ficticio-de-archivo";
    let (mut desk, issued) = Desk::with_initial();
    let case = desk.open(DesktopMode::Source, &issued);
    let operation = operation_of(&case, OperationKind::Initial);
    let ticket = preview_id(desk.run(Action::Retry(Retry { operation })));
    let (view, events) = capture(|| {
        desk.run(Action::Commit(Commit {
            preview_id: ticket,
            confirm_all: false,
            codes: false,
            file: output_name(WRITTEN),
        }))
    });
    let logged = serde_json::to_string(&events).unwrap_or_default();
    let projected = serde_json::to_string(&view).unwrap_or_default();
    assert!(!events.is_empty());
    assert!(!logged.contains(WRITTEN) && !projected.contains(WRITTEN));
}
