//! Lectura de archivos de entrada: un descriptor, archivos regulares y límites.
use super::*;

#[test]
fn imp_input_single_descriptor_regular_files_and_limits() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let directory = directory();
    let path = directory.path().join("conversation.TXT");
    let original = include_bytes!("../../../../../examples/whatsapp/ios.txt");
    std::fs::write(&path, original).unwrap();
    let mut session = read_transcript(&path).unwrap();
    assert_eq!(session.review_range(2, 4).unwrap().rows().len(), 3);
    assert_eq!(std::fs::read(&path).unwrap(), original);
    assert!(matches!(
        read_exchange(directory.path()),
        Err(AppError::Input)
    ));
    assert_eq!(
        read_bounded(&path, 3),
        Err(AppError::Protocol(Error::Limit))
    );
    let zip = directory.path().join("conversation.zip");
    std::fs::write(&zip, original).unwrap();
    assert!(matches!(
        read_transcript(&zip),
        Err(AppError::Import(ImportError::Input))
    ));
    // La extensión decide la fuente: `.json` es un chat de Telegram.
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
    std::fs::write(&json, original).unwrap();
    assert!(matches!(
        read_transcript(&json),
        Err(AppError::Import(ImportError::Json))
    ));
    assert!(matches!(
        read_transcript(&directory.path().join("ausente.txt")),
        Err(AppError::Import(ImportError::Input))
    ));
    #[cfg(unix)]
    {
        let link = directory.path().join("link.TXT");
        std::os::unix::fs::symlink(&path, &link).unwrap();
        assert!(matches!(read_exchange(&link), Err(AppError::Input)));
        assert!(matches!(
            read_exchange(Path::new("/dev/null")),
            Err(AppError::Input)
        ));
    }
}
