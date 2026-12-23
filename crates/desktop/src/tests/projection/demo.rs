//! Ejemplo ficticio: etapas, marcas y guion.
use super::*;
use DemoPhase::{Delivered, Granted, Requested};

/// Etapa, posiciones señaladas como ya entregadas y posiciones propuestas.
fn marks(view: View) -> (DemoPhase, Vec<u16>, Vec<u16>) {
    let Screen::Demo {
        phase,
        lines,
        authorized,
        proposed,
        ..
    } = view.screen
    else {
        panic!("Ejemplo ficticio")
    };
    let shown = |position: &u16| {
        lines
            .iter()
            .any(|line| matches!(line, Line::Revealed { position: shown, .. } if shown == position))
    };
    // Lo señalado como ya entregado está siempre a la vista.
    assert!(authorized.iter().all(shown));
    (phase, authorized, proposed)
}
fn step(desk: &mut Desk, approve: bool) -> View {
    desk.run(Action::DemoStep(DemoStep { approve }))
}
/// Ejemplo recién empezado. Devuelve su vista y las posiciones entregada y
/// pedida del guion.
fn started() -> (Desk, View, u16, u16) {
    let mut desk = Desk::memory();
    let started = desk.run(Action::Demo {});
    let Screen::Demo { script, .. } = &started.screen else {
        panic!("Ejemplo ficticio")
    };
    let (delivered, requested) = (script.delivered, script.requested);
    (desk, started, delivered, requested)
}

#[test]
fn projection_demo_started_marks_nothing() {
    let (_desk, started, _, _) = started();
    assert_eq!(marks(started), (Delivered, vec![], vec![]));
}
#[test]
fn projection_demo_requested_marks_what_was_delivered_and_what_is_asked() {
    let (mut desk, _, delivered, requested) = started();
    assert_eq!(
        marks(step(&mut desk, true)),
        (Requested, vec![delivered], vec![requested])
    );
}
/// Denegada: se vuelve al principio sin nada señalado.
#[test]
fn projection_demo_denied_marks_nothing_again() {
    let (mut desk, _, _, _) = started();
    step(&mut desk, true);
    assert_eq!(marks(step(&mut desk, false)), (Delivered, vec![], vec![]));
}
#[test]
fn projection_demo_requested_after_a_denial_marks_the_same() {
    let (mut desk, _, delivered, requested) = started();
    step(&mut desk, true);
    step(&mut desk, false);
    assert_eq!(
        marks(step(&mut desk, true)),
        (Requested, vec![delivered], vec![requested])
    );
}
#[test]
fn projection_demo_granted_marks_only_what_was_asked() {
    let (mut desk, _, _, requested) = started();
    step(&mut desk, true);
    assert_eq!(
        marks(step(&mut desk, true)),
        (Granted, vec![], vec![requested])
    );
}

/// Etapa, guion, líneas, posiciones propuestas y aviso de una vista del ejemplo.
fn walk(view: View) -> (DemoPhase, DemoScript, Vec<Line>, Vec<u16>, Option<Notice>) {
    let notice = view.notice;
    let Screen::Demo {
        phase,
        script,
        lines,
        proposed,
        exposure,
        ..
    } = view.screen
    else {
        panic!("Ejemplo ficticio")
    };
    // El informe cuenta los tres mensajes del tramo, nunca el relleno.
    assert_eq!(exposure.total, 3);
    (phase, script, lines, proposed, notice)
}

/// Al empezar solo está a la vista la posición entregada. El lector tiene
/// delante las dieciséis posiciones del recibo v2: el resto del tramo y el
/// relleno son huecos iguales.
#[test]
fn projection_demo_script_names_the_positions_shown_at_the_start() {
    let (_desk, started, _, _) = started();
    let (phase, script, lines, proposed, _) = walk(started);
    assert_eq!(phase, DemoPhase::Delivered);
    assert_eq!(lines.len(), 16);
    assert_eq!(revealed(&lines), [script.delivered]);
    assert_eq!(
        (script.withheld.clone(), script.requested),
        (vec![script.delivered - 2], script.delivered - 1)
    );
    assert!(proposed.is_empty());
}
/// El lector pide justo la posición del guion.
#[test]
fn projection_demo_script_names_the_position_the_viewer_asks_for() {
    let (mut desk, started, _, _) = started();
    let (_, script, _, _, _) = walk(started);
    let (phase, asked, _, proposed, _) = walk(step(&mut desk, true));
    assert_eq!(phase, DemoPhase::Requested);
    assert_eq!(
        (asked, &proposed[..]),
        (script.clone(), &[script.requested][..])
    );
}
/// Concedida, lo que sigue privado es lo que el guion dice que no se entrega.
#[test]
fn projection_demo_script_names_what_stays_private_once_granted() {
    let (mut desk, started, _, _) = started();
    let (_, script, _, _, _) = walk(started);
    step(&mut desk, true);
    let (phase, _, lines, _, notice) = walk(step(&mut desk, true));
    assert_eq!(phase, DemoPhase::Granted);
    assert_eq!(lines.len(), 16);
    assert_eq!(revealed(&lines), [script.requested, script.delivered]);
    assert_eq!(
        notice,
        Some(Notice::DemoGranted {
            position: script.requested
        })
    );
}
