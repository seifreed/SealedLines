//! Lo que proponen los formularios: los extremos del tramo, la búsqueda
//! vigente y las dos columnas de la vista previa.
use super::*;

/// Fuente con una conversación recién importada cuyo primer registro es una
/// barrera. Devuelve la pantalla de la importación.
fn import_with_a_leading_barrier() -> (Desk, Screen) {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let chat = "21/12/26, 9:14 - Los mensajes y las llamadas están cifrados de extremo a extremo.\n\
                21/12/26, 9:15 - Iris: Primero\n\
                21/12/26, 9:16 - Iris: Segundo\n";
    let screen = desk.import(".txt", chat.as_bytes()).screen;
    (desk, screen)
}

/// El formulario del tramo empieza en el primer registro que puede entrar en
/// uno: una barrera al principio queda fuera de los extremos.
#[test]
fn range_bounds_start_at_the_first_record_that_fits() {
    let (_desk, screen) = import_with_a_leading_barrier();
    let Screen::Import {
        rows,
        bounds,
        total,
        ..
    } = screen
    else {
        panic!("Revisión de la importación")
    };
    assert_eq!(total, 3);
    assert!(rows[0].barrier && !rows[1].barrier);
    assert_eq!(bounds, Some(RangeBounds { first: 2, last: 3 }));
}
/// Lo que el formulario propone sin tocar nada es un tramo que se acepta.
#[test]
fn range_bounds_proposed_by_the_form_are_accepted() {
    let (mut desk, _) = import_with_a_leading_barrier();
    let proposed = desk.attempt(Action::PrepareRange(PrepareRange { start: 2, end: 2 }));
    assert_eq!(proposed.error, None);
}
/// Y sin ningún registro apto no hay extremos que proponer.
#[test]
fn range_bounds_are_absent_when_no_record_fits() {
    let (mut desk, _) = import_with_a_leading_barrier();
    desk.run(Action::MarkBarrier(MarkBarrier { record: 2 }));
    let Screen::Import { bounds, .. } = desk
        .run(Action::MarkBarrier(MarkBarrier { record: 3 }))
        .screen
    else {
        panic!("Revisión de la importación")
    };
    assert_eq!(bounds, None);
}

/// La búsqueda que produjo la lista, tal como la proyecta el núcleo.
fn confirmed_query(screen: Screen) -> String {
    let Screen::Import { query, .. } = screen else {
        panic!("Revisión de la importación")
    };
    query
}
/// Una conversación recién importada se revisa sin filtro.
#[test]
fn import_query_is_empty_on_a_fresh_import() {
    let (_desk, screen) = import_with_a_leading_barrier();
    assert_eq!(confirmed_query(screen), "");
}
/// La lista dice con qué búsqueda se hizo: pasar de página no depende de lo
/// que la interfaz tenga escrito.
#[test]
fn import_query_is_the_one_that_produced_the_list() {
    let (mut desk, _) = import_with_a_leading_barrier();
    let query = "Segundo".to_owned();
    let screen = desk
        .run(Action::ReviewPage(ReviewPage { page: 0, query }))
        .screen;
    assert_eq!(confirmed_query(screen), "Segundo");
}
/// Lo que recalcula la lista entera la devuelve sin filtro.
#[test]
fn import_query_is_dropped_when_the_list_is_rebuilt() {
    let (mut desk, _) = import_with_a_leading_barrier();
    let query = "Segundo".to_owned();
    desk.run(Action::ReviewPage(ReviewPage { page: 0, query }));
    let screen = desk
        .run(Action::MarkBarrier(MarkBarrier { record: 3 }))
        .screen;
    assert_eq!(confirmed_query(screen), "");
}

fn positions(lines: &[Line]) -> Vec<u16> {
    lines
        .iter()
        .map(|line| match line {
            Line::Private { position } | Line::Revealed { position, .. } => *position,
        })
        .collect()
}
fn revealed(lines: &[Line]) -> usize {
    lines
        .iter()
        .filter(|line| matches!(line, Line::Revealed { .. }))
        .count()
}
/// Posiciones que `lines` enseña.
fn shown(lines: &[Line]) -> Vec<u16> {
    lines
        .iter()
        .filter_map(|line| match line {
            Line::Revealed { position, .. } => Some(*position),
            Line::Private { .. } => None,
        })
        .collect()
}
/// Vista previa de la entrega del segundo de tres mensajes.
fn initial_preview() -> PreviewView {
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
    preview
}

/// Las dos columnas de la vista previa enseñan el recibo como lo tendrá
/// quien recibe: las mismas posiciones, relleno incluido.
#[test]
fn preview_columns_show_the_same_positions() {
    let preview = initial_preview();
    assert_eq!(positions(&preview.lines), positions(&preview.cumulative));
    // El recibo v2 tiene más posiciones que mensajes el tramo.
    assert!(preview.lines.len() > 3);
    assert_eq!(
        (revealed(&preview.lines), revealed(&preview.cumulative)),
        (1, 1)
    );
}
/// Lo autorizado lo dice el núcleo: son las posiciones que el acumulado
/// enseña, y la interfaz no las deduce de las líneas.
#[test]
fn preview_authorized_is_what_the_cumulative_shows() {
    let preview = initial_preview();
    assert!(!preview.authorized.is_empty());
    assert_eq!(preview.authorized, shown(&preview.cumulative));
}
/// El informe sigue contando solo los mensajes del tramo.
#[test]
fn preview_exposure_counts_only_the_messages_of_the_span() {
    let preview = initial_preview();
    let exposure = preview.exposure.expect("informe de la fuente");
    assert_eq!((exposure.total, exposure.shared), (3, 1));
}
/// En una ampliación, la salida enseña solo lo nuevo y el acumulado también
/// lo ya entregado, sobre las mismas posiciones.
#[test]
fn preview_columns_of_a_grant_show_the_new_and_the_cumulative() {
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
