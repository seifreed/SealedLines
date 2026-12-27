//! Tramas: partir, reunir, límites, envíos ajenos, versiones y corrupción.
use super::*;

#[test]
fn qr01_round_trip_keeps_exact_bytes_at_every_boundary() {
    for length in [
        1,
        CHUNK - 1,
        CHUNK,
        CHUNK + 1,
        5 * CHUNK,
        1363,
        MAX_TRANSFER,
    ] {
        let bytes = sample(length);
        let frames = split(&bytes).unwrap();
        assert_eq!(frames.len(), length.div_ceil(CHUNK));
        assert!(frames.iter().all(|f| f.len() <= HEADER + CHUNK));
        let mut assembler = Assembler::new();
        assert_eq!(complete(&mut assembler, &frames), Some(bytes), "{length}");
        // Tras completar, el lector queda limpio para otro envío.
        assert_eq!(assembler.progress(), (0, 0));
    }
}

/// La trama es un formato: marca, versión, total, índice y longitud en ese
/// orden y con el byte más significativo primero, la huella SHA-256 del
/// archivo entero y el trozo.
#[test]
fn qr01_frame_of_a_known_file_has_the_published_layout() {
    const DIGEST_OF_ABC: [u8; 32] = [
        0xba, 0x78, 0x16, 0xbf, 0x8f, 0x01, 0xcf, 0xea, 0x41, 0x41, 0x40, 0xde, 0x5d, 0xae, 0x22,
        0x23, 0xb0, 0x03, 0x61, 0xa3, 0x96, 0x17, 0x7a, 0x9c, 0xb4, 0x10, 0xff, 0x61, 0xf2, 0x00,
        0x15, 0xad,
    ];
    let frames = split(b"abc").unwrap();
    let mut expected = b"SL\x01\x00\x01\x00\x00\x00\x00\x00\x03".to_vec();
    expected.extend_from_slice(&DIGEST_OF_ABC);
    expected.extend_from_slice(b"abc");
    assert_eq!(frames, [expected]);
    assert_eq!(
        (FRAME_VERSION, HEADER, CHUNK, MAX_FRAMES),
        (1, 43, 192, 256)
    );
    // La segunda trama de un archivo de dos lleva su índice y el mismo total.
    let two = split(&sample(CHUNK + 1)).unwrap();
    assert_eq!(two[1][3..11], [0, 2, 0, 1, 0, 0, 0, 193]);
}

#[test]
fn qr02_real_exchange_files_survive_split_and_join() {
    for bytes in [
        &include_bytes!("../../../../../examples/interop/01-inicial.slines")[..],
        &include_bytes!("../../../../../examples/interop/02-pedir-contexto.slines")[..],
        &include_bytes!("../../../../../examples/interop/03-ampliacion.slines")[..],
    ] {
        let frames = split(bytes).unwrap();
        let mut assembler = Assembler::new();
        assert_eq!(complete(&mut assembler, &frames).as_deref(), Some(bytes));
    }
}

#[test]
fn qr03_empty_transfer_is_rejected() {
    assert_eq!(split(&[]), Err(CodeError::Empty));
}

#[test]
fn qr03_transfer_above_the_maximum_is_rejected() {
    assert_eq!(split(&sample(MAX_TRANSFER + 1)), Err(CodeError::TooLarge));
}

#[test]
fn qr03_transfer_of_the_maximum_size_fits_in_the_maximum_of_frames() {
    assert_eq!(check_size(MAX_TRANSFER), Ok(()));
    assert_eq!(MAX_TRANSFER, 49_152);
    assert_eq!(split(&sample(MAX_TRANSFER)).unwrap().len(), MAX_FRAMES);
}

#[test]
fn qr04_duplicates_disorder_and_losses_are_tolerated() {
    let bytes = sample(7 * CHUNK + 40);
    let frames = split(&bytes).unwrap();
    let mut assembler = Assembler::new();
    // Primera vuelta del ciclo: desordenada, con repeticiones y dos pérdidas.
    for index in [5, 5, 2, 7, 0, 2, 2, 6, 5] {
        let progress = assembler.push(&frames[index]).unwrap();
        assert!(matches!(progress, Progress::Partial { total: 8, .. }));
    }
    assert_eq!(assembler.progress(), (5, 8));
    // Segunda vuelta: el emisor sigue en bucle y aparecen las que faltaban.
    assert_eq!(
        assembler.push(&frames[1]).unwrap(),
        Progress::Partial {
            received: 6,
            total: 8
        }
    );
    assert_eq!(
        assembler.push(&frames[4]).unwrap(),
        Progress::Partial {
            received: 7,
            total: 8
        }
    );
    assert_eq!(
        assembler.push(&frames[3]).unwrap(),
        Progress::Complete(bytes)
    );
}

