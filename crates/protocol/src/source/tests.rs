use super::SourceCase;
use crate::{
    Decision, Error, FrozenLine, ImportResult, ViewerCase, VisibleLine,
    entropy::uniform,
    test_support::{
        Document, FormatVersion as _, ReceiptLayout as _, SystemTimed as _, issue_v1, read_compact,
        read_document,
    },
    verify_initial,
};
use affinidi_sd_jwt::{JwtSigner, SdHasher, SdJwt, Sha256Hasher};
use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use serde_json::{Value, json};
use std::{collections::BTreeSet, time::Instant};
/// Aprobar una vista que no deja todo el tramo a la vista.
const APPROVE: Decision = Decision::Approve { confirm_all: false };
/// Aprobar confirmando que todo el tramo quedará visible.
const APPROVE_ALL: Decision = Decision::Approve { confirm_all: true };
fn source(n: u16) -> SourceCase {
    issue_v1(
        (1..=n)
            .map(|p| FrozenLine {
                alias: "A".into(),
                text: format!("MARCADOR_SINTETICO_{p:03}"),
            })
            .collect(),
        "Destino de prueba".into(),
    )
    .unwrap()
}
#[test]
fn v07_v11_v15_new_roundtrip_cancellation_reactivation_and_recovery() {
    let mut source = source(3);
    let preview = source.preview_initial_now(&[3]).unwrap();
    assert!(matches!(
        preview.output()[0],
        VisibleLine::Private { position: 1 }
    ));
    let initial = source.decide_now(preview, APPROVE).unwrap().unwrap();
    assert_eq!(source.retry_export(None).unwrap(), initial);
    let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap()).unwrap();
    let request = viewer.make_request(2).unwrap();
    assert_eq!(viewer.make_request(2).unwrap(), request);
    let preview = source.preview_request_now(&request).unwrap();
    assert_eq!(preview.cumulative(), &[2, 3]);
    let grant = source.decide_now(preview, APPROVE).unwrap().unwrap();
    viewer.cancel_request(2).unwrap();
    assert_eq!(viewer.incorporate(&grant), Err(Error::RequestMismatch));
    assert_eq!(viewer.make_request(2), Err(Error::RequestMismatch));
    viewer.reactivate_request(2).unwrap();
    assert_eq!(viewer.make_request(2).unwrap(), request);
    assert_eq!(viewer.incorporate(&grant), Ok(ImportResult::Applied));
    assert_eq!(viewer.incorporate(&grant), Ok(ImportResult::AlreadyApplied));
    assert!(matches!(
        viewer.visible_lines()[0],
        VisibleLine::Private { .. }
    ));
    let request: Value = serde_json::from_slice(&request).unwrap();
    assert_eq!(
        source.retry_export(request["requestId"].as_str()).unwrap(),
        grant
    );
    let independent = super::tests::source(3);
    assert_ne!(independent.receipt_id, source.receipt_id);
    assert_ne!(independent.key, source.key);
    assert_ne!(
        independent.full.disclosures[0].salt,
        source.full.disclosures[0].salt
    );
}
#[test]
fn v14_v17_v18_rejection_full_consent_and_stale_previews() {
    let mut source = source(2);
    let stale = source.preview_initial_now(&[1]).unwrap();
    let initial = source
        .decide_now(source.preview_initial_now(&[2]).unwrap(), APPROVE)
        .unwrap()
        .unwrap();
    assert!(matches!(
        source.decide_now(stale, APPROVE),
        Err(Error::StalePreview)
    ));
    let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap()).unwrap();
    let request = viewer.make_request(1).unwrap();
    assert!(
        source
            .decide_now(
                source.preview_request_now(&request).unwrap(),
                Decision::Deny
            )
            .unwrap()
            .is_none()
    );
    let preview = source.preview_request_now(&request).unwrap();
    assert!(preview.previously_denied());
    assert!(preview.all_visible());
    assert!(matches!(
        source.decide_now(preview, APPROVE),
        Err(Error::ConsentRequired)
    ));
    let mut expired = source.preview_request_now(&request).unwrap();
    expired.expires = Instant::now();
    assert!(matches!(
        source.decide_now(expired, APPROVE_ALL),
        Err(Error::StalePreview)
    ));
    let grant = source
        .decide_now(source.preview_request_now(&request).unwrap(), APPROVE_ALL)
        .unwrap()
        .unwrap();
    viewer.incorporate(&grant).unwrap();
    assert_eq!(viewer.visible_lines().len(), 2);
}
#[test]
fn v09_signed_selection_mismatch_rejected_without_state_change() {
    let source = source(3);
    let initial = source.delivery(&[3], None).unwrap();
    let mut envelope: Value = serde_json::from_slice(&initial).unwrap();
    let (_, payload) = read_compact(envelope["delivery"].as_str().unwrap()).unwrap();
    let mut payload: Value = serde_json::from_slice(&payload).unwrap();
    payload["slots"] = json!([2]);
    envelope["delivery"] = source
        .signer
        .sign_jwt(&json!({"typ":"sealedlines-delivery+jwt"}), &payload)
        .unwrap()
        .into();
    assert!(matches!(
        verify_initial(&serde_json::to_vec(&envelope).unwrap()),
        Err(Error::Profile)
    ));
}
#[test]
fn v11_256_positions_and_nonconsecutive_selection() {
    let mut source = source(256);
    assert!(source.preview_initial_now(&[]).is_err());
    let preview = source.preview_initial_now(&[1, 128, 256]).unwrap();
    let initial = source.decide_now(preview, APPROVE).unwrap().unwrap();
    assert_eq!(
        verify_initial(&initial).unwrap().positions(),
        vec![1, 128, 256]
    );
    let source = super::tests::source(256);
    let bytes = source
        .delivery(&(1..=256).collect::<Vec<_>>(), None)
        .unwrap();
    assert_eq!(verify_initial(&bytes).unwrap().positions().len(), 256);
}

