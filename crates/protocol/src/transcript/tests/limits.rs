//! Límites y codificación de la entrada, y códigos estables de rechazo.
use super::*;

#[test]
fn imp06_invalid_bytes_nul_and_lone_carriage_return_are_encoding_errors() {
    for (bytes, reason) in [
        (b"\xff".as_slice(), "encoding"),
        (b"\0", "nul"),
        (b"Texto\r", "carriage_return"),
        // Estén donde estén: al principio, en medio o al final.
        (b"\0Texto", "nul"),
        (b"Tex\0to", "nul"),
        (b"Texto\0", "nul"),
        (b"\rTexto", "carriage_return"),
        (b"Tex\rto", "carriage_return"),
    ] {
        let read = || ImportSession::parse(bytes);
        assert_read_rejected(read, ImportError::Encoding, reason, reason);
    }
}

#[test]
fn imp07_input_of_exactly_the_limit_passes_and_one_more_byte_is_a_size_error() {
    let mut text = lines(1).into_bytes();
    text.resize(INPUT_LIMIT, b'a');
    assert!(ImportSession::parse(&text).is_ok());
    text.push(b'a');
    let read = || ImportSession::parse(&text);
    assert_read_rejected(read, ImportError::Size, "size", "un byte de más");
}

#[test]
fn imp08_fifty_thousand_records_load_and_one_more_is_a_count_error() {
    assert_eq!(parse(&lines(50_000)).records().len(), 50_000);
    let many = lines(50_001);
    let read = || ImportSession::parse(many.as_bytes());
    assert_read_rejected(read, ImportError::Count, "count", "un registro de más");
}

/// Los once códigos de rechazo del importador.
const CODES: [(ImportError, &str); 11] = [
    (ImportError::Input, "IMP_INPUT"),
    (ImportError::Size, "IMP_SIZE"),
    (ImportError::Encoding, "IMP_ENCODING"),
    (ImportError::Header, "IMP_HEADER"),
    (ImportError::Count, "IMP_COUNT"),
    (ImportError::Range, "IMP_RANGE"),
    (ImportError::Barrier, "IMP_BARRIER"),
    (ImportError::Participants, "IMP_PARTICIPANTS"),
    (ImportError::Review, "IMP_REVIEW"),
    (ImportError::DateOrder, "IMP_DATE_ORDER"),
    (ImportError::Json, "IMP_JSON"),
];

#[test]
fn imp25_every_rejection_has_its_stable_code() {
    for (error, code) in CODES {
        assert_eq!(error.code(), code);
    }
}

/// El dominio no redacta textos para la persona: un rechazo se escribe como
/// su código y la interfaz pone la frase.
#[test]
fn imp25_rejection_is_written_as_its_stable_code() {
    for (error, code) in CODES {
        assert_eq!(error.to_string(), code);
    }
}

/// El tamaño se mira antes de leer nada: una entrada que pasa de su límite
/// es demasiado grande, sea además texto ilegible o lleve un carácter nulo.
#[test]
fn imp07_input_above_the_limit_is_a_size_error_whatever_it_holds() {
    for filler in [0xff, 0] {
        let bytes = vec![filler; INPUT_LIMIT + 1];
        let read = || ImportSession::parse(&bytes);
        assert_read_rejected(read, ImportError::Size, "size", "de más y además ilegible");
    }
}

/// El carácter nulo se rechaza antes que el retorno de carro suelto: con
/// los dos, el motivo es el nulo.
#[test]
fn imp06_nul_is_named_before_a_lone_carriage_return() {
    for bytes in [b"Tex\rto\0".as_slice(), b"\0Tex\rto"] {
        let read = || ImportSession::parse(bytes);
        assert_read_rejected(
            read,
            ImportError::Encoding,
            "nul",
            "nulo y retorno de carro",
        );
    }
}
