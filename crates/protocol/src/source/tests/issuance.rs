//! Emisión: lo que no comparten dos recibos, lo que no viaja y los borradores inservibles.
use super::*;
use crate::{
    limits::{LABEL_LIMIT, TEXT_LIMIT},
    test_support::TestEntropy,
};

/// Dos emisiones del mismo tramo no comparten recibo, clave ni sales.
#[test]
fn issuances_of_the_same_span_share_no_receipt_key_or_salt() {
    let (first, second) = (source(3), source(3));
    assert_ne!(first.receipt_id, second.receipt_id);
    assert_ne!(first.key, second.key);
    assert_ne!(
        first.full.disclosures[0].salt,
        second.full.disclosures[0].salt
    );
}

/// V23: lo que viaja no lleva el texto privado, el rótulo del destinatario
/// ni la clave privada.
#[test]
fn deliveries_carry_no_private_text_label_or_private_key() {
    let (mut source, mut viewer, initial) = delivered(3, &[3]);
    let request = viewer.make_request(2, &mut TestEntropy).unwrap();
    let grant_two = grant_of(&mut source, &request, APPROVE);
    for bytes in [initial, grant_two] {
        let envelope = read_document(Document::Envelope, &bytes).unwrap();
        let (_, payload) = read_compact(envelope["delivery"].as_str().unwrap()).unwrap();
        let delivery = read_document(Document::Delivery, &payload).unwrap();
        let sd = SdJwt::parse(delivery["presentation"].as_str().unwrap(), &Sha256Hasher).unwrap();
        let (_, payload) = read_compact(&sd.jws).unwrap();
        let decoded = String::from_utf8(payload).unwrap();
        assert!(!decoded.contains("MARCADOR_SINTETICO_001"));
        assert_eq!(source.recipient_label(), LABEL);
        assert!(!decoded.contains(LABEL));
        assert!(
            sd.disclosures
                .iter()
                .all(|d| d.claim_value["text"] != "MARCADOR_SINTETICO_001")
        );
        assert_eq!(envelope.get("key").and_then(|k| k.get("d")), None);
    }
}

fn line(text: &str) -> FrozenLine {
    FrozenLine {
        alias: "A".into(),
        text: text.into(),
    }
}

/// La emisión se rechaza como borrador inservible, con un único aviso de
/// ese motivo y sin ningún error propio.
fn assert_issuance_refused(lines: Vec<FrozenLine>, label: &str, reason: &str, case: &str) {
    let (result, events) =
        capture(|| SourceCase::new_v2(lines, label.into(), &mut TestEntropy).map(|_| ()));
    assert_eq!(result, Err(Error::Draft), "{case}");
    let rejected = named(&events, "issuance.rejected");
    assert_eq!(rejected.len(), 1, "{case}");
    assert_eq!(rejected[0]["level"], "WARN", "{case}");
    assert_eq!(rejected[0]["reason"], reason, "{case}");
    assert!(named(&events, "issuance.failed").is_empty(), "{case}");
}

const LABEL: &str = "Destino de prueba";

/// Un tramo o un rótulo que no sirven para emitir tienen su propio rechazo,
/// distinto del de un documento que incumple el perfil.
#[test]
fn issuance_unusable_lines_or_label_have_their_own_rejection() {
    assert_issuance_refused(Vec::new(), LABEL, "line_count", "sin mensajes");
    for (label, case) in [
        (String::new(), "rótulo vacío"),
        ("  ".into(), "rótulo en blanco"),
        ("x".repeat(LABEL_LIMIT + 1), "rótulo largo"),
        // El límite del rótulo cuenta caracteres, no bytes.
        ("ñ".repeat(LABEL_LIMIT + 1), "rótulo largo de dos bytes"),
        ("\na".into(), "rótulo que empieza con un salto"),
        ("a\n".into(), "rótulo con salto"),
        ("a\u{7}b".into(), "rótulo con control"),
    ] {
        assert_issuance_refused(vec![line("Hola")], &label, "label", case);
    }
}

/// Cada condición de un mensaje emitible tiene su rechazo: alias de una
/// sola letra mayúscula y texto visible, dentro del límite, sin NUL ni
/// retorno de carro.
#[test]
fn issuance_line_with_unusable_alias_or_text_is_a_rejected_draft() {
    let aliased = |alias: &str| FrozenLine {
        alias: alias.into(),
        text: "Hola".into(),
    };
    for (unusable, case) in [
        (aliased(""), "sin alias"),
        (aliased("a"), "alias en minúscula"),
        (aliased("AB"), "alias de dos letras"),
        (aliased("1"), "alias que no es letra"),
        (line(""), "texto vacío"),
        (line("  "), "texto en blanco"),
        (line(&"x".repeat(TEXT_LIMIT + 1)), "texto largo"),
        // El límite del texto cuenta bytes: 4097 letras de dos bytes lo pasan
        // aunque sean menos de 8192 caracteres.
        (
            line(&"é".repeat(TEXT_LIMIT / 2 + 1)),
            "texto largo en bytes",
        ),
        (line("a\0"), "texto con NUL"),
        (line("a\r"), "texto con retorno"),
        (line("\0a"), "texto que empieza con NUL"),
        (line("a\0b"), "texto con NUL en medio"),
        (line("a\rb"), "texto con retorno en medio"),
    ] {
        assert_issuance_refused(vec![line("Hola"), unusable], LABEL, "line", case);
    }
}

/// Los límites son inclusivos: el rótulo y el texto más largos que caben se
/// emiten. El del rótulo son caracteres y el del texto, bytes: con letras de
/// dos bytes, 64 caracteres de rótulo y 8192 bytes de texto siguen cabiendo.
#[test]
fn issuance_accepts_label_and_text_exactly_at_their_limits() {
    for (letter, text_letters) in [("x", TEXT_LIMIT), ("é", TEXT_LIMIT / 2)] {
        let label = letter.repeat(LABEL_LIMIT);
        let lines = vec![line(&letter.repeat(text_letters))];
        let issued = SourceCase::new_v2(lines, label.clone(), &mut TestEntropy).unwrap();
        assert_eq!(issued.recipient_label(), label, "{letter}");
    }
}

/// Una selección vacía, fuera del tramo en todo o en parte, desordenada o
/// repetida también.
#[test]
fn issuance_unusable_selection_has_its_own_rejection() {
    let source = source(3);
    for slots in [&[][..], &[0], &[4], &[1, 4], &[2, 1], &[1, 1]] {
        assert_eq!(
            source.preview_initial_now(slots).err(),
            Some(Error::Draft),
            "{slots:?}"
        );
    }
}
