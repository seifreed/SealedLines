//! Lectura de archivos de entrada: un descriptor, archivos regulares y límites.
use super::*;

#[test]
fn imp_input_transcript_is_read_and_its_file_is_left_untouched() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let directory = directory();
    let path = ios_export(directory.path());
    let original = IOS_EXPORT;
    let mut session = read_transcript(&path).unwrap();
    assert_eq!(session.review_range(2, 4).unwrap().rows().len(), 3);
    assert_eq!(std::fs::read(&path).unwrap(), original);
}

#[test]
fn imp_input_directory_is_not_an_exchange_file() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let directory = directory();
    assert!(matches!(
        read_exchange(directory.path()),
        Err(AppError::Input)
    ));
}

#[test]
fn imp_input_file_over_the_limit_is_refused() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let directory = directory();
    let path = ios_export(directory.path());
    assert_eq!(
        read_bounded(&path, 3),
        Err(AppError::Protocol(Error::Limit))
    );
}

#[test]
fn imp_input_zip_extension_is_not_a_transcript() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let directory = directory();
    let original = IOS_EXPORT;
    let zip = directory.path().join("conversation.zip");
    std::fs::write(&zip, original).unwrap();
    assert!(matches!(
        read_transcript(&zip),
        Err(AppError::Import(ImportError::Input))
    ));
}

/// La extensión decide la fuente: `.json` es un chat de Telegram.
#[test]
fn imp_input_json_extension_in_any_case_is_read_as_telegram() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let directory = directory();
    let json = directory.path().join("RESULT.Json");
    std::fs::write(
        &json,
        include_bytes!("../../../../../examples/telegram/result.json"),
    )
    .unwrap();
    assert_eq!(
        read_transcript(&json).unwrap().profile(),
        sealedlines_protocol::transcript::Profile::Telegram
    );
}

#[test]
fn imp_input_json_extension_with_another_format_inside_is_a_json_error() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let directory = directory();
    let original = IOS_EXPORT;
    let json = directory.path().join("RESULT.Json");
    std::fs::write(&json, original).unwrap();
    assert!(matches!(
        read_transcript(&json),
        Err(AppError::Import(ImportError::Json))
    ));
}

#[test]
fn imp_input_missing_transcript_is_an_input_error() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let directory = directory();
    assert!(matches!(
        read_transcript(&directory.path().join("ausente.txt")),
        Err(AppError::Import(ImportError::Input))
    ));
}

#[cfg(unix)]
#[test]
fn imp_input_symlink_to_a_regular_file_is_refused() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let directory = directory();
    let path = ios_export(directory.path());
    let link = directory.path().join("link.TXT");
    std::os::unix::fs::symlink(&path, &link).unwrap();
    assert!(matches!(read_exchange(&link), Err(AppError::Input)));
}

#[cfg(unix)]
#[test]
fn imp_input_device_is_refused() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    assert!(matches!(
        read_exchange(Path::new("/dev/null")),
        Err(AppError::Input)
    ));
}
