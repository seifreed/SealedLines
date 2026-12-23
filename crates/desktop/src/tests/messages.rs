//! Lo que el núcleo dice a la persona viaja como clave, y lo que la persona
//! escribió viaja tal cual: ni un aviso sin motivo ni una etiqueta retocada.
use super::{stage::Staged, *};

fn cases_of(view: View) -> Vec<CaseSummary> {
    let Screen::Cases { cases, .. } = view.screen else {
        panic!("Lista de expedientes")
    };
    cases
}

/// Primer arranque: elegir modo no cierra ningún almacén, así que no hay
/// aviso de bloqueo. Con uno abierto, bloquear sí lo dice.
#[test]
fn notice_of_a_lock_only_appears_when_a_store_was_open() {
    let mut desk = Desk::memory();
    assert_eq!(desk.controller.view().notice, None);
    let mode = DesktopMode::Source;
    let chosen = desk.run(Action::SelectMode(SelectMode { mode }));
    assert!(matches!(chosen.screen, Screen::Unlock { exists: false }));
    assert_eq!(chosen.notice, None);
    // Bloquear, volver al inicio o cambiar de modo sin nada abierto: tampoco.
    assert_eq!(desk.run(Action::Lock {}).notice, None);
    assert_eq!(desk.run(Action::Home {}).notice, None);
    desk.unlock(mode);
    assert_eq!(desk.controller.view().notice, Some(Notice::VaultOpen));
    assert_eq!(desk.run(Action::Lock {}).notice, Some(Notice::Locked));
    // El aviso no sobrevive a la siguiente acción que no cierra nada.
    assert_eq!(desk.run(Action::Home {}).notice, None);
}

/// Salir del ejemplo ficticio, que no usa almacén, no anuncia un bloqueo.
#[test]
fn notice_of_a_lock_does_not_follow_the_demo() {
    let mut desk = Desk::memory();
    assert_eq!(desk.run(Action::Demo {}).notice, Some(Notice::DemoStarted));
    assert_eq!(desk.run(Action::Home {}).notice, None);
}

/// Bloqueo desde fuera (inactividad, suspensión): mismo criterio.
#[test]
fn notice_of_an_external_lock_follows_the_same_rule() {
    let mut desk = Desk::memory();
    desk.controller.lock();
    assert_eq!(desk.controller.view().notice, None);
    desk.unlock(DesktopMode::Viewer);
    desk.controller.lock();
    assert_eq!(desk.controller.view().notice, Some(Notice::Locked));
}

/// La etiqueta que escribió la persona llega intacta, aunque se parezca al
/// nombre que la interfaz compone; un expediente sin etiqueta llega sin ella
/// y con el principio de su recibo.
#[test]
fn label_of_a_case_is_only_what_the_person_wrote() {
    let (mut desk, staged) = Desk::with_grant();
    desk.unlock(DesktopMode::Viewer);
    let listed = cases_of(desk.run(Action::List(List { page: 0 })));
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].label, None);
    assert_eq!(listed[0].id, staged.receipt_id);
    assert!(listed[0].id.starts_with(&listed[0].short_id));
    assert!(listed[0].short_id.len() < listed[0].id.len());

    let mut desk = Desk::unlocked(DesktopMode::Source);
    desk.draft_of(&["Texto ficticio"]);
    let written = "Recibo de marzo…";
    let preview_id = preview_id(desk.run(Action::PreviewInitial(PreviewInitial {
        label: written.into(),
        slots: vec![1],
    })));
    desk.save_to(desk.file("etiquetada.slines"));
    desk.run(Action::Commit(Commit {
        preview_id,
        confirm_all: true,
        codes: false,
    }));
    let listed = cases_of(desk.run(Action::List(List { page: 0 })));
    assert_eq!(listed[0].label.as_deref(), Some(written));
}

