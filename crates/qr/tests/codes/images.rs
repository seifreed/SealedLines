//! Imágenes: cada trama es un código que el lector decodifica, y lo que no lo es.
use super::{CHUNK, foreign_matrix, matrices};
use sealedlines_app::{
    codes::{Reading, Scan},
    ports::{CodeDrawer as _, CodeReader as _},
};
use sealedlines_protocol::{
    codes::{CodeError, MAX_PIXELS, frames},
    test_support::render,
};
use sealedlines_qr::QrCodes;

#[test]
fn qr08_every_frame_becomes_a_code_that_the_reader_decodes() {
    let bytes = include_bytes!("../../../../examples/interop/01-inicial.slines");
    let split = frames(bytes).unwrap();
    let codes = matrices(bytes).unwrap();
    assert_eq!(codes.len(), split.len());
    let mut scan = Scan::new();
    let mut done = None;
    // Orden inverso: el lector puede empezar en cualquier punto del ciclo.
    for (matrix, frame) in codes.iter().zip(&split).rev() {
        assert_eq!(matrix.size, 61);
        let (width, height, luma) = render(matrix, 4, 24).unwrap();
        let read = QrCodes.read(width, height, &luma).unwrap();
        assert_eq!(read, std::slice::from_ref(frame));
        if let Reading::Complete(bytes) = scan.image(&QrCodes, width, height, &luma).unwrap() {
            done = Some(bytes);
        }
    }
    assert_eq!(done.as_deref(), Some(&bytes[..]));
}

#[test]
fn qr09_full_size_frames_and_other_scales_decode() {
    // Trama completa con todos los valores de byte posibles.
    let bytes: Vec<u8> = (0..=255u8).cycle().take(CHUNK * 2).collect();
    let split = frames(&bytes).unwrap();
    let codes = matrices(&bytes).unwrap();
    for scale in [3, 5, 8] {
        let (width, height, luma) = render(&codes[0], scale, 4 * scale).unwrap();
        assert_eq!(
            QrCodes.read(width, height, &luma).unwrap(),
            std::slice::from_ref(&split[0]),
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
    assert_eq!(QrCodes.read(320, 240, &blank), Ok(Vec::new()));
}

#[test]
fn qr10_noise_never_yields_an_accepted_frame() {
    let noise: Vec<u8> = (0..320 * 240)
        .map(|i| u8::try_from(i * 7919 % 251).unwrap())
        .collect();
    let reading = Scan::new().image(&QrCodes, 320, 240, &noise).unwrap();
    assert!(matches!(
        reading,
        Reading::Nothing | Reading::Rejected { .. }
    ));
}

#[test]
fn qr10_buffer_that_does_not_match_its_dimensions_is_an_image_error() {
    let blank = blank();
    let read = |width, height, luma: &[u8]| Scan::new().image(&QrCodes, width, height, luma);
    assert_eq!(read(320, 240, &blank[1..]), Err(CodeError::Image));
    assert_eq!(
        read(usize::MAX, 2, &blank),
        Err(CodeError::Image),
        "desbordamiento"
    );
}

/// Una imagen cuyo búfer sí casa con sus dimensiones, pero con un lado menor
/// que el mínimo, tampoco se lee.
#[test]
fn qr10_image_with_a_side_below_the_minimum_is_an_image_error() {
    let read = |width, height, luma: &[u8]| Scan::new().image(&QrCodes, width, height, luma);
    assert_eq!(read(0, 0, &[]), Err(CodeError::Image));
    assert_eq!(read(16, 16, &[0; 256]), Err(CodeError::Image));
    assert_eq!(read(31, 64, &[0; 31 * 64]), Err(CodeError::Image));
    assert_eq!(read(64, 31, &[0; 64 * 31]), Err(CodeError::Image));
}

#[test]
fn qr10_image_above_the_pixel_limit_is_an_image_error() {
    let large = vec![0u8; MAX_PIXELS + 1000];
    assert_eq!(
        Scan::new().image(&QrCodes, 1000, 1001, &large[..1000 * 1001]),
        Err(CodeError::Image)
    );
}

#[test]
fn qr11_a_foreign_code_is_read_but_never_accepted_as_a_frame() {
    let matrix = foreign_matrix().unwrap();
    let (width, height, luma) = render(&matrix, 6, 30).unwrap();
    let read = QrCodes.read(width, height, &luma).unwrap();
    assert_eq!(read, [b"https://example.invalid/otro".to_vec()]);
    assert_eq!(
        Scan::new().image(&QrCodes, width, height, &luma),
        Ok(Reading::Rejected {
            error: CodeError::Frame,
            received: 0,
            total: 0,
        })
    );
}

/// Una trama del tamaño del formato cabe en un código; lo que no cabe no se
/// recorta ni se reparte: no se dibuja.
#[test]
fn frame_that_does_not_fit_in_one_code_is_not_drawn() {
    let largest = frames(&super::sample(CHUNK)).unwrap().remove(0);
    assert!(QrCodes.draw(&largest).is_ok());
    let oversized = vec![0; largest.len() * 4];
    assert_eq!(QrCodes.draw(&oversized).err(), Some(CodeError::TooLarge));
}

/// La corrección de errores es la M: un código de la versión 11 lleva con
/// ella 251 bytes y ni uno más. Con una corrección menor cabría más, y un
/// código dañado se leería peor; con una mayor no cabría una trama.
#[test]
fn code_holds_exactly_what_version_11_with_medium_correction_holds() {
    // Bytes que solo caben en modo binario: ni cifras ni letras ni kanji.
    const CAPACITY: usize = 251;
    let drawn = QrCodes.draw(&vec![0xa7; CAPACITY]).unwrap();
    assert_eq!(drawn.size, 61);
    assert_eq!(
        QrCodes.draw(&vec![0xa7; CAPACITY + 1]).err(),
        Some(CodeError::TooLarge)
    );
}
