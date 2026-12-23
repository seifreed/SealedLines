//! Límites de entrada y códigos estables de rechazo.
use super::*;

#[test]
fn imp07_imp08_input_limits() {
    let mut text = lines(1).into_bytes();
    text.resize(INPUT_LIMIT, b'a');
    assert!(ImportSession::parse(&text).is_ok());
    text.push(b'a');
    assert!(matches!(
        ImportSession::parse(&text),
        Err(ImportError::Size)
    ));
    assert_eq!(parse(&lines(50_000)).records.len(), 50_000);
    assert!(matches!(
        ImportSession::parse(lines(50_001).as_bytes()),
        Err(ImportError::Count)
    ));
}

#[test]
fn imp25_stable_codes_and_plain_messages() {
    let all = [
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
    for (error, code) in all {
        assert_eq!(error.code(), code);
        // La frase para la persona nunca es el código interno.
        assert_eq!(error.to_string(), error.message());
        assert!(!error.message().contains("IMP_") && error.message().len() > 20);
    }
}
