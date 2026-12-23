//! Ejemplo ficticio: etapas, marcas y guion.
use super::*;

#[test]
fn projection_demo_marks_what_the_example_delivered_and_asked() {
    use DemoPhase::{Delivered, Granted, Requested};
    let mut desk = Desk::memory();
    let marks = |view: View| {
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
            lines.iter().any(
                |line| matches!(line, Line::Revealed { position: shown, .. } if shown == position),
            )
        };
        // Lo señalado como ya entregado está siempre a la vista.
        assert!(authorized.iter().all(shown));
        (phase, authorized, proposed)
    };
    let step = |desk: &mut Desk, approve| marks(desk.run(Action::DemoStep(DemoStep { approve })));
    let started = desk.run(Action::Demo {});
    let Screen::Demo { script, .. } = &started.screen else {
        panic!("Ejemplo ficticio")
    };
    let (delivered, requested) = (script.delivered, script.requested);
    assert_eq!(marks(started), (Delivered, vec![], vec![]));
    assert_eq!(
        step(&mut desk, true),
        (Requested, vec![delivered], vec![requested])
    );
    // Denegada: se vuelve al principio sin nada señalado.
    assert_eq!(step(&mut desk, false), (Delivered, vec![], vec![]));
    assert_eq!(
        step(&mut desk, true),
        (Requested, vec![delivered], vec![requested])
    );
    assert_eq!(step(&mut desk, true), (Granted, vec![], vec![requested]));
}

#[test]
fn projection_demo_script_names_the_positions_the_example_uses() {
    let mut desk = Desk::memory();
    let walk = |view: View| {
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
    };
    // Al empezar solo está a la vista la posición entregada.
    // El lector tiene delante las dieciséis posiciones del recibo v2: el
    // resto del tramo y el relleno son huecos iguales.
    let (phase, script, lines, proposed, _) = walk(desk.run(Action::Demo {}));
    assert_eq!(phase, DemoPhase::Delivered);
    assert_eq!(lines.len(), 16);
    assert_eq!(revealed(&lines), [script.delivered]);
    assert_eq!(
        (script.withheld.clone(), script.requested),
        (vec![script.delivered - 2], script.delivered - 1)
    );
    assert!(proposed.is_empty());
    // El lector pide justo la posición del guion.
    let step = |desk: &mut Desk, approve| desk.run(Action::DemoStep(DemoStep { approve }));
    let (phase, asked, _, proposed, _) = walk(step(&mut desk, true));
    assert_eq!(phase, DemoPhase::Requested);
    assert_eq!(
        (asked, &proposed[..]),
        (script.clone(), &[script.requested][..])
    );
    // Concedida, lo que sigue privado es lo que el guion dice que no se entrega.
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
