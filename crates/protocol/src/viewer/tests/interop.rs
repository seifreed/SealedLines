//! Vectores generados por otras plataformas o implementaciones.
use super::*;

#[test]
#[ignore = "requiere vectores sintéticos generados por otras plataformas o implementaciones"]
fn interop_cross_platform() {
    let root = std::path::PathBuf::from(
        std::env::var_os("SEALEDLINES_INTEROP_DIR")
            .expect("Define SEALEDLINES_INTEROP_DIR con los vectores sintéticos"),
    );
    let cases = if root.join("initial.slines").is_file() {
        vec![root]
    } else {
        let cases: Vec<_> = std::fs::read_dir(root)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.join("initial.slines").is_file())
            .collect();
        assert_eq!(cases.len(), 6, "Se requieren los seis emisores nativos");
        cases
    };
    for directory in cases {
        let initial = std::fs::read(directory.join("initial.slines")).unwrap();
        let request = std::fs::read(directory.join("request.slines")).unwrap();
        let grant = std::fs::read(directory.join("grant.slines")).unwrap();
        let mut case = ViewerCase::open(verify_initial(&initial).unwrap());
        // La petición se hace de verdad, con el azar de la que vino: el
        // expediente queda como lo deja la aplicación, no a medias.
        request_as_in(&mut case, &request);
        let request = read_document(Document::Envelope, &request).unwrap();
        assert_eq!(request["receiptId"], case.receipt_id());
        assert_eq!(request["slot"], 2);
        assert_eq!(case.incorporate(&grant), Ok(ImportResult::Applied));
        assert!(matches!(
            case.visible_lines()[0],
            VisibleLine::Private { position: 1 }
        ));
        assert!(matches!(
            case.visible_lines()[1],
            VisibleLine::Revealed { position: 2, .. }
        ));
        assert_eq!(case.incorporate(&grant), Ok(ImportResult::AlreadyApplied));
    }
}
#[test]
#[ignore = "requiere vectores v2 sintéticos generados por otra implementación"]
fn interop_v2_cross_platform() {
    let directory = std::path::PathBuf::from(
        std::env::var_os("SEALEDLINES_INTEROP_DIR")
            .expect("Define SEALEDLINES_INTEROP_DIR con los vectores sintéticos"),
    );
    let initial = std::fs::read(directory.join("initial.slines")).unwrap();
    let request = std::fs::read(directory.join("request.slines")).unwrap();
    let grant = std::fs::read(directory.join("grant.slines")).unwrap();
    let mut case = ViewerCase::open(verify_initial(&initial).unwrap());
    assert_eq!(case.format_version(), 2);
    assert_eq!(case.visible_lines().len(), 16);
    let before = revealed(&case);
    assert_eq!(before.len(), 1);
    request_as_in(&mut case, &request);
    let request = read_document(Document::Envelope, &request).unwrap();
    assert_eq!(request["receiptId"], case.receipt_id());
    let slot = position(&request["slot"]);
    assert_eq!(slot + 1, before[0]);
    assert_eq!(case.incorporate(&grant), Ok(ImportResult::Applied));
    assert_eq!(revealed(&case), [slot, slot + 1]);
    assert_eq!(case.incorporate(&grant), Ok(ImportResult::AlreadyApplied));
}
