//! Emisión: lo que no comparten dos recibos, lo que no viaja y los borradores inservibles.
use super::*;
use crate::test_support::TestEntropy;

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
        assert!(!decoded.contains(source.recipient_label()));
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

/// Un tramo o un rótulo que no sirven para emitir tienen su propio rechazo,
/// distinto del de un documento que incumple el perfil.
#[test]
fn issuance_unusable_lines_or_label_have_their_own_rejection() {
    let label = || String::from("Destino de prueba");
    let refused = |lines: Vec<FrozenLine>, label: String| {
        SourceCase::new_v2(lines, label, &mut TestEntropy).err()
    };
    assert_eq!(refused(Vec::new(), label()), Some(Error::Draft));
    assert_eq!(
        refused(vec![line("Hola")], String::new()),
        Some(Error::Draft)
    );
    assert_eq!(
        refused(vec![line("Hola")], "x".repeat(65)),
        Some(Error::Draft)
    );
    assert_eq!(refused(vec![line("  ")], label()), Some(Error::Draft));
}

/// Una selección vacía, fuera del tramo, desordenada o repetida también.
#[test]
fn issuance_unusable_selection_has_its_own_rejection() {
    let source = source(3);
    for slots in [&[][..], &[0], &[4], &[2, 1], &[1, 1]] {
        assert_eq!(
            source.preview_initial_now(slots).err(),
            Some(Error::Draft),
            "{slots:?}"
        );
    }
}
