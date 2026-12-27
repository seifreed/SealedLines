//! Formato v2: lo que viaja no delata el tamaño real, y el tramo cabe en su cubo.
use super::*;

/// Los dos primeros cubos con todos los tamaños reales que caben en cada uno.
fn buckets() -> [(u16, std::ops::RangeInclusive<u16>); 2] {
    [(16u16, 1..=16u16), (32, 17..=32)]
}

/// Emite un tramo de `size` mensajes pegado al final de su cubo y entrega
/// la última posición: mismo mensaje revelado en la misma posición para
/// todos los tamaños del cubo.
fn last_position_delivered(bucket: u16, size: u16) -> Vec<u8> {
    let mut source = source_v2(size, bucket - size);
    source
        .decide_now(
            source.preview_initial_now(&[bucket]).unwrap(),
            Decision::Approve {
                confirm_all: size == 1,
            },
        )
        .unwrap()
        .unwrap()
}

#[test]
fn v2_every_size_of_a_bucket_issues_a_receipt_of_the_bucket() {
    for (bucket, sizes) in buckets() {
        for size in sizes {
            let source = source_v2(size, bucket - size);
            assert_eq!(source.receipt_positions(), bucket);
        }
    }
}

// Mismo mensaje revelado en la misma posición para todos los tamaños
// de cada cubo: lo que viaja no puede depender del tamaño real.

#[test]
fn v2_deliveries_of_every_size_in_a_bucket_have_the_same_length() {
    for (bucket, sizes) in buckets() {
        let mut lengths = BTreeSet::new();
        for size in sizes {
            let initial = last_position_delivered(bucket, size);
            lengths.insert(initial.len());
        }
        assert_eq!(lengths.len(), 1, "cubo {bucket}: {lengths:?}");
    }
}

#[test]
fn v2_delivery_carries_only_the_chosen_disclosure() {
    for (bucket, sizes) in buckets() {
        for size in sizes {
            let (delivery, _) = signed(&last_position_delivered(bucket, size));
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
        }
    }
}

/// Comprueba que cada posición, real o de relleno, es un único resumen
/// distinto de 32 octetos, y deja el recibo sin sus valores aleatorios.
fn strip_random_values(receipt: &mut Value, bucket: u16) {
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
    receipt["iss"] = "EMISOR".into();
}

/// Cada posición, real o de relleno, es un único resumen distinto de 32
/// octetos: nada las distingue por su forma. Sin los valores aleatorios, el
/// recibo es el mismo documento.
#[test]
fn v2_receipts_of_every_size_in_a_bucket_differ_only_in_random_values() {
    for (bucket, sizes) in buckets() {
        let mut shapes = BTreeSet::new();
        for size in sizes {
            let (_, mut receipt) = signed(&last_position_delivered(bucket, size));
            strip_random_values(&mut receipt, bucket);
            shapes.insert(serde_json::to_string(&receipt).unwrap());
        }
        assert_eq!(shapes.len(), 1, "cubo {bucket}");
    }
}

#[test]
fn v1_receipt_gives_away_the_exact_size() {
    // Contraste: en la v1 el mismo caso delata el tamaño exacto.
    let v1: BTreeSet<_> = [1u16, 2, 16]
        .into_iter()
        .map(|size| {
            let (_, receipt) = signed(&issue_initial(&mut source(size), &[size]));
            receipt["n"].as_u64().unwrap()
        })
        .collect();
    assert_eq!(v1.len(), 3);
}

/// Tamaños reales en los bordes de cada cubo, con el cubo que les toca.
const SIZES_AND_BUCKETS: [(u16, u16); 7] = [
    (1u16, 16u16),
    (16, 16),
    (17, 32),
    (33, 64),
    (65, 128),
    (129, 256),
    (256, 256),
];

#[test]
fn v2_span_gets_the_smallest_bucket_and_stays_inside_it() {
    // En los dos extremos de lo que el sorteo puede dar: pegado al
    // principio del cubo y pegado al final.
    for (size, bucket) in SIZES_AND_BUCKETS {
        for offset in [0, bucket - size] {
            let source = source_v2(size, offset);
            assert_eq!(source.receipt_positions(), bucket, "{size}");
            assert_eq!(source.first_position(), offset + 1, "{size}");
            assert!(source.first_position() + size - 1 <= bucket, "{size}");
        }
    }
}

#[test]
fn v2_restored_source_keeps_the_bucket_and_only_the_real_lines() {
    for (size, bucket) in SIZES_AND_BUCKETS {
        let source = source_v2(size, bucket - size);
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
}

#[test]
fn uniform_sampling_covers_its_whole_range_without_gross_bias() {
    // El muestreo cubre todo su rango sin salir de él y sin sesgo grosero.
    // Depende del azar del sistema: con 400 sorteos esperados por valor, que
    // uno baje de 200 o pase de 600 queda a diez desviaciones típicas.
    for max in [0u16, 1, 13, 15, 127, 255] {
        let mut counts = vec![0u32; usize::from(max) + 1];
        let draws = 400 * (u32::from(max) + 1);
        for _ in 0..draws {
            counts[usize::from(uniform(&mut TestEntropy, max).unwrap())] += 1;
        }
        assert!(
            counts.iter().all(|c| (200..=600).contains(c)),
            "{max}: {counts:?}"
        );
    }
}

#[test]
fn v2_offset_changes_between_issuances_and_stays_in_range() {
    // Emisiones reales, por la vía pública, que es la que sortea: el
    // desplazamiento cambia de una a otra. Depende del azar del sistema,
    // como el muestreo de la prueba anterior: que las veinticuatro
    // emisiones caigan en el mismo de los catorce desplazamientos, y la
    // prueba falle sin defecto, ocurre una vez de cada 14^23.
    let issue = || {
        let lines = (1..=3).map(|_| FrozenLine {
            alias: "A".into(),
            text: "Texto sintético".into(),
        });
        SourceCase::new_v2(
            lines.collect(),
            "Destino de prueba".into(),
            &mut TestEntropy,
        )
        .unwrap()
    };
    let firsts: BTreeSet<_> = (0..24).map(|_| issue().first_position()).collect();
    assert!(firsts.len() > 1);
    // Tres mensajes en un cubo de dieciséis: del primero al decimocuarto.
    assert!(firsts.iter().all(|first| (1..=14).contains(first)));
}