/// La imagen que trae la última trama completa el envío y ahí acaba su
/// lectura: un código que venga detrás, como una trama repetida del mismo
/// envío, no empieza otro.
#[test]
fn qr04_image_with_the_last_frame_completes_the_transfer_whatever_follows() {
    let bytes = sample(2 * CHUNK + 40);
    let frames = split(&bytes).unwrap();
    let mut assembler = Assembler::new();
    assert_eq!(
        assembler.read(&frames[..2]),
        Reading::Partial {
            received: 2,
            total: 3,
        }
    );
    let image = [frames[2].clone(), frames[0].clone()];
    assert_eq!(assembler.read(&image), Reading::Complete(bytes));
    assert_eq!(assembler.progress(), (0, 0));
}

/// Dos envíos del mismo tamaño que solo difieren en un byte, y un lector
/// que ya leyó la primera trama del primero.
struct TwoTransfers {
    reader: Assembler,
    first: Vec<u8>,
    second: Vec<u8>,
    first_frames: Vec<Vec<u8>>,
    second_frames: Vec<Vec<u8>>,
}
fn two_transfers() -> TwoTransfers {
    let first = sample(3 * CHUNK);
    let mut second = first.clone();
    second[100] ^= 1;
    let (a, b) = (split(&first).unwrap(), split(&second).unwrap());
    let mut assembler = Assembler::new();
    assembler.push(&a[0]).unwrap();
    TwoTransfers {
        reader: assembler,
        first,
        second,
        first_frames: a,
        second_frames: b,
    }
}

#[test]
fn qr05_frames_of_another_transfer_are_rejected_without_losing_progress() {
    let TwoTransfers {
        reader: mut assembler,
        second_frames: b,
        ..
    } = two_transfers();
    // Mismo tamaño y mismo número de tramas: solo cambia la huella.
    for foreign in &b {
        assert_eq!(assembler.push(foreign), Err(CodeError::Foreign));
    }
    // Otro tamaño.
    assert_eq!(
        assembler.push(&split(&sample(10)).unwrap()[0]),
        Err(CodeError::Foreign)
    );
    assert_eq!(assembler.progress(), (1, 3));
}

#[test]
fn qr05_transfer_completes_after_rejecting_foreign_frames() {
    let TwoTransfers {
        reader: mut assembler,
        first,
        first_frames: a,
        second_frames: b,
        ..
    } = two_transfers();
    assert_eq!(assembler.push(&b[1]), Err(CodeError::Foreign));
    assembler.push(&a[2]).unwrap();
    assert_eq!(
        assembler.push(&a[1]).unwrap(),
        Progress::Complete(first.clone())
    );
}

#[test]
fn qr05_new_reader_accepts_the_other_transfer_whole() {
    let TwoTransfers {
        second,
        second_frames: b,
        ..
    } = two_transfers();
    // Un lector nuevo acepta el segundo envío completo.
    assert_eq!(complete(&mut Assembler::new(), &b), Some(second));
}

#[test]
fn qr06_frame_of_an_unknown_version_has_its_stable_code() {
    let frames = split(&sample(2 * CHUNK + 5)).unwrap();
    let mut assembler = Assembler::new();
    let mut future = frames[0].clone();
    future[2] = FRAME_VERSION + 1;
    assert_eq!(assembler.push(&future), Err(CodeError::Version));
    assert_eq!(CodeError::Version.code(), "QR_VERSION");
}

/// De una imagen con varios códigos rechazados consta el primero, no el
/// último que se leyó.
/// La versión se mira antes que el resto de la cabecera: una trama de otra
/// versión no tiene por qué traer los campos de esta, y se dice que es de
/// otra versión aunque no llegue ni a tenerlos.
#[test]
fn qr06_frame_of_an_unknown_version_is_named_before_reading_its_fields() {
    let future = FRAME_VERSION + 1;
    for cut_short in [vec![b'S', b'L', future], vec![b'S', b'L', future, 0, 1, 0]] {
        assert!(cut_short.len() < HEADER);
        let mut assembler = Assembler::new();
        assert_eq!(assembler.push(&cut_short), Err(CodeError::Version));
    }
    // De esta versión y cortada igual, es una trama que no lo es.
    let mut assembler = Assembler::new();
    assert_eq!(
        assembler.push(&[b'S', b'L', FRAME_VERSION]),
        Err(CodeError::Frame)
    );
}

#[test]
fn qr06_image_with_several_rejected_codes_reports_the_first() {
    let mut future = split(&sample(CHUNK)).unwrap().remove(0);
    future[2] = FRAME_VERSION + 1;
    let malformed = b"SL".to_vec();
    for (contents, first) in [
        ([future.clone(), malformed.clone()], CodeError::Version),
        ([malformed, future], CodeError::Frame),
    ] {
        assert_eq!(
            Assembler::new().read(&contents),
            Reading::Rejected {
                error: first,
                received: 0,
                total: 0,
            }
        );
    }
}

/// Una imagen sin códigos no dice nada, ni siquiera el avance: no es lo
/// mismo que una imagen con códigos ya leídos.
#[test]
fn qr04_image_without_codes_reads_nothing_even_in_the_middle_of_a_transfer() {
    let frames = split(&sample(3 * CHUNK)).unwrap();
    let mut assembler = Assembler::new();
    assert_eq!(assembler.read(&[]), Reading::Nothing);
    assert_eq!(
        assembler.read(&frames[..1]),
        Reading::Partial {
            received: 1,
            total: 3,
        }
    );
    assert_eq!(assembler.read(&[]), Reading::Nothing);
    assert_eq!(
        assembler.read(&frames[..1]),
        Reading::Partial {
            received: 1,
            total: 3,
        }
    );
}

