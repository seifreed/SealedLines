//! Formato v2: relleno hasta un cubo fijo y tramo en un desplazamiento.
use super::*;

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