#[test]
fn v14_request_id_cannot_be_reused_for_another_position() {
    let mut source = source(3);
    let initial = source
        .decide_now(source.preview_initial_now(&[3]).unwrap(), APPROVE)
        .unwrap()
        .unwrap();
    let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap()).unwrap();
    let request = viewer.make_request(1).unwrap();
    source
        .decide_now(
            source.preview_request_now(&request).unwrap(),
            Decision::Deny,
        )
        .unwrap();
    let mut changed: Value = serde_json::from_slice(&request).unwrap();
    changed["slot"] = json!(2);
    assert!(matches!(
        source.preview_request_now(&serde_json::to_vec(&changed).unwrap()),
        Err(Error::RequestMismatch)
    ));
    let source = SourceCase::restore(&source.snapshot().unwrap()).unwrap();
    assert!(
        source
            .preview_request_now(&request)
            .unwrap()
            .previously_denied()
    );
    assert!(matches!(
        source.preview_request_now(&serde_json::to_vec(&changed).unwrap()),
        Err(Error::RequestMismatch)
    ));
}

#[test]
fn v12_signed_receipt_profile_errors() {
    let source = source(3);
    let initial = source.delivery(&[3], None).unwrap();
    let envelope: Value = serde_json::from_slice(&initial).unwrap();
    let (_, payload) = read_compact(envelope["delivery"].as_str().unwrap()).unwrap();
    let delivery: Value = serde_json::from_slice(&payload).unwrap();
    let presentation = delivery["presentation"].as_str().unwrap();
    let (receipt_jws, disclosures) = presentation.split_once('~').unwrap();
    let (_, bytes) = read_compact(receipt_jws).unwrap();
    let receipt: Value = serde_json::from_slice(&bytes).unwrap();
    for variant in 0..5 {
        let mut receipt = receipt.clone();
        match variant {
            0 => {
                receipt.as_object_mut().unwrap().remove("m002");
            }
            1 => {
                receipt["m002"] = receipt["m001"].clone();
            }
            2 => {
                receipt["m004"] = receipt["m003"].clone();
            }
            3 => {
                receipt["n"] = json!(257);
            }
            _ => {
                // La revelación de m003 no puede ocupar una casilla de nombre distinto.
                let third = receipt["m003"].clone();
                receipt["m003"] = receipt["m002"].clone();
                receipt["m002"] = third;
            }
        }
        let receipt = source
            .signer
            .sign_jwt(&json!({"typ":"sealedlines+sd-jwt"}), &receipt)
            .unwrap();
        let mut delivery = delivery.clone();
        delivery["receiptId"] = Sha256Hasher.hash_b64(receipt.as_bytes()).into();
        delivery["presentation"] = format!("{receipt}~{disclosures}").into();
        let outer = source
            .signer
            .sign_jwt(&json!({"typ":"sealedlines-delivery+jwt"}), &delivery)
            .unwrap();
        let bytes =
            serde_json::to_vec(&json!({"v":1,"kind":"initial","key":source.key,"delivery":outer}))
                .unwrap();
        assert!(verify_initial(&bytes).is_err());
    }
}

#[test]
fn v10_v16_v23_reverse_order_conflict_and_private_markers() {
    let mut source = source(3);
    let initial = source
        .decide_now(source.preview_initial_now(&[3]).unwrap(), APPROVE)
        .unwrap()
        .unwrap();
    let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap()).unwrap();
    let request_one = viewer.make_request(1).unwrap();
    let request_two = viewer.make_request(2).unwrap();
    let grant_two = source
        .decide_now(source.preview_request_now(&request_two).unwrap(), APPROVE)
        .unwrap()
        .unwrap();
    let grant_one = source
        .decide_now(
            source.preview_request_now(&request_one).unwrap(),
            APPROVE_ALL,
        )
        .unwrap()
        .unwrap();
    viewer.incorporate(&grant_one).unwrap();
    viewer.incorporate(&grant_two).unwrap();
    let before = viewer.visible_lines();
    let id: Value = serde_json::from_slice(&request_two).unwrap();
    let conflict = source.delivery(&[1], id["requestId"].as_str()).unwrap();
    assert_eq!(viewer.incorporate(&conflict), Err(Error::RequestMismatch));
    assert!(viewer.visible_lines() == before);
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

use sealedlines_diagnostics::testing::{capture, capture_lines, named};
use sealedlines_diagnostics::{Config, Format};

