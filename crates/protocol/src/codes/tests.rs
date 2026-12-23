use super::{
    frame::{CHUNK, FRAME_VERSION, HEADER, MAX_FRAMES},
    *,
};
use crate::test_support::{TransferProgress as _, render, split};

/// Bytes sintéticos deterministas, sin relación con ninguna conversación.
fn sample(length: usize) -> Vec<u8> {
    (0..length)
        .map(|i| u8::try_from((i * 31 + i / 7 + 11) % 256).unwrap())
        .collect::<Vec<_>>()
}
fn complete(assembler: &mut Assembler, frames: &[Vec<u8>]) -> Option<Vec<u8>> {
    let mut done = None;
    for frame in frames {
        if let Progress::Complete(bytes) = assembler.push(frame).unwrap() {
            done = Some(bytes);
        }
    }
    done
}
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

#[test]
fn qr02_real_exchange_files_survive_split_and_join() {
    for bytes in [
        &include_bytes!("../../../../examples/interop/01-inicial.slines")[..],
        &include_bytes!("../../../../examples/interop/02-pedir-contexto.slines")[..],
        &include_bytes!("../../../../examples/interop/03-ampliacion.slines")[..],
    ] {
        let frames = split(bytes).unwrap();
        let mut assembler = Assembler::new();
        assert_eq!(complete(&mut assembler, &frames).as_deref(), Some(bytes));
    }
}

