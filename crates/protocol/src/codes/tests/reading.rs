//! Leer una imagen dice qué dejó en el envío: nada, avance, el envío completo
//! o un rechazo. Es la regla que comparten el escritorio y el móvil.
use super::*;

/// Lee en el lector la imagen del código de una matriz.
fn read(assembler: &mut Assembler, matrix: &Matrix) -> Result<Reading, CodeError> {
    let (width, height, luma) = image_of(matrix);
    assembler.read_image(width, height, &luma)
}
fn partial(received: usize) -> Result<Reading, CodeError> {
    Ok(Reading::Partial { received, total: 3 })
}

#[test]
fn qr12_image_without_a_code_reads_nothing() {
    let mut assembler = Assembler::new();
    let blank = vec![200u8; 64 * 64];
    assert_eq!(assembler.read_image(64, 64, &blank), Ok(Reading::Nothing));
}

#[test]
fn qr12_each_new_frame_advances_and_a_repeated_one_does_not() {
    let bytes = sample(2 * CHUNK + 5);
    let codes = matrices(&bytes).unwrap();
    assert_eq!(codes.len(), 3);
    let mut assembler = Assembler::new();
    assert_eq!(read(&mut assembler, &codes[2]), partial(1));
    // Una trama repetida no avanza, pero sigue siendo una lectura válida.
    assert_eq!(read(&mut assembler, &codes[2]), partial(1));
    assert_eq!(read(&mut assembler, &codes[0]), partial(2));
}

#[test]
fn qr12_last_frame_returns_the_whole_transfer_and_cleans_the_reader() {
    let bytes = sample(2 * CHUNK + 5);
    let codes = matrices(&bytes).unwrap();
    let mut assembler = Assembler::new();
    read(&mut assembler, &codes[2]).unwrap();
    read(&mut assembler, &codes[0]).unwrap();
    assert_eq!(
        read(&mut assembler, &codes[1]),
        Ok(Reading::Complete(bytes))
    );
    assert_eq!(assembler.progress(), (0, 0));
}

/// Lector que ya leyó la primera de las dos tramas de un envío.
fn reader_with_one_of_two_frames() -> Assembler {
    let codes = matrices(&sample(2 * CHUNK)).unwrap();
    let mut assembler = Assembler::new();
    let (width, height, luma) = image_of(&codes[0]);
    assembler.read_image(width, height, &luma).unwrap();
    assembler
}

// Un código rechazado se dice con el avance que queda, y una imagen que no
// tiene forma de imagen es un error, no una lectura.

#[test]
fn qr13_code_that_is_not_a_frame_is_rejected_with_the_progress_kept() {
    let mut assembler = reader_with_one_of_two_frames();
    let (width, height, luma) = image_of(&foreign_matrix());
    assert_eq!(
        assembler.read_image(width, height, &luma),
        Ok(Reading::Rejected {
            error: CodeError::Frame,
            received: 1,
            total: 2,
        })
    );
}

#[test]
fn qr13_frame_of_another_transfer_is_rejected_with_the_progress_kept() {
    let mut assembler = reader_with_one_of_two_frames();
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
}

#[test]
fn qr13_shapeless_image_is_an_error_and_keeps_what_was_read() {
    let mut assembler = reader_with_one_of_two_frames();
    assert_eq!(assembler.read_image(8, 8, &[0; 64]), Err(CodeError::Image));
    assert_eq!(assembler.progress(), (1, 2));
}