/// El formulario del tramo empieza en el primer registro que puede entrar en
/// uno: una barrera al principio queda fuera de los extremos.
#[test]
fn range_bounds_start_at_the_first_record_that_fits() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let chat = "21/12/26, 9:14 - Los mensajes y las llamadas están cifrados de extremo a extremo.\n\
                21/12/26, 9:15 - Iris: Primero\n\
                21/12/26, 9:16 - Iris: Segundo\n";
    let Screen::Import {
        rows,
        bounds,
        total,
        ..
    } = desk.import(".txt", chat.as_bytes()).screen
    else {
        panic!("Revisión de la importación")
    };
    assert_eq!(total, 3);
    assert!(rows[0].barrier && !rows[1].barrier);
    assert_eq!(bounds, Some(RangeBounds { first: 2, last: 3 }));
    // Lo que el formulario propone sin tocar nada es un tramo que se acepta.
    let proposed = desk.attempt(Action::PrepareRange(PrepareRange { start: 2, end: 2 }));
    assert_eq!(proposed.error, None);
    // Y sin ningún registro apto no hay extremos que proponer.
    desk.run(Action::ReviewPage(ReviewPage {
        page: 0,
        query: String::new(),
    }));
    desk.run(Action::MarkBarrier(MarkBarrier { record: 2 }));
    let Screen::Import { bounds, .. } = desk
        .run(Action::MarkBarrier(MarkBarrier { record: 3 }))
        .screen
    else {
        panic!("Revisión de la importación")
    };
    assert_eq!(bounds, None);
}

/// Las dos columnas de la vista previa enseñan el recibo como lo tendrá
/// quien recibe: las mismas posiciones, relleno incluido. El informe sigue
/// contando solo los mensajes del tramo.
#[test]
fn preview_columns_show_the_same_positions() {
    let positions = |lines: &[Line]| -> Vec<u16> {
        lines
            .iter()
            .map(|line| match line {
                Line::Private { position } | Line::Revealed { position, .. } => *position,
            })
            .collect()
    };
    let revealed = |lines: &[Line]| {
        lines
            .iter()
            .filter(|line| matches!(line, Line::Revealed { .. }))
            .count()
    };
    let mut desk = Desk::unlocked(DesktopMode::Source);
    desk.draft_of(&["Uno ficticio", "Dos ficticio", "Tres ficticio"]);
    let Screen::Preview { preview } = desk
        .run(Action::PreviewInitial(PreviewInitial {
            label: "Destino ficticio".into(),
            slots: vec![2],
        }))
        .screen
    else {
        panic!("Vista de consentimiento")
    };
    assert_eq!(positions(&preview.lines), positions(&preview.cumulative));
    // El recibo v2 tiene más posiciones que mensajes el tramo.
    assert!(preview.lines.len() > 3);
    assert_eq!(
        (revealed(&preview.lines), revealed(&preview.cumulative)),
        (1, 1)
    );
    let exposure = preview.exposure.expect("informe de la fuente");
    assert_eq!((exposure.total, exposure.shared), (3, 1));

    // En una ampliación, la salida enseña solo lo nuevo y el acumulado también
    // lo ya entregado, sobre las mismas posiciones.
    let (mut desk, staged) = Desk::with_request();
    desk.unlock(DesktopMode::Source);
    desk.offer(staged.file.clone());
    let Screen::Preview { preview } = desk.run(Action::ChooseExchange {}).screen else {
        panic!("Vista de consentimiento")
    };
    assert_eq!(positions(&preview.lines), positions(&preview.cumulative));
    assert_eq!(
        (revealed(&preview.lines), revealed(&preview.cumulative)),
        (1, 2)
    );
}

/// El lector abre el archivo del intercambio preparado y acepta lo que trae.
fn accept_staged(desk: &mut Desk, staged: &Staged) -> View {
    desk.offer(staged.file.clone());
    let ticket = preview_id(desk.run(Action::ChooseExchange {}));
    desk.run(Action::AcceptDelivery(AcceptDelivery {
        preview_id: ticket,
    }))
}

/// Volver a abrir una entrega inicial ya incorporada dice que no ha cambiado
/// nada, también después de cotejar el recibo: no vuelve a pedir el cotejo.
#[test]
fn notice_of_a_reopened_initial_delivery_says_nothing_changed() {
    let (mut desk, staged) = Desk::with_initial();
    desk.unlock(DesktopMode::Viewer);
    let first = accept_staged(&mut desk, &staged);
    assert_eq!(first.notice, Some(Notice::DeliveryVerified));
    assert_eq!(case_of(first).new_positions, [staged.delivered]);
    let id = staged.receipt_id.clone();
    assert!(desk.run(Action::Compare(Compare { id })).error.is_none());
    let (again, events) = capture(|| accept_staged(&mut desk, &staged));
    assert_eq!(again.notice, Some(Notice::AlreadyVerified));
    let accepted = named(&events, "delivery.accepted");
    assert_eq!(accepted[0]["result"], "already_applied");
    assert_eq!(accepted[0]["count"], 0);
    let case = case_of(again);
    assert!(case.new_positions.is_empty());
    assert_eq!(case.comparison, Some(Comparison::Matched));
}