/// Mayor desplazamiento de un tramo de `count` mensajes en su cubo.
fn padded_slack(count: u16) -> u16 {
    let bucket = [16, 32, 64, 128, 256]
        .into_iter()
        .find(|bucket| *bucket >= count)
        .unwrap();
    bucket - count
}
/// Tramo sintético v2 con el desplazamiento fijado o aleatorio.
fn source_v2(n: u16, offset: Option<u16>) -> SourceCase {
    SourceCase::issue_padded(
        (1..=n)
            .map(|p| FrozenLine {
                alias: "A".into(),
                text: if p == n {
                    "MENSAJE_REVELADO_SINTETICO".into()
                } else {
                    format!("MARCADOR_SINTETICO_{p:03}")
                },
            })
            .collect(),
        "Destino de prueba".into(),
        offset.unwrap_or_else(|| uniform(padded_slack(n))),
    )
    .unwrap()
}
/// Contenido firmado de la entrega y del recibo de un archivo de intercambio.
fn signed(file: &[u8]) -> (Value, Value) {
    let envelope = read_document(Document::Envelope, file).unwrap();
    let (_, payload) = read_compact(envelope["delivery"].as_str().unwrap()).unwrap();
    let delivery = read_document(Document::Delivery, &payload).unwrap();
    let receipt = delivery["presentation"]
        .as_str()
        .unwrap()
        .split('~')
        .next()
        .unwrap();
    let (_, payload) = read_compact(receipt).unwrap();
    let receipt = read_document(Document::Receipt, &payload).unwrap();
    (delivery, receipt)
}
#[test]
fn v2_roundtrip_pads_the_receipt_and_keeps_requests_and_consent() {
    let mut source = source_v2(3, None);
    assert_eq!(source.format_version(), 2);
    assert_eq!(source.receipt_positions(), 16);
    let first = source.first_position();
    assert!((1..=14).contains(&first));
    // La selección usa posiciones del recibo; el relleno no se puede elegir.
    let filler = if first > 1 { 1 } else { 16 };
    let initial = v2_initial_reveals_one_position(&mut source, first, filler);
    let (delivery, receipt) = signed(&initial);
    assert_eq!(delivery["v"], 2);
    assert_eq!(receipt["v"], 2);
    assert_eq!(receipt["n"], 16);
    assert_eq!(delivery["slots"], json!([first + 2]));
    let mut viewer = v2_viewer_sees_the_padded_receipt(&initial, first);
    v2_filler_request_leaves_no_trace(&mut source, &mut viewer, filler);
    v2_grant_keeps_the_receipt(&mut source, &mut viewer, first, &receipt);
    v2_last_message_requires_full_consent(&mut source, &mut viewer, first);
    v2_restore_recovers_the_offset(&source, &viewer, first);
}
/// Entrega inicial con el último mensaje; el relleno no se puede elegir.
fn v2_initial_reveals_one_position(source: &mut SourceCase, first: u16, filler: u16) -> Vec<u8> {
    assert!(matches!(
        source.preview_initial_now(&[filler]),
        Err(Error::Draft)
    ));
    let preview = source.preview_initial_now(&[first + 2]).unwrap();
    assert_eq!(preview.output().len(), 16);
    assert_eq!(
        preview
            .output()
            .iter()
            .filter(|l| matches!(l, VisibleLine::Revealed { .. }))
            .count(),
        1
    );
    source.decide_now(preview, APPROVE).unwrap().unwrap()
}
/// El visor ve las 16 posiciones y solo el mensaje revelado.
fn v2_viewer_sees_the_padded_receipt(initial: &[u8], first: u16) -> ViewerCase {
    let verified = verify_initial(initial).unwrap();
    assert_eq!(verified.format_version(), 2);
    let viewer = ViewerCase::open(verified).unwrap();
    assert_eq!(viewer.format_version(), 2);
    let visible = viewer.visible_lines();
    assert_eq!(visible.len(), 16);
    for line in &visible {
        match line {
            VisibleLine::Revealed {
                position,
                alias,
                text,
            } => {
                assert_eq!(*position, first + 2);
                assert_eq!(alias, "A");
                assert_eq!(text, "MENSAJE_REVELADO_SINTETICO");
            }
            VisibleLine::Private { .. } => {}
        }
    }
    viewer
}
/// Una petición sobre relleno es válida para el visor, que no lo distingue,
/// y la fuente solo puede descartarla: ni archivo ni cambio de estado.
fn v2_filler_request_leaves_no_trace(
    source: &mut SourceCase,
    viewer: &mut ViewerCase,
    filler: u16,
) {
    let request = viewer.make_request(filler).unwrap();
    let before = source.snapshot().unwrap();
    let revision = source.revision();
    assert!(matches!(
        source.preview_request_now(&request),
        Err(Error::Filler)
    ));
    assert_eq!(*source.snapshot().unwrap(), *before);
    assert_eq!(source.revision(), revision);
}
/// Petición y ampliación de una posición real, como en la v1.
fn v2_grant_keeps_the_receipt(
    source: &mut SourceCase,
    viewer: &mut ViewerCase,
    first: u16,
    receipt: &Value,
) {
    let request = viewer.make_request(first + 1).unwrap();
    let envelope: Value = serde_json::from_slice(&request).unwrap();
    assert_eq!(envelope["v"], 1, "la petición no tiene versión 2");
    let preview = source.preview_request_now(&request).unwrap();
    assert_eq!(preview.cumulative(), &[first + 1, first + 2]);
    assert!(!preview.all_visible());
    let grant = source.decide_now(preview, APPROVE).unwrap().unwrap();
    let (delivery, receipt_again) = signed(&grant);
    assert_eq!(delivery["v"], 2);
    assert_eq!(
        receipt_again, *receipt,
        "el recibo se conserva literalmente"
    );
    assert_eq!(viewer.incorporate(&grant), Ok(ImportResult::Applied));
    assert_eq!(viewer.incorporate(&grant), Ok(ImportResult::AlreadyApplied));
}
/// El último mensaje real exige la confirmación de exposición total,
/// aunque el destinatario siga viendo posiciones privadas.
fn v2_last_message_requires_full_consent(
    source: &mut SourceCase,
    viewer: &mut ViewerCase,
    first: u16,
) {
    let request = viewer.make_request(first).unwrap();
    let preview = source.preview_request_now(&request).unwrap();
    assert!(preview.all_visible());
    assert!(matches!(
        source.decide_now(preview, APPROVE),
        Err(Error::ConsentRequired)
    ));
    let grant = source
        .decide_now(source.preview_request_now(&request).unwrap(), APPROVE_ALL)
        .unwrap()
        .unwrap();
    viewer.incorporate(&grant).unwrap();
    let revealed: Vec<_> = viewer
        .visible_lines()
        .iter()
        .filter_map(|l| match l {
            VisibleLine::Revealed { position, .. } => Some(*position),
            VisibleLine::Private { .. } => None,
        })
        .collect();
    assert_eq!(revealed, [first, first + 1, first + 2]);
}
/// Restaurar repite toda la verificación y recupera el desplazamiento.
fn v2_restore_recovers_the_offset(source: &SourceCase, viewer: &ViewerCase, first: u16) {
    let restored = SourceCase::restore(&source.snapshot().unwrap()).unwrap();
    assert_eq!(restored.format_version(), 2);
    assert_eq!(restored.first_position(), first);
    assert_eq!(restored.receipt_positions(), 16);
    assert!(restored.private_lines() == source.private_lines());
    assert_eq!(restored.authorized(), [first, first + 1, first + 2]);
    let restored = ViewerCase::restore(&viewer.snapshot().unwrap()).unwrap();
    assert_eq!(restored.format_version(), 2);
    assert!(restored.visible_lines() == viewer.visible_lines());
}
#[test]
fn v2_real_size_is_not_deducible_inside_the_bucket() {
    // Mismo mensaje revelado en la misma posición para todos los tamaños
    // de cada cubo: lo que viaja no puede depender del tamaño real.
    for (bucket, sizes) in [(16u16, 1..=16u16), (32, 17..=32)] {
        let mut lengths = BTreeSet::new();
        let mut shapes = BTreeSet::new();
        for size in sizes {
            let mut source = source_v2(size, Some(bucket - size));
            assert_eq!(source.receipt_positions(), bucket);
            let initial = source
                .decide_now(
                    source.preview_initial_now(&[bucket]).unwrap(),
                    Decision::Approve {
                        confirm_all: size == 1,
                    },
                )
                .unwrap()
                .unwrap();
            lengths.insert(initial.len());
            let (delivery, mut receipt) = signed(&initial);
            assert_eq!(delivery["slots"], json!([bucket]));
            assert_eq!(
                delivery["presentation"]
                    .as_str()
                    .unwrap()
                    .matches('~')
                    .count(),
                2,
                "solo viaja la revelación elegida"
            );
            // Cada posición, real o de relleno, es un único resumen distinto
            // de 32 octetos: nada las distingue por su forma.
            let mut digests = BTreeSet::new();
            for position in 1..=bucket {
                let slot = receipt[format!("m{position:03}")].as_object_mut().unwrap();
                assert_eq!(slot.len(), 1);
                let list = slot["_sd"].as_array_mut().unwrap();
                assert_eq!(list.len(), 1);
                let digest = list[0].as_str().unwrap().to_owned();
                assert_eq!(BASE64_URL_SAFE_NO_PAD.decode(&digest).unwrap().len(), 32);
                assert!(digests.insert(digest));
                list[0] = "RESUMEN".into();
            }
            // Sin los valores aleatorios, el recibo es el mismo documento.
            receipt["iss"] = "EMISOR".into();
            shapes.insert(serde_json::to_string(&receipt).unwrap());
        }
        assert_eq!(lengths.len(), 1, "cubo {bucket}: {lengths:?}");
        assert_eq!(shapes.len(), 1, "cubo {bucket}");
    }
    // Contraste: en la v1 el mismo caso delata el tamaño exacto.
    let v1: BTreeSet<_> = [1u16, 2, 16]
        .into_iter()
        .map(|size| {
            let source = source(size);
            let (_, receipt) = signed(&source.delivery(&[size], None).unwrap());
            receipt["n"].as_u64().unwrap()
        })
        .collect();
    assert_eq!(v1.len(), 3);
}
#[test]
fn v2_buckets_and_offset_stay_inside_the_receipt() {
    for (size, bucket) in [
        (1u16, 16u16),
        (16, 16),
        (17, 32),
        (33, 64),
        (65, 128),
        (129, 256),
        (256, 256),
    ] {
        let source = source_v2(size, None);
        assert_eq!(source.receipt_positions(), bucket, "{size}");
        assert!(source.first_position() + size - 1 <= bucket, "{size}");
        let restored = {
            let mut source = source;
            let last = source.first_position() + size - 1;
            source
                .decide_now(
                    source.preview_initial_now(&[last]).unwrap(),
                    Decision::Approve {
                        confirm_all: size == 1,
                    },
                )
                .unwrap();
            SourceCase::restore(&source.snapshot().unwrap()).unwrap()
        };
        assert_eq!(restored.receipt_positions(), bucket);
        assert_eq!(restored.private_lines().len(), usize::from(size));
    }
    // Un desplazamiento que saque el tramo del cubo no se emite.
    assert!(
        SourceCase::issue_padded(
            vec![FrozenLine {
                alias: "A".into(),
                text: "Texto sintético".into()
            }],
            "Destino de prueba".into(),
            16,
        )
        .is_err()
    );
    // El muestreo cubre todo su rango sin salir de él y sin sesgo grosero.
    for max in [0u16, 1, 13, 15, 127, 255] {
        let mut counts = vec![0u32; usize::from(max) + 1];
        let draws = 400 * (u32::from(max) + 1);
        for _ in 0..draws {
            counts[usize::from(uniform(max))] += 1;
        }
        assert!(
            counts.iter().all(|c| (200..=600).contains(c)),
            "{max}: {counts:?}"
        );
    }
    // Emisiones reales: el desplazamiento cambia de una a otra.
    let firsts: BTreeSet<_> = (0..24)
        .map(|_| source_v2(3, None).first_position())
        .collect();
    assert!(firsts.len() > 1);
    assert!(firsts.iter().all(|first| (1..=14).contains(first)));
}
#[test]
fn v2_version_mix_and_unknown_buckets_are_rejected() {
    let v1 = source(3);
    let v2 = source_v2(3, Some(0));
    let resign = |source: &SourceCase, typ: &str, payload: &Value| {
        source
            .signer
            .sign_jwt(&json!({"typ":typ}), payload)
            .unwrap()
    };
    for (source, other) in [(&v1, 2), (&v2, 1)] {
        let initial = source.delivery(&[3], None).unwrap();
        // El sobre declara otra versión que la entrega firmada.
        let mut envelope: Value = serde_json::from_slice(&initial).unwrap();
        envelope["v"] = other.into();
        assert!(matches!(
            verify_initial(&serde_json::to_vec(&envelope).unwrap()),
            Err(Error::Version)
        ));
        // La entrega firmada declara otra versión que su recibo.
        let (mut delivery, _) = signed(&initial);
        delivery["v"] = other.into();
        let outer = resign(source, "sealedlines-delivery+jwt", &delivery);
        let bytes = serde_json::to_vec(
            &json!({"v":other,"kind":"initial","key":source.key,"delivery":outer}),
        )
        .unwrap();
        assert!(matches!(verify_initial(&bytes), Err(Error::Version)));
    }
    // Un recibo v2 cuyo tamaño no es un cubo no cumple el perfil, aunque
    // todas las firmas sean válidas.
    let initial = v1.delivery(&[3], None).unwrap();
    let (mut delivery, mut receipt) = signed(&initial);
    receipt["v"] = 2.into();
    let presentation = delivery["presentation"].as_str().unwrap().to_owned();
    let (_, disclosures) = presentation.split_once('~').unwrap();
    let receipt = resign(&v1, "sealedlines+sd-jwt", &receipt);
    delivery["v"] = 2.into();
    delivery["receiptId"] = Sha256Hasher.hash_b64(receipt.as_bytes()).into();
    delivery["presentation"] = format!("{receipt}~{disclosures}").into();
    let outer = resign(&v1, "sealedlines-delivery+jwt", &delivery);
    let bytes =
        serde_json::to_vec(&json!({"v":2,"kind":"initial","key":v1.key,"delivery":outer})).unwrap();
    assert!(matches!(verify_initial(&bytes), Err(Error::Format)));
    // La petición no tiene versión 2 y las versiones futuras siguen fuera.
    for (kind, version) in [("request", 2), ("initial", 3), ("grant", 3)] {
        let mut envelope: Value = serde_json::from_slice(&initial).unwrap();
        envelope["v"] = version.into();
        envelope["kind"] = kind.into();
        assert_eq!(
            read_document(Document::Envelope, &serde_json::to_vec(&envelope).unwrap()),
            Err(Error::Version)
        );
    }
    // Una ampliación v2 no se incorpora a un expediente v1 ni al revés.
    let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap()).unwrap();
    let other = v2.delivery(&[3], None).unwrap();
    assert_eq!(viewer.incorporate(&other), Err(Error::ReceiptConflict));
}
#[test]
fn log_filler_request_names_the_reason_and_no_position() {
    let mut source = source_v2(3, Some(5));
    let initial = source
        .decide_now(source.preview_initial_now(&[8]).unwrap(), APPROVE)
        .unwrap()
        .unwrap();
    let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap()).unwrap();
    let request = viewer.make_request(13).unwrap();
    let (result, events) = capture(|| source.preview_request_now(&request).map(|_| ()));
    assert_eq!(result, Err(Error::Filler));
    let rejected = named(&events, "request.rejected");
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0]["level"], "WARN");
    assert_eq!(rejected[0]["error_code"], "PROTO_FILLER");
    assert_eq!(rejected[0]["reason"], "filler");
    assert!(rejected[0].get("positions").is_none());
    assert!(events.iter().all(|e| e["level"] != "ERROR"));
}

