//! La comprobación propia de lo recién firmado y los fallos de emisión que
//! no dependen de lo que la persona preparó.
use super::*;
use crate::source::delivery::Step;
use crate::{Entropy, EntropyUnavailable, test_support::issue_v2_at};

/// Fuente de azar que entrega `budget` veces y después falla.
struct Exhausted {
    budget: usize,
}
impl Entropy for Exhausted {
    fn fill(&mut self, bytes: &mut [u8]) -> Result<(), EntropyUnavailable> {
        self.budget = self.budget.checked_sub(1).ok_or(EntropyUnavailable)?;
        TestEntropy.fill(bytes)
    }
}

/// Peticiones de azar que bastan, con mucho margen, para emitir un tramo de
/// tres mensajes.
const ENOUGH_ENTROPY: usize = 256;

fn lines(count: u16) -> Vec<FrozenLine> {
    (1..=count)
        .map(|p| FrozenLine {
            alias: "A".into(),
            text: format!("MARCADOR_SINTETICO_{p:03}"),
        })
        .collect()
}

/// Sin azar no hay emisión: falle la fuente cuando falle, el resultado es
/// el fallo interno, con el paso que no pudo darse, y ningún expediente.
/// Los pasos salen en el orden en que se pide el azar.
#[test]
fn issuance_without_entropy_fails_naming_the_step_that_needed_it() {
    let mut steps: Vec<String> = Vec::new();
    let mut issued = false;
    // Con azar de sobra la emisión termina: si no lo hace, el fallo no es
    // del azar y la prueba no debe quedarse esperándolo.
    for budget in 0..ENOUGH_ENTROPY {
        let mut entropy = Exhausted { budget };
        let (result, events) = capture(|| {
            SourceCase::new_v2(lines(3), "Destino de prueba".into(), &mut entropy).map(|_| ())
        });
        if result.is_ok() {
            issued = true;
            break;
        }
        assert_eq!(result, Err(Error::Internal), "{budget}");
        let failed = named(&events, "issuance.failed");
        assert_eq!(failed.len(), 1, "{budget}");
        assert_eq!(failed[0]["level"], "ERROR");
        assert_eq!(failed[0]["error_code"], "PROTO_INTERNAL");
        assert!(named(&events, "issuance.created").is_empty(), "{budget}");
        let step = failed[0]["step"].as_str().unwrap().to_owned();
        if steps.last() != Some(&step) {
            steps.push(step);
        }
    }
    assert!(issued, "{steps:?}");
    assert_eq!(steps, ["offset", "key_generation", "issuer_id"]);
}

/// Un desplazamiento que no cabe en el cubo no se recorta ni se ajusta.
#[test]
fn issuance_at_an_offset_beyond_the_bucket_fails() {
    let slack = padded_slack(3);
    assert!(issue_v2_at(lines(3), "Destino de prueba".into(), slack).is_ok());
    let (result, events) =
        capture(|| issue_v2_at(lines(3), "Destino de prueba".into(), slack + 1).map(|_| ()));
    assert_eq!(result, Err(Error::Internal));
    let failed = named(&events, "issuance.failed");
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0]["step"], "offset");
}

/// Más mensajes de los que admite el mayor cubo: es un borrador que no
/// sirve, no un fallo interno, y no se pide azar para colocarlo.
#[test]
fn issuance_of_more_lines_than_the_largest_bucket_is_a_draft_error() {
    let mut entropy = Exhausted { budget: 0 };
    let (result, events) = capture(|| {
        SourceCase::new_v2(lines(257), "Destino de prueba".into(), &mut entropy).map(|_| ())
    });
    assert_eq!(result, Err(Error::Draft));
    let rejected = named(&events, "issuance.rejected");
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0]["reason"], "line_count");
    assert!(named(&events, "issuance.failed").is_empty());
}

/// Una entrega que no supera la comprobación propia no sale: firmar una
/// posición que el recibo no tiene deja el error y un único evento con el
/// paso.
#[test]
fn delivery_that_fails_its_own_check_is_not_produced() {
    let (source, _, _) = delivered(3, &[3]);
    let (result, events) = capture(|| source.delivery(&[9], None).map(|_| ()));
    // El error es el de la verificación: una posición fuera del recibo no
    // tiene la forma de una entrega.
    assert_eq!(result, Err(Error::Format));
    let failed = named(&events, "delivery.self_check_failed");
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0]["level"], "ERROR");
    assert_eq!(failed[0]["step"], "verify");
    assert!(named(&events, "delivery.signed").is_empty());
}