/// Tramas mal formadas de todas las maneras que el lector distingue.
fn malformed_frames(frames: &[Vec<u8>]) -> Vec<Vec<u8>> {
    let edit = |index: usize, change: &dyn Fn(&mut Vec<u8>)| {
        let mut frame = frames[index].clone();
        change(&mut frame);
        frame
    };
    vec![
        Vec::new(),
        b"SL".to_vec(),
        b"https://example.invalid/".to_vec(),
        // Otra marca.
        edit(0, &|f| f[0] = b'X'),
        // Solo cabecera, sin trozo.
        edit(0, &|f| f.truncate(HEADER)),
        // Trozo intermedio más corto o más largo de lo debido.
        edit(0, &|f| f.truncate(HEADER + CHUNK - 1)),
        edit(0, &|f| f.push(0)),
        // Último trozo con un byte de más.
        edit(2, &|f| f.push(0)),
        // Índice fuera del total.
        edit(0, &|f| f[6] = 3),
        // Total que no corresponde a la longitud.
        edit(0, &|f| f[4] = 4),
        // Total cero y longitud cero.
        edit(0, &|f| f[4] = 0),
        edit(0, &|f| f[7..11].copy_from_slice(&[0; 4])),
        // Longitud por encima del máximo.
        edit(0, &|f| f[7..11].copy_from_slice(&u32::MAX.to_be_bytes())),
        edit(0, &|f| {
            f[3..5].copy_from_slice(&257u16.to_be_bytes());
            f[7..11].copy_from_slice(&u32::try_from(MAX_TRANSFER + 1).unwrap().to_be_bytes());
        }),
    ]
}

#[test]
fn qr06_malformed_frames_are_frame_errors() {
    let frames = split(&sample(2 * CHUNK + 5)).unwrap();
    let mut assembler = Assembler::new();
    let malformed = malformed_frames(&frames);
    for frame in &malformed {
        assert_eq!(assembler.push(frame), Err(CodeError::Frame), "{frame:?}");
    }
}

#[test]
fn qr06_reader_stays_clean_and_usable_after_malformed_frames() {
    let frames = split(&sample(2 * CHUNK + 5)).unwrap();
    let mut assembler = Assembler::new();
    for frame in &malformed_frames(&frames) {
        assert_eq!(assembler.push(frame), Err(CodeError::Frame), "{frame:?}");
    }
    assert_eq!(assembler.progress(), (0, 0));
    assert_eq!(
        complete(&mut assembler, &frames),
        Some(sample(2 * CHUNK + 5))
    );
}

#[test]
fn qr07_corrupt_chunk_is_caught_by_the_digest_and_restarts_the_reading() {
    let bytes = sample(3 * CHUNK);
    let frames = split(&bytes).unwrap();
    // Un trozo alterado conservando la cabecera y la huella anunciada.
    let mut corrupt = frames[1].clone();
    corrupt[HEADER + 10] ^= 0x40;
    let mut assembler = Assembler::new();
    assembler.push(&frames[0]).unwrap();
    assembler.push(&corrupt).unwrap();
    // La trama correcta repetida no sustituye a la ya guardada.
    assembler.push(&frames[1]).unwrap();
    assert_eq!(assembler.push(&frames[2]), Err(CodeError::Digest));
    assert_eq!(assembler.progress(), (0, 0));
}

#[test]
fn qr07_frame_with_an_altered_digest_is_another_transfer_and_the_next_cycle_completes() {
    let bytes = sample(3 * CHUNK);
    let frames = split(&bytes).unwrap();
    let mut assembler = Assembler::new();
    // La huella alterada identifica otro envío.
    let mut forged = frames[1].clone();
    forged[HEADER - 1] ^= 1;
    assembler.push(&frames[0]).unwrap();
    assert_eq!(assembler.push(&forged), Err(CodeError::Foreign));
    // Con el ciclo siguiente la lectura se completa.
    assert_eq!(complete(&mut assembler, &frames[1..]), Some(bytes));
}

/// Un error de códigos se escribe como su código estable, sin más texto.
#[test]
fn code_error_is_written_as_its_stable_code() {
    let all = [
        (CodeError::Empty, "QR_EMPTY"),
        (CodeError::TooLarge, "QR_TOO_LARGE"),
        (CodeError::Frame, "QR_FRAME"),
        (CodeError::Version, "QR_VERSION"),
        (CodeError::Foreign, "QR_FOREIGN"),
        (CodeError::Digest, "QR_DIGEST"),
        (CodeError::Image, "QR_IMAGE"),
    ];
    for (error, code) in all {
        assert_eq!(error.code(), code);
        assert_eq!(error.to_string(), code);
    }
}