#[test]
fn log_issuance_and_signing_events() {
    let ((), events) = capture(|| {
        let mut source = source(3);
        let preview = source.preview_initial_now(&[1, 3]).unwrap();
        source.decide_now(preview, APPROVE).unwrap().unwrap();
    });
    let created = named(&events, "issuance.created");
    assert_eq!(created.len(), 1);
    assert_eq!(created[0]["level"], "INFO");
    assert_eq!(created[0]["component"], "source");
    assert_eq!(created[0]["entries"], 3);
    assert!(created[0]["duration_ms"].is_u64());
    let signed = named(&events, "delivery.signed");
    assert_eq!(signed.len(), 2);
    assert_eq!(signed[0]["level"], "DEBUG");
    assert_eq!(signed[0]["purpose"], "self_check");
    assert_eq!(signed[0]["positions"], 3);
    assert_eq!(signed[1]["purpose"], "export");
    assert_eq!(signed[1]["kind"], "initial");
    assert_eq!(signed[1]["positions"], 2, "recuento, no posiciones");
    assert!(signed[1]["bytes"].as_u64().unwrap() > 0 && signed[1]["duration_ms"].is_u64());
    assert!(
        events
            .iter()
            .all(|e| e["level"] != "WARN" && e["level"] != "ERROR")
    );
}
#[test]
fn log_issuance_consent_and_request_rejections() {
    let ((), events) = capture(|| {
        assert!(issue_v1(Vec::new(), "Destino de prueba".into()).is_err());
        let mut source = source(2);
        let stale = source.preview_initial_now(&[1]).unwrap();
        assert!(source.preview_initial_now(&[2, 1]).is_err());
        let initial = source
            .decide_now(source.preview_initial_now(&[2]).unwrap(), APPROVE)
            .unwrap()
            .unwrap();
        assert!(source.decide_now(stale, APPROVE).is_err());
        assert!(source.preview_request_now(&initial).is_err());
        let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap()).unwrap();
        let request = viewer.make_request(1).unwrap();
        let preview = source.preview_request_now(&request).unwrap();
        assert!(source.decide_now(preview, APPROVE).is_err());
        let mut expired = source.preview_request_now(&request).unwrap();
        expired.expires = Instant::now();
        assert!(source.decide_now(expired, APPROVE_ALL).is_err());
        let other = super::tests::source(2);
        assert!(other.preview_request_now(&request).is_err());
    });
    let one = |name: &str| {
        let found = named(&events, name);
        assert_eq!(found.len(), 1, "{name}");
        assert_eq!(found[0]["level"], "WARN", "{name}");
        found[0].clone()
    };
    let event = one("issuance.rejected");
    assert_eq!(event["error_code"], "PROTO_DRAFT");
    assert_eq!(event["reason"], "line_count");
    let event = one("selection.rejected");
    assert_eq!(event["error_code"], "PROTO_DRAFT");
    assert_eq!(event["reason"], "slots");
    let event = one("consent.required");
    assert_eq!(event["error_code"], "PROTO_CONSENT_REQUIRED");
    let stale = named(&events, "consent.stale_preview");
    assert_eq!(stale.len(), 2);
    assert_eq!(stale[0]["error_code"], "PROTO_STALE_PREVIEW");
    assert_eq!(stale[0]["reason"], "revision");
    assert_eq!(stale[1]["reason"], "expired");
    let rejected = named(&events, "request.rejected");
    assert_eq!(rejected.len(), 2);
    assert_eq!(rejected[0]["level"], "WARN");
    assert_eq!(rejected[0]["error_code"], "PROTO_FORMAT");
    assert_eq!(rejected[0]["reason"], "kind");
    assert_eq!(rejected[1]["error_code"], "PROTO_UNKNOWN_RECEIPT");
    assert_eq!(rejected[1]["reason"], "no_initial");
    assert!(events.iter().all(|e| e["level"] != "ERROR"));
}
#[test]
fn log_restore_ok_and_integrity_failures() {
    let mut source = source(3);
    let initial = source
        .decide_now(source.preview_initial_now(&[3]).unwrap(), APPROVE)
        .unwrap()
        .unwrap();
    let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap()).unwrap();
    let request = viewer.make_request(2).unwrap();
    source
        .decide_now(source.preview_request_now(&request).unwrap(), APPROVE)
        .unwrap();
    let stored = source.snapshot().unwrap();
    let (restored, events) = capture(|| SourceCase::restore(&stored));
    assert!(restored.is_ok());
    let event = named(&events, "case.restored")[0];
    assert_eq!(event["level"], "DEBUG");
    assert_eq!(event["revision"], 2);
    assert_eq!(event["entries"], 3);
    assert_eq!(event["positions"], 2);
    assert_eq!(event["count"], 1);
    assert_eq!(event["bytes"], stored.len());
    assert!(
        events
            .iter()
            .all(|e| e["level"] != "WARN" && e["level"] != "ERROR")
    );
    restore_reports_each_integrity_failure(&stored);
}
/// Cada alteración de la instantánea se registra una vez con su paso.
fn restore_reports_each_integrity_failure(stored: &[u8]) {
    let other = super::tests::source(3);
    let foreign = other.delivery(&[3], None).unwrap();
    let snapshot: Value = serde_json::from_slice(stored).unwrap();
    let change = |edit: &dyn Fn(&mut Value)| {
        let mut snapshot = snapshot.clone();
        edit(&mut snapshot);
        serde_json::to_vec(&snapshot).unwrap()
    };
    for (bytes, step, code) in [
        (b"{".to_vec(), "snapshot_json", "PROTO_FORMAT"),
        (
            change(&|s| s["label"] = " ".into()),
            "label",
            "PROTO_PROFILE",
        ),
        (
            change(&|s| s["initial"] = String::from_utf8(foreign.clone()).unwrap().into()),
            "initial_receipt",
            "PROTO_RECEIPT_CONFLICT",
        ),
        (
            change(&|s| s["denied"] = json!([9])),
            "denied",
            "PROTO_PROFILE",
        ),
        (
            change(&|s| s["request_history"] = json!({})),
            "grant_history",
            "PROTO_REQUEST_MISMATCH",
        ),
    ] {
        let (result, events) = capture(|| SourceCase::restore(&bytes).map(|_| ()));
        let failed = named(&events, "case.restore_failed");
        assert_eq!(failed.len(), 1, "{step}");
        assert_eq!(failed[0]["level"], "ERROR");
        assert_eq!(failed[0]["step"], step);
        assert_eq!(failed[0]["error_code"], code);
        assert_eq!(result.unwrap_err().code(), code);
    }
}
#[test]
fn log_256_positions_stay_quiet_at_info() {
    let config = Config {
        level: tracing::level_filters::LevelFilter::INFO,
        format: Format::Json,
        burst: u32::MAX,
        ..Config::default()
    };
    let (positions, lines) = capture_lines(&config, || {
        let source = source(256);
        let bytes = source
            .delivery(&(1..=256).collect::<Vec<_>>(), None)
            .unwrap();
        let mut viewer = ViewerCase::open(verify_initial(&bytes).unwrap()).unwrap();
        assert_eq!(viewer.incorporate(&bytes), Ok(ImportResult::AlreadyApplied));
        verify_initial(&bytes).unwrap().positions().len()
    });
    assert_eq!(positions, 256);
    let lines: Vec<_> = lines.lines().collect();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("issuance.created"));
    // En DEBUG el coste tampoco crece con las posiciones: nada por línea.
    let (_, events) = capture(|| {
        let source = source(256);
        source
            .delivery(&(1..=256).collect::<Vec<_>>(), None)
            .unwrap()
    });
    let detailed = events.iter().filter(|e| e["level"] != "TRACE").count();
    assert!(detailed <= 8, "{detailed}");
    assert!(events.len() <= 40, "{}", events.len());
}

