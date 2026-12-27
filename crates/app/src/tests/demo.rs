//! Ejemplo ficticio: el guion que recorre, qué enseña en cada etapa y que
//! las copias alteradas no cambian lo que el lector ve.
use super::bench::revealed;
use crate::{
    demo::{Demo, DemoError, Forgery, Instruments, Script, Stage, Step, Wording},
    policy::TICKET_LIFETIME,
    test_support::{DemoFiles as _, FakeClock},
};
use sealedlines_diagnostics::testing::{capture, named};
use sealedlines_protocol::{
    Decision, Envelope, Error, Operation,
    test_support::{SystemTimed as _, TestEntropy},
};

const APPROVE: Decision = Decision::Approve { confirm_all: false };

/// Textos sintéticos del ejemplo, con `count` mensajes.
fn wording(count: usize) -> Wording {
    Wording {
        label: "Destino ficticio".into(),
        other_label: "Otro destino ficticio".into(),
        texts: (1..=count)
            .map(|number| format!("Mensaje ficticio {number}"))
            .collect(),
    }
}

/// Ejemplo recién empezado, con su reloj.
fn started() -> (Demo, FakeClock) {
    let clock = FakeClock::new();
    let demo = start(&clock, 3).unwrap();
    (demo, clock)
}

fn start(clock: &FakeClock, texts: usize) -> Result<Demo, DemoError> {
    let mut tools = Instruments {
        clock,
        entropy: &mut TestEntropy,
    };
    Demo::start(&mut tools, wording(texts))
}

/// Avanza un paso del ejemplo con la decisión dada.
fn step(demo: &mut Demo, clock: &FakeClock, decision: Decision) -> Result<Step, DemoError> {
    let mut tools = Instruments {
        clock,
        entropy: &mut TestEntropy,
    };
    demo.step(&mut tools, decision)
}

fn check(demo: &mut Demo, clock: &FakeClock, forgery: Forgery) -> Result<(), DemoError> {
    let mut tools = Instruments {
        clock,
        entropy: &mut TestEntropy,
    };
    demo.check(&mut tools, forgery)
}

#[test]
fn demo_starts_with_one_delivery_and_nothing_asked() {
    let (demo, _) = started();
    let Script {
        delivered,
        requested,
        withheld,
    } = demo.script();
    assert_eq!(demo.stage(), Stage::Delivered);
    // Tres mensajes seguidos en el recibo: el primero no se enseña, el
    // segundo se pide y el tercero se entrega.
    assert_eq!(withheld.len(), 1);
    assert_eq!([requested, delivered], [withheld[0] + 1, withheld[0] + 2]);
    assert_eq!(revealed(&demo.viewer().visible_lines()), [delivered]);
    assert_eq!(revealed(&demo.delivered_span()), [delivered]);
    assert_eq!(demo.delivered_span().len(), 3);
    assert!(demo.authorized().is_empty());
    assert!(demo.proposed().is_empty());
    assert_eq!(demo.files().len(), 1);
    assert_eq!(demo.recipient_files().len(), 1);
}

/// El guion tiene tres mensajes: con otro número no hay ejemplo.
#[test]
fn demo_with_another_number_of_texts_is_a_draft_error() {
    let clock = FakeClock::new();
    for count in [0, 2, 4] {
        assert_eq!(
            start(&clock, count).err(),
            Some(DemoError::Protocol(Error::Draft))
        );
    }
}

#[test]
fn demo_request_shows_the_source_what_would_become_visible() {
    let (mut demo, clock) = started();
    let script = demo.script();
    let Ok(Step::Asked { lines }) = step(&mut demo, &clock, APPROVE) else {
        panic!("El primer paso es la petición del lector");
    };
    assert_eq!(revealed(&lines), [script.requested, script.delivered]);
    assert_eq!(demo.stage(), Stage::Requested);
    assert_eq!(demo.authorized(), [script.delivered]);
    assert_eq!(demo.proposed(), [script.requested]);
    // El destinatario tiene su entrega y la petición; nada se ha concedido.
    assert_eq!(demo.recipient_files().len(), 2);
    assert_eq!(demo.files().len(), 1);
    assert_eq!(revealed(&demo.viewer().visible_lines()), [script.delivered]);
}

/// Denegada, la petición queda decidida, el lector no ve nada nuevo y puede
/// volver a pedir; concedida después, la ve.
#[test]
fn demo_denied_request_can_be_asked_and_granted_later() {
    let (mut demo, clock) = started();
    let script = demo.script();
    step(&mut demo, &clock, APPROVE).unwrap();
    assert!(matches!(
        step(&mut demo, &clock, Decision::Deny),
        Ok(Step::Denied)
    ));
    assert_eq!(demo.stage(), Stage::Delivered);
    assert_eq!(demo.files().len(), 1);
    assert_eq!(demo.recipient_files().len(), 2);
    assert_eq!(demo.proposed(), Vec::<u16>::new());
    // La fuente ficticia recuerda la negativa, como la de verdad.
    let request = demo.recipient_files().remove(1);
    let again = demo.source().preview_request_now(request.as_bytes());
    assert!(again.unwrap().previously_denied());
    assert!(matches!(
        step(&mut demo, &clock, APPROVE),
        Ok(Step::Asked { .. })
    ));
    assert!(matches!(
        step(&mut demo, &clock, APPROVE),
        Ok(Step::Granted)
    ));
    assert_eq!(demo.stage(), Stage::Granted);
    assert_eq!(
        revealed(&demo.viewer().visible_lines()),
        [script.requested, script.delivered]
    );
    assert_eq!(demo.files().len(), 2);
    assert_eq!(demo.recipient_files().len(), 3);
    assert!(demo.authorized().is_empty());
    assert_eq!(demo.proposed(), [script.requested]);
    assert!(matches!(step(&mut demo, &clock, APPROVE), Ok(Step::Idle)));
}