/// Un expediente cuyos mensajes ya no son los que firmó no supera su propia
/// comprobación: lo que leería un destinatario no es el tramo, y el paso que
/// lo dice es la comparación.
#[test]
fn self_check_of_a_case_whose_lines_are_not_the_signed_ones_fails_at_compare() {
    let mut source = source(3);
    let positions = source.real_positions();
    assert!(
        source
            .self_check(&positions, crate::viewer::Origin::External)
            .is_ok()
    );
    source.lines[0].text = "OTRO_TEXTO_SINTETICO".into();
    let failure = source
        .self_check(&positions, crate::viewer::Origin::External)
        .err()
        .unwrap();
    assert_eq!(failure.step.name(), "compare");
    assert_eq!(failure.error, Error::Profile);
}

/// Los nombres de los pasos son parte del contrato del registro: al emitir y
/// al restaurar, cada paso sale con el suyo.
#[test]
fn self_check_steps_have_fixed_names_when_issuing_and_when_restoring() {
    let named: Vec<_> = [
        Step::Presentation,
        Step::Sign,
        Step::Encode,
        Step::Envelope,
        Step::Verify,
        Step::Reverify,
        Step::Compare,
    ]
    .into_iter()
    .map(|step| (step.name(), step.restore_name()))
    .collect();
    assert_eq!(
        named,
        [
            ("presentation", "self_check_delivery"),
            ("sign", "self_check_delivery"),
            ("encode", "self_check_delivery"),
            ("envelope", "self_check_delivery"),
            ("verify", "self_check_delivery"),
            ("verify", "self_check_verify"),
            ("compare", "self_check_compare"),
        ]
    );
}

/// Lector que abrió la entrega de todo el tramo de una fuente con esos
/// mensajes.
fn reader_of_everything(lines: Vec<FrozenLine>) -> ViewerCase {
    let mut source = issue_v1(lines, "Destino de prueba".into()).unwrap();
    let all: Vec<u16> = (1..=source.total).collect();
    let preview = source.preview_initial_now(&all).unwrap();
    let initial = source.decide_now(preview, APPROVE_ALL).unwrap().unwrap();
    ViewerCase::open(verify_initial(&initial).unwrap())
}

/// La comprobación propia compara lo que leería un destinatario con el
/// tramo: solo coincide si ve todas las posiciones, cada una con su alias y
/// su texto.
#[test]
fn self_check_matches_only_a_reader_that_sees_exactly_the_span() {
    let source = source(3);
    assert!(source.matches_viewer(&reader_of_everything(lines(3))));
    // Menos posiciones, aunque las que hay coincidan.
    assert!(!source.matches_viewer(&reader_of_everything(lines(2))));
    // Una posición que debía verse y queda privada.
    let (_, partial, _) = delivered(3, &[3]);
    assert!(!source.matches_viewer(&partial));
    // El mismo texto con otro alias, y el mismo alias con otro texto.
    for (alias, text) in [
        ("B", "MARCADOR_SINTETICO_003"),
        ("A", "OTRO_TEXTO_SINTETICO"),
    ] {
        let mut changed = lines(3);
        changed[2] = FrozenLine {
            alias: alias.into(),
            text: text.into(),
        };
        assert!(
            !source.matches_viewer(&reader_of_everything(changed)),
            "{alias} {text}"
        );
    }
}

/// El desplazamiento se sortea entre cero y lo que sobra en el cubo: un
/// tramo que llena su cubo no tiene dónde moverse, y uno que no cabe en el
/// mayor no tiene cubo.
#[test]
fn padded_slack_is_what_is_left_of_the_smallest_bucket_that_holds_the_span() {
    use crate::source::issue::padded_slack;
    for (lines, slack) in [
        (1, Some(15)),
        (3, Some(13)),
        (16, Some(0)),
        (17, Some(15)),
        (256, Some(0)),
        (257, None),
        (usize::from(u16::MAX) + 1, None),
    ] {
        assert_eq!(padded_slack(lines), slack, "{lines}");
    }
}
