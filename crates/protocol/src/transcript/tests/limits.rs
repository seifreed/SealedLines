//! Límites y codificación de la entrada, y códigos estables de rechazo.
use super::*;

#[test]
fn imp06_invalid_bytes_nul_and_lone_carriage_return_are_encoding_errors() {
    for bytes in [b"\xff".as_slice(), b"\0", b"Texto\r"] {
        assert!(matches!(
            ImportSession::parse(bytes),
            Err(ImportError::Encoding)
        ));
    }
}

#[test]
fn imp07_input_of_exactly_the_limit_passes_and_one_more_byte_is_a_size_error() {
    let mut text = lines(1).into_bytes();
    text.resize(INPUT_LIMIT, b'a');
    assert!(ImportSession::parse(&text).is_ok());
    text.push(b'a');
    assert!(matches!(
        ImportSession::parse(&text),
        Err(ImportError::Size)
    ));
}

#[test]
fn imp08_fifty_thousand_records_load_and_one_more_is_a_count_error() {
    assert_eq!(parse(&lines(50_000)).records.len(), 50_000);
    assert!(matches!(
        ImportSession::parse(lines(50_001).as_bytes()),
        Err(ImportError::Count)
    ));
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

#[test]
fn imp25_message_for_the_person_is_a_plain_sentence_without_the_code() {
    for (error, _) in CODES {
        // La frase para la persona nunca es el código interno.
        assert_eq!(error.to_string(), error.message());
        assert!(!error.message().contains("IMP_") && error.message().len() > 20);
    }
}
