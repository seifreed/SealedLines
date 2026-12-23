//! Imágenes: cada trama es un código que el lector decodifica, y lo que no lo es.
use super::*;

#[test]
fn qr08_every_frame_becomes_a_code_that_the_reader_decodes() {
    let bytes = include_bytes!("../../../../../examples/interop/01-inicial.slines");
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

/// Imagen lisa de 320 × 240, sin ningún código.
fn blank() -> Vec<u8> {
    vec![200u8; 320 * 240]
}

#[test]
fn qr10_blank_image_has_no_codes() {
    let blank = blank();
    assert_eq!(read_image(320, 240, &blank), Ok(Vec::new()));
}

#[test]
fn qr10_noise_never_yields_an_accepted_frame() {
    let noise: Vec<u8> = (0..320 * 240)
        .map(|i| u8::try_from(i * 7919 % 251).unwrap())
        .collect();
    for payload in read_image(320, 240, &noise).unwrap() {
        assert!(Assembler::new().push(&payload).is_err());
    }
}

#[test]
fn qr10_buffer_that_does_not_match_its_dimensions_is_an_image_error() {
    let blank = blank();
    assert_eq!(read_image(320, 240, &blank[1..]), Err(CodeError::Image));
    assert_eq!(read_image(0, 0, &[]), Err(CodeError::Image));
    assert_eq!(read_image(16, 16, &[0; 256]), Err(CodeError::Image));
    assert_eq!(
        read_image(usize::MAX, 2, &blank),
        Err(CodeError::Image),
        "desbordamiento"
    );
}

#[test]
fn qr10_image_above_the_pixel_limit_is_an_image_error() {
    let large = vec![0u8; MAX_PIXELS + 1000];
    assert_eq!(
        read_image(1000, 1001, &large[..1000 * 1001]),
        Err(CodeError::Image)
    );
}

#[test]
fn qr11_a_foreign_code_is_read_but_never_accepted_as_a_frame() {
    let matrix = foreign_matrix();
    let (width, height, luma) = render(&matrix, 6, 30).unwrap();
    let read = read_image(width, height, &luma).unwrap();
    assert_eq!(read, [b"https://example.invalid/otro".to_vec()]);
    assert_eq!(Assembler::new().push(&read[0]), Err(CodeError::Frame));
}