/// Lo que dice cada comprobación coincide con lo que hace su acción, en
/// todas las posiciones, dentro y fuera del tramo. Devuelve cuántas acciones
/// de cada clase se aceptarían.
fn checks_agree_with_actions(viewer: &ViewerCase) -> [usize; 3] {
    let mut accepted = [0; 3];
    let last = u16::try_from(viewer.visible_lines().len()).unwrap();
    for position in 0..=last + 1 {
        let outcomes = [
            (
                viewer.check_request(position),
                viewer.clone().make_request(position).map(|_| ()),
            ),
            (
                viewer.check_cancel(position),
                viewer.clone().cancel_request(position),
            ),
            (
                viewer.check_reactivate(position),
                viewer.clone().reactivate_request(position),
            ),
        ];
        for (index, (check, action)) in outcomes.into_iter().enumerate() {
            assert_eq!(check, action, "posición {position}, acción {index}");
            accepted[index] += usize::from(check.is_ok());
        }
    }
    accepted
}

#[test]
fn projection_request_checks_are_the_decision_in_every_state() {
    use crate::RequestState::{Cancelled, Pending, Satisfied};
    let mut source = source(4);
    let preview = source.preview_initial_now(&[3]).unwrap();
    let initial = source.decide_now(preview, APPROVE).unwrap().unwrap();
    let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap()).unwrap();
    // Sin peticiones: se pueden pedir las tres privadas y nada más.
    assert!(viewer.can_exchange());
    assert_eq!(checks_agree_with_actions(&viewer), [3, 0, 0]);
    assert_eq!(viewer.check_position(0), Err(Error::Profile));
    assert_eq!(viewer.check_position(5), Err(Error::Profile));
    assert_eq!(viewer.check_position(3), Err(Error::AlreadyExposed));
    assert_eq!(viewer.check_position(2), Ok(()));
    // Una pendiente, una cancelada y una satisfecha.
    let request = viewer.make_request(2).unwrap();
    viewer.make_request(1).unwrap();
    viewer.cancel_request(1).unwrap();
    viewer.make_request(4).unwrap();
    assert_eq!(
        viewer.request_states(),
        [(1, Cancelled), (2, Pending), (4, Pending)]
    );
    assert_eq!(checks_agree_with_actions(&viewer), [2, 2, 1]);
    let preview = source.preview_request_now(&request).unwrap();
    let grant = source.decide_now(preview, APPROVE).unwrap().unwrap();
    assert_eq!(viewer.incorporate(&grant), Ok(ImportResult::Applied));
    assert_eq!(
        viewer.request_states(),
        [(1, Cancelled), (2, Satisfied), (4, Pending)]
    );
    // Una satisfecha ni se cancela ni se reactiva; una pendiente no se reactiva.
    assert_eq!(viewer.check_cancel(2), Err(Error::RequestMismatch));
    assert_eq!(viewer.check_reactivate(2), Err(Error::AlreadyExposed));
    assert_eq!(viewer.check_reactivate(4), Err(Error::RequestMismatch));
    assert_eq!(viewer.check_cancel(1), Err(Error::RequestMismatch));
    assert_eq!(checks_agree_with_actions(&viewer), [1, 1, 1]);
    // Con discrepancia en el cotejo solo queda cancelar.
    assert_eq!(viewer.compare_receipt("otro"), Err(Error::CompareMismatch));
    assert!(!viewer.can_exchange());
    assert_eq!(viewer.check_request(4), Err(Error::CompareMismatch));
    assert_eq!(viewer.check_reactivate(1), Err(Error::CompareMismatch));
    assert_eq!(checks_agree_with_actions(&viewer), [0, 1, 0]);
    let id = viewer.receipt_id().to_owned();
    viewer.compare_receipt(&id).unwrap();
    assert!(viewer.can_exchange());
    assert_eq!(checks_agree_with_actions(&viewer), [1, 1, 1]);
}

