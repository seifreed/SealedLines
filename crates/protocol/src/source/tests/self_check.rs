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

/// El recibo es el menor cubo que contiene el tramo, y el desplazamiento va
/// de cero a lo que sobra en él: en el borde se emite, y uno más allá no se
/// recorta ni se ajusta. Un tramo que llena su cubo no tiene dónde moverse.
#[test]
fn issuance_places_the_span_within_the_smallest_bucket_that_holds_it() {
    for (count, bucket) in [(1, 16), (3, 16), (16, 16), (17, 32), (256, 256)] {
        let slack = bucket - count;
        let issued = issue_v2_at(lines(count), "Destino de prueba".into(), slack).unwrap();
        assert_eq!(issued.receipt_positions(), bucket, "{count}");
        assert_eq!(issued.first_position(), slack + 1, "{count}");
        let (result, events) = capture(|| {
            issue_v2_at(lines(count), "Destino de prueba".into(), slack + 1).map(|_| ())
        });
        assert_eq!(result, Err(Error::Internal), "{count}");
        let failed = named(&events, "issuance.failed");
        assert_eq!(failed.len(), 1, "{count}");
        assert_eq!(failed[0]["step"], "offset");
    }
}

/// Un borrador que no se puede emitir se rechaza antes de pedir azar: ni
/// para colocarlo ni para su clave.
#[test]
fn issuance_of_an_unusable_draft_asks_for_no_entropy() {
    for (count, label, reason) in [(0, "Destino de prueba", "line_count"), (3, " ", "label")] {
        let mut entropy = Exhausted { budget: 0 };
        let (result, events) =
            capture(|| SourceCase::new_v2(lines(count), label.into(), &mut entropy).map(|_| ()));
        assert_eq!(result, Err(Error::Draft), "{reason}");
        let rejected = named(&events, "issuance.rejected");
        assert_eq!(rejected.len(), 1, "{reason}");
        assert_eq!(rejected[0]["reason"], reason);
        assert!(named(&events, "issuance.failed").is_empty(), "{reason}");
    }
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

/// Una emisión que no supera su propia comprobación no existe, y nunca se
/// presenta como un rechazo de lo escrito: es un fallo interno, con el paso
/// y la causa en el registro. Aquí la alcanza un mensaje que cabe en su
/// límite pero cuya revelación, con cada carácter de control escrito como
/// escape, no cabe en el suyo.
#[test]
fn issuance_that_fails_its_own_check_is_an_internal_failure_naming_the_step() {
    let unfit = vec![FrozenLine {
        alias: "A".into(),
        text: "\u{1}".repeat(crate::TEXT_LIMIT),
    }];
    let (result, events) = capture(|| {
        SourceCase::new_v2(unfit, "Destino de prueba".into(), &mut TestEntropy).map(|_| ())
    });
    assert_eq!(result, Err(Error::Internal));
    let failed = named(&events, "issuance.self_check_failed");
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0]["level"], "ERROR");
    assert_eq!(failed[0]["error_code"], "PROTO_INTERNAL");
    assert_eq!(failed[0]["error_type"], "PROTO_LIMIT");
    assert_eq!(failed[0]["step"], "verify");
    assert!(named(&events, "issuance.created").is_empty());
}

/// Los nombres de los pasos son parte del contrato del registro: los de la
/// emisión que no pudo darse y los de la comprobación de lo recién firmado.
/// Los que ninguna entrada alcanza (codificar la clave recién generada,
/// firmar con ella, reunir las revelaciones, leer el sobre propio) solo
/// tienen aquí su nombre.
#[test]
fn issuance_and_self_check_steps_have_fixed_names() {
    use crate::source::issue::IssueStep;
    assert_eq!(
        [
            IssueStep::Offset,
            IssueStep::KeyGeneration,
            IssueStep::KeyEncoding,
            IssueStep::IssuerId,
            IssueStep::Receipt,
        ]
        .map(IssueStep::name),
        [
            "offset",
            "key_generation",
            "key_encoding",
            "issuer_id",
            "sd_jwt_issue"
        ]
    );
    assert_eq!(
        [Step::Presentation, Step::Sign, Step::Envelope, Step::Verify].map(Step::name),
        ["presentation", "sign", "envelope", "verify"]
    );
}

/// Lo que el expediente tiene por su tramo es lo que firmó: quien recibe la
/// entrega de todo el tramo lee esos mensajes, cada uno en su posición, y
/// el relleno queda privado.
#[test]
fn reader_of_the_whole_span_reads_the_lines_the_case_holds() {
    for mut source in [source(3), source_v2(3, 5)] {
        let all: Vec<u16> = (1..=3).map(|ordinal| source.position_of(ordinal)).collect();
        let preview = source.preview_initial_now(&all).unwrap();
        let initial = source.decide_now(preview, APPROVE_ALL).unwrap().unwrap();
        let reader = ViewerCase::open(verify_initial(&initial).unwrap());
        assert!(reader.visible_lines() == source.receipt_with(&all));
        let read: Vec<_> = reader
            .visible_lines()
            .into_iter()
            .filter_map(|line| match line {
                VisibleLine::Revealed { alias, text, .. } => Some(FrozenLine { alias, text }),
                VisibleLine::Private { .. } => None,
            })
            .collect();
        assert!(read == source.private_lines());
    }
}

/// Un expediente restaurado tiene por su tramo lo que dicen las
/// revelaciones del recibo guardado, en el orden de sus posiciones, las
/// guarde en el orden que las guarde.
#[test]
fn restored_case_holds_the_lines_its_receipt_discloses_in_position_order() {
    let (source, _, _) = delivered(3, &[3]);
    let stored: Value = serde_json::from_slice(&source.snapshot().unwrap()).unwrap();
    let full = stored["full"].as_str().unwrap();
    let mut parts: Vec<&str> = full.trim_end_matches('~').split('~').collect();
    parts[1..].reverse();
    let mut reordered = stored.clone();
    reordered["full"] = format!("{}~", parts.join("~")).into();
    let restored = SourceCase::restore(&serde_json::to_vec(&reordered).unwrap()).unwrap();
    assert!(restored.private_lines() == source.private_lines());
    assert!(restored.own_lines() == source.own_lines());
}
