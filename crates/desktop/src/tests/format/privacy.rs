//! Propiedades de privacidad de la v2 sobre archivos que escribe la
//! aplicación: con el mismo mensaje entregado, ni el recibo ni el tamaño del
//! archivo dependen de cuántos mensajes tiene el tramo, y la posición del
//! mensaje no dice cuántos lo preceden.
use super::*;

/// El recibo sin sus valores aleatorios. Comprueba de paso que cada
/// posición, sea un mensaje o relleno, es un único resumen de 32 octetos.
fn masked(mut receipt: Value) -> String {
    use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
    let total = u16::try_from(receipt["n"].as_u64().unwrap()).unwrap();
    let mut digests = BTreeSet::new();
    for position in 1..=total {
        let slot = receipt[format!("m{position:03}")].as_object_mut().unwrap();
        assert_eq!(slot.len(), 1);
        let list = slot["_sd"].as_array_mut().unwrap();
        assert_eq!(list.len(), 1);
        let digest = list[0].as_str().unwrap().to_owned();
        assert_eq!(BASE64_URL_SAFE_NO_PAD.decode(&digest).unwrap().len(), 32);
        assert!(digests.insert(digest), "resúmenes distintos");
        list[0] = "RESUMEN".into();
    }
    receipt["iss"] = "EMISOR".into();
    serde_json::to_string(&receipt).unwrap()
}

/// Una entrega del último mensaje de un tramo.
struct Sample {
    /// Mensajes del tramo.
    size: usize,
    /// Posición del recibo en la que cayó el mensaje entregado.
    position: u16,
    /// Tamaño del archivo escrito.
    bytes: usize,
    file: Opened,
}

/// Seis rondas de entregas con tramos de uno a dieciséis mensajes.
fn sample_deliveries() -> Vec<Sample> {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    let mut samples = Vec::new();
    for round in 0..6 {
        for size in [1, 2, 9, 15, 16] {
            let (case, file) = deliver_last(&mut desk, size, &format!("{size}-{round}"));
            let bytes = std::fs::read(&file).unwrap();
            samples.push(Sample {
                size,
                position: case.authorized[0],
                bytes: bytes.len(),
                file: opened(&bytes),
            });
        }
    }
    samples
}
/// Las entregas se escriben una sola vez; cada prueba mira una propiedad
/// distinta de las mismas.
fn samples() -> &'static [Sample] {
    static SAMPLES: std::sync::LazyLock<Vec<Sample>> = std::sync::LazyLock::new(sample_deliveries);
    &SAMPLES
}

#[test]
fn v2_desktop_delivery_is_a_bucket_of_sixteen_with_a_single_disclosure() {
    for Sample {
        size,
        position,
        file,
        ..
    } in samples()
    {
        assert_format(file, 2);
        assert_eq!(file.receipt["n"], 16, "{size} mensajes");
        assert_eq!(file.delivery["slots"], json!([position]));
        // Viaja una sola revelación: la del mensaje entregado.
        let presentation = file.delivery["presentation"].as_str().unwrap();
        assert_eq!(presentation.matches('~').count(), 2);
    }
}

#[test]
fn v2_desktop_receipt_does_not_depend_on_the_span_size() {
    let receipts: BTreeSet<String> = samples()
        .iter()
        .map(|sample| masked(sample.file.receipt.clone()))
        .collect();
    assert_eq!(receipts.len(), 1, "el recibo no depende del tramo");
}

/// Tamaño del archivo según las cifras de la posición entregada, que es lo
/// único que puede variar.
#[test]
fn v2_desktop_file_size_does_not_depend_on_the_span_size() {
    let mut sizes: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    for sample in samples() {
        let digits = sample.position.to_string().len();
        sizes.entry(digits).or_default().insert(sample.bytes);
    }
    assert!(
        sizes.values().all(|lengths| lengths.len() == 1),
        "{sizes:?}"
    );
}

/// Posiciones en las que cayó el segundo y último mensaje de un tramo de dos.
#[test]
fn v2_desktop_position_does_not_tell_where_the_span_starts() {
    let places: BTreeSet<u16> = samples()
        .iter()
        .filter(|sample| sample.size == 2)
        .map(|sample| sample.position)
        .collect();
    assert!(places.len() > 1 && places.iter().all(|place| (2..=16).contains(place)));
}

/// Lo que el lector tiene delante tras aceptar la entrega de un tramo de
/// `size` mensajes: posiciones, huecos y huecos que puede pedir.
fn viewer_reading(size: usize) -> [usize; 3] {
    let mut source = Desk::unlocked(DesktopMode::Source);
    let (_, file) = deliver_last(&mut source, size, "lector");
    let mut viewer = Desk::unlocked(DesktopMode::Viewer);
    let case = case_of(accept(&mut viewer, &file));
    let holes = case.lines.len() - revealed(&case.lines).len();
    [case.lines.len(), holes, case.requestable.len()]
}

/// Quince huecos iguales y los quince se pueden pedir: el lector no
/// distingue un mensaje retenido de una posición de relleno.
#[test]
fn v2_viewer_sees_the_same_holes_whatever_the_span_size() {
    for size in [1, 2, 9, 16] {
        assert_eq!(viewer_reading(size), [16, 15, 15], "{size} mensajes");
    }
}

/// Un mensaje más cambia de cubo: es lo único que se filtra.
#[test]
fn v2_viewer_sees_another_bucket_with_one_message_more() {
    assert_eq!(viewer_reading(17), [32, 31, 31]);
}