/// La comprobación propia de una emisión recién firmada solo puede fallar por
/// un defecto del programa: nunca se presenta como un rechazo de lo escrito.
#[test]
fn issuance_self_check_failure_is_an_internal_defect() {
    for cause in [Error::Profile, Error::Signature, Error::Format] {
        let (error, events) = capture(|| super::issue::self_check_failed("compare", cause));
        assert_eq!(error, Error::Internal);
        let failed = named(&events, "issuance.self_check_failed");
        assert_eq!(failed.len(), 1);
        assert_eq!(failed[0]["level"], "ERROR");
        assert_eq!(failed[0]["error_code"], "PROTO_INTERNAL");
        assert_eq!(failed[0]["error_type"], cause.code());
        assert_eq!(failed[0]["step"], "compare");
    }
}

/// Un tramo, un rótulo o una selección que no sirven para emitir tienen su
/// propio rechazo, distinto del de un documento que incumple el perfil.
#[test]
fn issuance_unusable_draft_has_its_own_rejection() {
    let line = |text: &str| FrozenLine {
        alias: "A".into(),
        text: text.into(),
    };
    let label = || String::from("Destino de prueba");
    let refused = |lines: Vec<FrozenLine>, label: String| SourceCase::new_v2(lines, label).err();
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
    let source = source(3);
    for slots in [&[][..], &[0], &[4], &[2, 1], &[1, 1]] {
        assert_eq!(
            source.preview_initial_now(slots).err(),
            Some(Error::Draft),
            "{slots:?}"
        );
    }
}