#[test]
fn qr03_limits_reject_empty_and_oversized_transfers() {
    assert_eq!(split(&[]), Err(CodeError::Empty));
    assert_eq!(split(&sample(MAX_TRANSFER + 1)), Err(CodeError::TooLarge));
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

#[test]
fn qr05_frames_of_another_transfer_are_rejected_without_losing_progress() {
    let first = sample(3 * CHUNK);
    let mut second = first.clone();
    second[100] ^= 1;
    let (a, b) = (split(&first).unwrap(), split(&second).unwrap());
    let mut assembler = Assembler::new();
    assembler.push(&a[0]).unwrap();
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
    assembler.push(&a[2]).unwrap();
    assert_eq!(
        assembler.push(&a[1]).unwrap(),
        Progress::Complete(first.clone())
    );
    // Un lector nuevo acepta el segundo envío completo.
    assert_eq!(complete(&mut Assembler::new(), &b), Some(second));
}

#[test]
fn qr06_unknown_version_and_malformed_frames_have_stable_codes() {
    let frames = split(&sample(2 * CHUNK + 5)).unwrap();
    let mut assembler = Assembler::new();
    let mut future = frames[0].clone();
    future[2] = FRAME_VERSION + 1;
    assert_eq!(assembler.push(&future), Err(CodeError::Version));
    assert_eq!(CodeError::Version.code(), "QR_VERSION");
    let edit = |index: usize, change: &dyn Fn(&mut Vec<u8>)| {
        let mut frame = frames[index].clone();
        change(&mut frame);
        frame
    };
    let malformed = [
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
    ];
    for frame in &malformed {
        assert_eq!(assembler.push(frame), Err(CodeError::Frame), "{frame:?}");
    }
    assert_eq!(assembler.progress(), (0, 0));
    assert_eq!(
        complete(&mut assembler, &frames),
        Some(sample(2 * CHUNK + 5))
    );
}

#[test]
fn qr07_corruption_is_caught_by_the_digest_and_restarts_the_reading() {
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
    // La huella alterada identifica otro envío.
    let mut forged = frames[1].clone();
    forged[HEADER - 1] ^= 1;
    assembler.push(&frames[0]).unwrap();
    assert_eq!(assembler.push(&forged), Err(CodeError::Foreign));
    // Con el ciclo siguiente la lectura se completa.
    assert_eq!(complete(&mut assembler, &frames[1..]), Some(bytes));
}

#[test]
fn qr08_every_frame_becomes_a_code_that_the_reader_decodes() {
    let bytes = include_bytes!("../../../../examples/interop/01-inicial.slines");
    let frames = split(bytes).unwrap();
    let codes = matrices(bytes).unwrap();
    assert_eq!(codes.len(), frames.len());
    let mut assembler = Assembler::new();
    let mut done = None;
    // Orden inverso: el lector puede empezar en cualquier punto del ciclo.
    for (matrix, frame) in codes.iter().zip(&frames).rev() {
        assert_eq!(matrix.size, 61);
        let (width, height, luma) = render(matrix, 4, 24).unwrap();
        let read = read_image(width, height, &luma).unwrap();
        assert_eq!(read, std::slice::from_ref(frame));
        if let Progress::Complete(bytes) = assembler.push(&read[0]).unwrap() {
            done = Some(bytes);
        }
    }
    assert_eq!(done.as_deref(), Some(&bytes[..]));
}

#[test]
fn qr09_full_size_frames_and_other_scales_decode() {
    // Trama completa con todos los valores de byte posibles.
    let bytes: Vec<u8> = (0..=255u8).cycle().take(CHUNK * 2).collect();
    let frames = split(&bytes).unwrap();
    let codes = matrices(&bytes).unwrap();
    for scale in [3, 5, 8] {
        let (width, height, luma) = render(&codes[0], scale, 4 * scale).unwrap();
        assert_eq!(
            read_image(width, height, &luma).unwrap(),
            std::slice::from_ref(&frames[0]),
            "escala {scale}"
        );
    }
}

#[test]
fn qr10_images_without_codes_or_with_invalid_shape() {
    let blank = vec![200u8; 320 * 240];
    assert_eq!(read_image(320, 240, &blank), Ok(Vec::new()));
    let noise: Vec<u8> = (0..320 * 240)
        .map(|i| u8::try_from(i * 7919 % 251).unwrap())
        .collect();
    for payload in read_image(320, 240, &noise).unwrap() {
        assert!(Assembler::new().push(&payload).is_err());
    }
    assert_eq!(read_image(320, 240, &blank[1..]), Err(CodeError::Image));
    assert_eq!(read_image(0, 0, &[]), Err(CodeError::Image));
    assert_eq!(read_image(16, 16, &[0; 256]), Err(CodeError::Image));
    assert_eq!(
        read_image(usize::MAX, 2, &blank),
        Err(CodeError::Image),
        "desbordamiento"
    );
    let large = vec![0u8; MAX_PIXELS + 1000];
    assert_eq!(
        read_image(1000, 1001, &large[..1000 * 1001]),
        Err(CodeError::Image)
    );
}

#[test]
fn qr11_a_foreign_code_is_read_but_never_accepted_as_a_frame() {
    let code = qrcode::QrCode::new(b"https://example.invalid/otro").unwrap();
    let matrix = Matrix {
        size: code.width(),
        dark: code
            .to_colors()
            .into_iter()
            .map(|color| color == qrcode::Color::Dark)
            .collect(),
    };
    let (width, height, luma) = render(&matrix, 6, 30).unwrap();
    let read = read_image(width, height, &luma).unwrap();
    assert_eq!(read, [b"https://example.invalid/otro".to_vec()]);
    assert_eq!(Assembler::new().push(&read[0]), Err(CodeError::Frame));
}

/// Imagen sintética con el código de una matriz.
fn image_of(matrix: &Matrix) -> (usize, usize, Vec<u8>) {
    render(matrix, 4, 24).unwrap()
}
/// Matriz de un código cualquiera, que no es una trama de SealedLines.
fn foreign_matrix() -> Matrix {
    let code = qrcode::QrCode::new(b"https://example.invalid/otro").unwrap();
    Matrix {
        size: code.width(),
        dark: code
            .to_colors()
            .into_iter()
            .map(|color| color == qrcode::Color::Dark)
            .collect(),
    }
}

/// Leer una imagen dice qué dejó en el envío: nada, avance o el envío
/// completo. Es la regla que comparten el escritorio y el móvil.
#[test]
fn qr12_reading_an_image_reports_nothing_progress_or_the_whole_transfer() {
    let bytes = sample(2 * CHUNK + 5);
    let codes = matrices(&bytes).unwrap();
    assert_eq!(codes.len(), 3);
    let mut assembler = Assembler::new();
    let blank = vec![200u8; 64 * 64];
    assert_eq!(assembler.read_image(64, 64, &blank), Ok(Reading::Nothing));
    let read = |assembler: &mut Assembler, matrix: &Matrix| {
        let (width, height, luma) = image_of(matrix);
        assembler.read_image(width, height, &luma)
    };
    let partial = |received| Ok(Reading::Partial { received, total: 3 });
    assert_eq!(read(&mut assembler, &codes[2]), partial(1));
    // Una trama repetida no avanza, pero sigue siendo una lectura válida.
    assert_eq!(read(&mut assembler, &codes[2]), partial(1));
    assert_eq!(read(&mut assembler, &codes[0]), partial(2));
    assert_eq!(
        read(&mut assembler, &codes[1]),
        Ok(Reading::Complete(bytes))
    );
    assert_eq!(assembler.progress(), (0, 0));
}

/// Un código rechazado se dice con el avance que queda, y una imagen que no
/// tiene forma de imagen es un error, no una lectura.
#[test]
fn qr13_reading_reports_a_rejected_code_and_keeps_what_was_read() {
    let codes = matrices(&sample(2 * CHUNK)).unwrap();
    let mut assembler = Assembler::new();
    let (width, height, luma) = image_of(&codes[0]);
    assembler.read_image(width, height, &luma).unwrap();
    let (width, height, luma) = image_of(&foreign_matrix());
    assert_eq!(
        assembler.read_image(width, height, &luma),
        Ok(Reading::Rejected {
            error: CodeError::Frame,
            received: 1,
            total: 2,
        })
    );
    // La trama de otro envío tampoco borra lo leído.
    let other = matrices(&sample(CHUNK + 9)).unwrap();
    let (width, height, luma) = image_of(&other[0]);
    assert_eq!(
        assembler.read_image(width, height, &luma),
        Ok(Reading::Rejected {
            error: CodeError::Foreign,
            received: 1,
            total: 2,
        })
    );
    assert_eq!(assembler.read_image(8, 8, &[0; 64]), Err(CodeError::Image));
    assert_eq!(assembler.progress(), (1, 2));
}