/// Concedida a la primera, la petición sigue entre lo que el destinatario
/// conoce: su entrega, la ampliación y lo que pidió.
#[test]
fn demo_request_granted_at_once_stays_among_the_recipient_files() {
    let (mut demo, clock) = started();
    step(&mut demo, &clock, APPROVE).unwrap();
    assert!(matches!(
        step(&mut demo, &clock, APPROVE),
        Ok(Step::Granted)
    ));
    let shown = demo.recipient_files();
    assert_eq!(shown.len(), 3);
    assert_eq!(shown[1].as_bytes(), demo.files()[1]);
    let request = Envelope::read(shown[2].as_bytes()).unwrap();
    assert_eq!(request.kind(), Operation::Request);
}

/// Si la fuente tarda en decidir más de lo que vale una vista, cada paso
/// prepara la suya: el ejemplo no caduca.
#[test]
fn demo_decision_taken_late_is_still_applied() {
    let (mut demo, clock) = started();
    step(&mut demo, &clock, APPROVE).unwrap();
    clock.advance(TICKET_LIFETIME);
    assert!(matches!(
        step(&mut demo, &clock, APPROVE),
        Ok(Step::Granted)
    ));
}

#[test]
fn demo_forgeries_are_only_checked_once_the_context_is_granted() {
    let (mut demo, clock) = started();
    let refuses_both = |demo: &mut Demo, stage: Stage| {
        assert_eq!(demo.stage(), stage);
        for forgery in [Forgery::OtherReceipt, Forgery::Tampered] {
            assert_eq!(check(demo, &clock, forgery), Err(DemoError::NotGranted));
        }
    };
    refuses_both(&mut demo, Stage::Delivered);
    // Pedida y sin decidir tampoco: la ampliación aún no existe.
    step(&mut demo, &clock, APPROVE).unwrap();
    refuses_both(&mut demo, Stage::Requested);
}

#[test]
fn demo_reader_rejects_both_forgeries_and_keeps_what_it_saw() {
    let (mut demo, clock) = started();
    step(&mut demo, &clock, APPROVE).unwrap();
    step(&mut demo, &clock, APPROVE).unwrap();
    let before = revealed(&demo.viewer().visible_lines());
    for forgery in [Forgery::OtherReceipt, Forgery::Tampered] {
        assert_eq!(check(&mut demo, &clock, forgery), Ok(()));
        assert_eq!(revealed(&demo.viewer().visible_lines()), before);
    }
    assert_eq!(demo.files().len(), 2);
}

/// Una entrega que el lector ya tiene no es una copia rechazada: la da por
/// buena sin cambiar nada (`AlreadyApplied`). Presentada como falsificación,
/// el ejemplo dice que el verificador la aceptó, aunque la lectura no cambie.
#[test]
fn demo_delivery_the_reader_already_holds_is_not_a_refused_copy() {
    let (mut demo, clock) = started();
    step(&mut demo, &clock, APPROVE).unwrap();
    step(&mut demo, &clock, APPROVE).unwrap();
    let before = revealed(&demo.viewer().visible_lines());
    let held: Vec<Vec<u8>> = demo.files().into_iter().map(<[u8]>::to_vec).collect();
    assert_eq!(held.len(), 2);
    for delivery in held {
        assert_eq!(demo.present(&delivery), Err(DemoError::VerifierAccepted));
        assert_eq!(revealed(&demo.viewer().visible_lines()), before);
    }
    // Lo que no es ni un documento sí se rechaza, y nada cambia.
    assert_eq!(demo.present(b"no es una entrega"), Ok(()));
}

/// Cada copia se rechaza por lo que es: la de otro recibo es una entrega
/// auténtica de otro expediente, y la alterada no supera la firma. Un
/// archivo ilegible también se rechazaría, pero no probaría nada.
#[test]
fn demo_forgeries_are_refused_for_what_each_one_is() {
    let (mut demo, clock) = started();
    step(&mut demo, &clock, APPROVE).unwrap();
    step(&mut demo, &clock, APPROVE).unwrap();
    let (result, events) = capture(|| check(&mut demo, &clock, Forgery::OtherReceipt));
    assert_eq!(result, Ok(()));
    let rejected = named(&events, "delivery.rejected");
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0]["reason"], "receipt");
    assert_eq!(rejected[0]["error_code"], "PROTO_RECEIPT_CONFLICT");
    assert!(named(&events, "signature.rejected").is_empty());
    let (result, events) = capture(|| check(&mut demo, &clock, Forgery::Tampered));
    assert_eq!(result, Ok(()));
    let rejected = named(&events, "signature.rejected");
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0]["error_code"], "PROTO_SIGNATURE");
}

/// Lo que el destinatario conoce se enseña tal cual: el texto de cada
/// archivo, la entrega primero y la petición después.
#[test]
fn demo_recipient_files_are_the_text_of_each_document() {
    let (mut demo, clock) = started();
    step(&mut demo, &clock, APPROVE).unwrap();
    let shown = demo.recipient_files();
    assert_eq!(shown[0].as_bytes(), demo.files()[0]);
    let request = Envelope::read(shown[1].as_bytes()).unwrap();
    assert_eq!(request.kind(), Operation::Request);
}

#[test]
fn demo_stages_and_forgeries_have_fixed_names_for_the_log() {
    assert_eq!(
        [Stage::Delivered, Stage::Requested, Stage::Granted].map(Stage::name),
        ["delivered", "requested", "granted"]
    );
    assert_eq!(
        [Forgery::OtherReceipt, Forgery::Tampered].map(Forgery::name),
        ["other_receipt", "tampered"]
    );
}