/// Lector con un recibo de cuatro posiciones y las de `revealed` a la vista.
fn viewer_with(revealed: &[u16]) -> ViewerCase {
    let mut source = source(4);
    let preview = source.preview_initial_now(revealed).unwrap();
    let initial = source.decide_now(preview, APPROVE).unwrap().unwrap();
    ViewerCase::open(verify_initial(&initial).unwrap()).unwrap()
}

/// La primera línea del recibo no tiene anterior; las demás la tienen, y se
/// puede pedir mientras siga privada.
#[test]
fn permissions_previous_is_the_position_just_before_in_the_receipt() {
    use crate::{Previous, PreviousStatus};
    let permissions = viewer_with(&[1, 3]).permissions();
    assert_eq!(permissions.requestable, [2, 4]);
    assert_eq!(
        permissions.previous,
        [
            Previous {
                position: 1,
                status: PreviousStatus::Start,
                request: None,
            },
            Previous {
                position: 3,
                status: PreviousStatus::Eligible,
                request: Some(2),
            },
        ]
    );
    // Con la anterior ya a la vista no hay nada que pedir.
    let previous = viewer_with(&[2, 3]).permissions().previous;
    assert_eq!(previous[1].status, PreviousStatus::Visible);
    assert_eq!(previous[1].request, None);
}

