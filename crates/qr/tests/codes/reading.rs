//! Leer una imagen dice qué dejó en el envío: nada, avance, el envío completo
//! o un rechazo. Es el caso de uso que comparten el escritorio y el móvil.
use super::{CHUNK, foreign_matrix, image_of, matrices, sample};
use sealedlines_app::codes::{Reading, Scan};
use sealedlines_protocol::codes::{CodeError, Matrix};
use sealedlines_qr::QrCodes;

/// Lee en el lector la imagen del código de una matriz.
fn read(scan: &mut Scan, matrix: &Matrix) -> Result<Reading, CodeError> {
    let (width, height, luma) = image_of(matrix)?;
    scan.image(&QrCodes, width, height, &luma)
}
fn partial(received: usize, total: usize) -> Result<Reading, CodeError> {
    Ok(Reading::Partial { received, total })
}

#[test]
fn qr12_image_without_a_code_reads_nothing() {
    let blank = vec![200u8; 64 * 64];
    assert_eq!(
        Scan::new().image(&QrCodes, 64, 64, &blank),
        Ok(Reading::Nothing)
    );
}

#[test]
fn qr12_each_new_frame_advances_and_a_repeated_one_does_not() {
    let codes = matrices(&sample(2 * CHUNK + 5)).unwrap();
    assert_eq!(codes.len(), 3);
    let mut scan = Scan::new();
    assert_eq!(read(&mut scan, &codes[2]), partial(1, 3));
    // Una trama repetida no avanza, pero sigue siendo una lectura válida.
    assert_eq!(read(&mut scan, &codes[2]), partial(1, 3));
    assert_eq!(read(&mut scan, &codes[0]), partial(2, 3));
}

#[test]
fn qr12_last_frame_returns_the_whole_transfer_and_cleans_the_reader() {
    let bytes = sample(2 * CHUNK + 5);
    let codes = matrices(&bytes).unwrap();
    let mut scan = Scan::new();
    read(&mut scan, &codes[2]).unwrap();
    read(&mut scan, &codes[0]).unwrap();
    assert_eq!(read(&mut scan, &codes[1]), Ok(Reading::Complete(bytes)));
    // El lector queda limpio: la siguiente trama empieza otro envío.
    assert_eq!(read(&mut scan, &codes[0]), partial(1, 3));
}

/// Lector que ya leyó la primera de las dos tramas de un envío. Devuelve
/// también la segunda, para comprobar después lo que quedó leído.
fn reader_with_one_of_two_frames() -> (Scan, Vec<u8>, Matrix) {
    let bytes = sample(2 * CHUNK);
    let mut codes = matrices(&bytes).unwrap_or_default().into_iter();
    let (Some(first), Some(second)) = (codes.next(), codes.next()) else {
        return (
            Scan::new(),
            bytes,
            Matrix {
                size: 0,
                dark: Vec::new(),
            },
        );
    };
    let mut scan = Scan::new();
    assert_eq!(read(&mut scan, &first), partial(1, 2));
    (scan, bytes, second)
}

// Un código rechazado se dice con el avance que queda, y una imagen que no
// tiene forma de imagen es un error, no una lectura.

#[test]
fn qr13_code_that_is_not_a_frame_is_rejected_with_the_progress_kept() {
    let (mut scan, _, _) = reader_with_one_of_two_frames();
    assert_eq!(
        read(&mut scan, &foreign_matrix().unwrap()),
        Ok(Reading::Rejected {
            error: CodeError::Frame,
            received: 1,
            total: 2,
        })
    );
}

#[test]
fn qr13_frame_of_another_transfer_is_rejected_with_the_progress_kept() {
    let (mut scan, _, _) = reader_with_one_of_two_frames();
    // La trama de otro envío tampoco borra lo leído.
    let other = matrices(&sample(CHUNK + 9)).unwrap();
    assert_eq!(
        read(&mut scan, &other[0]),
        Ok(Reading::Rejected {
            error: CodeError::Foreign,
            received: 1,
            total: 2,
        })
    );
}

#[test]
fn qr13_shapeless_image_is_an_error_and_keeps_what_was_read() {
    let (mut scan, bytes, second) = reader_with_one_of_two_frames();
    assert_eq!(scan.image(&QrCodes, 8, 8, &[0; 64]), Err(CodeError::Image));
    assert_eq!(read(&mut scan, &second), Ok(Reading::Complete(bytes)));
}
