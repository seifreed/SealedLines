//! Lectura con cámara sobre un lector de pega: qué consta de un código
//! rechazado y qué imagen ni siquiera llega al lector. La lectura de códigos
//! de verdad se prueba en `sealedlines-qr`.
use crate::{
    codes::{Reading, Scan},
    ports::CodeReader,
};
use sealedlines_diagnostics::testing::{capture, named};
use sealedlines_protocol::codes::CodeError;
use std::cell::Cell;

/// Lado de una imagen que el lector admite.
const SIDE: usize = 64;

/// Lector que encuentra siempre los mismos códigos y cuenta las imágenes
/// que le llegan.
struct Fixed {
    contents: Vec<Vec<u8>>,
    images: Cell<usize>,
}
impl Fixed {
    fn finding(contents: &[&[u8]]) -> Self {
        Self {
            contents: contents.iter().map(|content| content.to_vec()).collect(),
            images: Cell::new(0),
        }
    }
}
impl CodeReader for Fixed {
    fn read(&self, _: usize, _: usize, _: &[u8]) -> Result<Vec<Vec<u8>>, CodeError> {
        self.images.set(self.images.get() + 1);
        Ok(self.contents.clone())
    }
}

fn image(scan: &mut Scan, reader: &Fixed) -> Result<Reading, CodeError> {
    scan.image(reader, SIDE, SIDE, &vec![0; SIDE * SIDE])
}

/// La cámara repite el mismo código en cada imagen: su rechazo consta una
/// vez por lectura, con su código y sin el contenido.
#[test]
fn rejected_code_is_one_warning_however_often_the_camera_repeats_it() {
    let reader = Fixed::finding(&[b"CONTENIDO_AJENO_SINTETICO"]);
    let mut scan = Scan::new();
    let rejected = Ok(Reading::Rejected {
        error: CodeError::Frame,
        received: 0,
        total: 0,
    });
    let (first, events) = capture(|| image(&mut scan, &reader));
    assert_eq!(first, rejected);
    let noted = named(&events, "codes.frame_rejected");
    assert_eq!(noted.len(), 1);
    assert_eq!(noted[0]["level"], "WARN");
    assert_eq!(noted[0]["error_code"], "QR_FRAME");
    assert!(!format!("{events:?}").contains("CONTENIDO_AJENO_SINTETICO"));
    let (again, events) = capture(|| image(&mut scan, &reader));
    assert_eq!(again, rejected);
    assert!(named(&events, "codes.frame_rejected").is_empty());
    // Otra lectura empieza de cero: el mismo motivo vuelve a constar.
    let (_, events) = capture(|| image(&mut Scan::new(), &reader));
    assert_eq!(named(&events, "codes.frame_rejected").len(), 1);
}

/// Una imagen sin códigos no deja rastro.
#[test]
fn image_without_codes_reads_nothing_and_logs_nothing() {
    let reader = Fixed::finding(&[]);
    let (reading, events) = capture(|| image(&mut Scan::new(), &reader));
    assert_eq!(reading, Ok(Reading::Nothing));
    assert!(events.is_empty());
}

/// Una imagen que no tiene forma de imagen se rechaza antes de buscar
/// códigos en ella.
#[test]
fn image_of_an_unsupported_shape_never_reaches_the_reader() {
    let reader = Fixed::finding(&[]);
    let short = vec![0; SIDE * SIDE - 1];
    assert_eq!(
        Scan::new().image(&reader, SIDE, SIDE, &short),
        Err(CodeError::Image)
    );
    assert_eq!(reader.images.get(), 0);
    assert_eq!(image(&mut Scan::new(), &reader), Ok(Reading::Nothing));
    assert_eq!(reader.images.get(), 1);
}

/// Cada motivo de rechazo consta una vez: el segundo, distinto del primero,
/// también deja su aviso, y ninguno de los dos se repite después.
#[test]
fn second_reason_for_rejection_in_the_same_reading_is_noted_as_well() {
    let file = vec![b'A'; 300];
    let other_file = vec![b'B'; 300];
    let frames = sealedlines_protocol::test_support::split(&file).unwrap();
    let other_frames = sealedlines_protocol::test_support::split(&other_file).unwrap();
    let own = Fixed::finding(&[&frames[0]]);
    let garbage = Fixed::finding(&[b"CONTENIDO_AJENO_SINTETICO"]);
    let foreign = Fixed::finding(&[&other_frames[0]]);
    let mut scan = Scan::new();
    let (reading, events) = capture(|| image(&mut scan, &own));
    assert_eq!(
        reading,
        Ok(Reading::Partial {
            received: 1,
            total: 2
        })
    );
    assert!(events.is_empty());
    let codes_noted = |scan: &mut Scan, reader: &Fixed| {
        let (_, events) = capture(|| image(scan, reader));
        named(&events, "codes.frame_rejected")
            .iter()
            .map(|event| event["error_code"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(codes_noted(&mut scan, &garbage), ["QR_FRAME"]);
    assert_eq!(codes_noted(&mut scan, &foreign), ["QR_FOREIGN"]);
    assert!(codes_noted(&mut scan, &garbage).is_empty());
    assert!(codes_noted(&mut scan, &foreign).is_empty());
}