/// Con el cotejo en discrepancia la anterior sigue existiendo, pero nada se
/// puede pedir: lo dice la misma comprobación que usa la petición.
#[test]
fn permissions_follow_the_checks_of_each_action() {
    use crate::PreviousStatus;
    let mut viewer = viewer_with(&[3]);
    viewer.make_request(2).unwrap();
    viewer.make_request(1).unwrap();
    viewer.cancel_request(1).unwrap();
    let permissions = viewer.permissions();
    assert_eq!(permissions.requestable, [2, 4]);
    assert_eq!(permissions.cancellable, [2]);
    assert_eq!(permissions.reactivable, [1]);
    for position in 0..=5 {
        let listed = |positions: &[u16]| positions.contains(&position);
        assert_eq!(
            listed(&permissions.requestable),
            viewer.check_request(position).is_ok() && position != 3
        );
        assert_eq!(
            listed(&permissions.cancellable),
            viewer.check_cancel(position).is_ok()
        );
        assert_eq!(
            listed(&permissions.reactivable),
            viewer.check_reactivate(position).is_ok()
        );
    }
    viewer.compare_receipt("otra referencia").unwrap_err();
    let blocked = viewer.permissions();
    assert!(blocked.requestable.is_empty() && blocked.reactivable.is_empty());
    assert_eq!(blocked.cancellable, [2]);
    assert_eq!(blocked.previous[0].status, PreviousStatus::Eligible);
    assert_eq!(blocked.previous[0].request, None);
}
