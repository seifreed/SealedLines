//! Intercambio completo con archivos y dos almacenes reales.
use super::*;

/// Almacén de la fuente y del lector en una misma carpeta privada.
struct TwoVaults {
    directory: tempfile::TempDir,
    source: Vault,
    viewer: Vault,
}

impl TwoVaults {
    fn create() -> Self {
        let directory = directory();
        let source =
            Vault::create(&directory.path().join("source.db"), Mode::Source, phrase()).unwrap();
        let viewer =
            Vault::create(&directory.path().join("viewer.db"), Mode::Viewer, phrase()).unwrap();
        Self {
            directory,
            source,
            viewer,
        }
    }
    fn path(&self, name: &str) -> PathBuf {
        self.directory.path().join(name)
    }
    /// Cierra los dos almacenes y los vuelve a abrir, como tras reiniciar.
    fn restart(self) -> Self {
        let Self {
            directory,
            source,
            viewer,
        } = self;
        source.lock();
        viewer.lock();
        let source =
            Vault::unlock(&directory.path().join("source.db"), Mode::Source, phrase()).unwrap();
        let viewer =
            Vault::unlock(&directory.path().join("viewer.db"), Mode::Viewer, phrase()).unwrap();
        Self {
            directory,
            source,
            viewer,
        }
    }
    /// Emite la entrega inicial de `draft` en `initial.slines`. Devuelve el recibo.
    fn deliver(&mut self, draft: SourceCase, slots: &[u16]) -> String {
        let preview = draft.preview_initial_now(slots).unwrap();
        let path = self.path("initial.slines");
        let result = commit_initial(
            &mut self.source,
            draft,
            preview,
            Some(Output::File(&path)),
            false,
        )
        .unwrap();
        let ExportResult::Written { receipt_id: id, .. } = result else {
            panic!("Se debe crear la entrega");
        };
        id
    }
}

/// Una emisión cancelada no deja nada; una emitida no se duplica ni se
/// sustituye su archivo.
fn initial_is_committed_once(vaults: &mut TwoVaults) -> String {
    let draft = source();
    let preview = draft.preview_initial_now(&[3]).unwrap();
    assert_eq!(
        commit_initial(&mut vaults.source, draft, preview, None, false).unwrap(),
        ExportResult::Cancelled
    );
    assert!(vaults.source.list_cases(0).unwrap().is_empty());
    let id = vaults.deliver(source(), &[3]);
    let initial_path = vaults.path("initial.slines");
    let duplicate = source();
    let preview = duplicate.preview_initial_now(&[3]).unwrap();
    let forbidden = vaults.path("duplicate.slines");
    assert_eq!(
        commit_initial(
            &mut vaults.source,
            duplicate,
            preview,
            Some(Output::File(&forbidden)),
            false
        ),
        Err(AppError::LabelTaken)
    );
    assert!(!forbidden.exists());
    assert_eq!(vaults.source.list_cases(0).unwrap().len(), 1);
    let original = std::fs::read(&initial_path).unwrap();
    assert!(matches!(
        retry_export(
            &mut vaults.source,
            &id,
            "initial",
            Some(Output::File(&initial_path))
        )
        .unwrap(),
        ExportResult::Pending { .. }
    ));
    assert_eq!(std::fs::read(&initial_path).unwrap(), original);
    id
}

/// La ampliación que no se pudo escribir queda pendiente y se recupera sin
/// volver a firmar; el lector la incorpora una sola vez.
fn grant_is_recovered_and_applied_once(vaults: &mut TwoVaults, id: &str) {
    let request = read_exchange(&vaults.path("request.slines")).unwrap();
    let case = vaults.source.load_source(id).unwrap();
    let preview = case.preview_request_now(&request).unwrap();
    let absent = vaults.path("absent").join("grant.slines");
    let result = decide_request(
        &mut vaults.source,
        id,
        preview,
        APPROVE,
        Some(Output::File(&absent)),
    )
    .unwrap();
    let ExportResult::Pending { operation_id, .. } = result else {
        panic!("Salida recuperable");
    };
    let grant_path = vaults.path("grant.slines");
    assert!(matches!(
        retry_export(
            &mut vaults.source,
            id,
            &operation_id,
            Some(Output::File(&grant_path))
        )
        .unwrap(),
        ExportResult::Written { .. }
    ));
    let grant = read_exchange(&grant_path).unwrap();
    assert_eq!(
        accept_grant(&mut vaults.viewer, id, &grant).unwrap(),
        ImportResult::Applied
    );
    assert_eq!(
        accept_grant(&mut vaults.viewer, id, &grant).unwrap(),
        ImportResult::AlreadyApplied
    );
    assert!(matches!(
        vaults.viewer.load_viewer(id).unwrap().visible_lines()[0],
        sealedlines_protocol::VisibleLine::Private { position: 1 }
    ));
    let second_path = vaults.path("grant-copy.slines");
    retry_export(
        &mut vaults.source,
        id,
        &operation_id,
        Some(Output::File(&second_path)),
    )
    .unwrap();
    assert_eq!(read_exchange(&second_path).unwrap(), grant);
}

#[test]
fn v05_v19_v20_real_files_two_vaults_retry_and_cancel() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let mut vaults = TwoVaults::create();
    let id = initial_is_committed_once(&mut vaults);
    let initial = read_exchange(&vaults.path("initial.slines")).unwrap();
    accept_initial(&mut vaults.viewer, &initial).unwrap();
    let request_path = vaults.path("request.slines");
    assert!(matches!(
        make_request(
            &mut vaults.viewer,
            &id,
            2,
            Some(Output::File(&request_path))
        )
        .unwrap(),
        ExportResult::Written { .. }
    ));
    let mut vaults = vaults.restart();
    grant_is_recovered_and_applied_once(&mut vaults, &id);
}

/// Borrador v2 del tramo de ejemplo.
fn padded_source() -> SourceCase {
    let mut session = ImportSession::parse(include_bytes!(
        "../../../../../examples/whatsapp/android.txt"
    ))
    .unwrap();
    let review = session.review_range(2, 4).unwrap();
    SourceCase::new_v2(
        session.accept(&review, Confirmations::ALL).unwrap(),
        "Destino ficticio".into(),
    )
    .unwrap()
}

/// Tras reiniciar, el expediente conserva versión y relleno: el relleno
/// pedido se descarta sin archivo y el mensaje real se concede.
fn padding_survives_and_only_the_message_is_granted(vaults: &mut TwoVaults, id: &str, first: u16) {
    let case = vaults.source.load_source(id).unwrap();
    assert_eq!(case.format_version(), 2);
    assert_eq!(case.first_position(), first);
    assert_eq!(case.receipt_positions(), 16);
    // El relleno pedido se descarta sin archivo; el mensaje real se concede.
    assert!(matches!(
        case.preview_request_now(&read_exchange(&vaults.path("filler.slines")).unwrap()),
        Err(Error::Filler)
    ));
    let preview = case
        .preview_request_now(&read_exchange(&vaults.path("request.slines")).unwrap())
        .unwrap();
    let grant_path = vaults.path("grant.slines");
    assert!(matches!(
        decide_request(
            &mut vaults.source,
            id,
            preview,
            APPROVE,
            Some(Output::File(&grant_path)),
        )
        .unwrap(),
        ExportResult::Written { .. }
    ));
    assert_eq!(
        accept_grant(&mut vaults.viewer, id, &read_exchange(&grant_path).unwrap()).unwrap(),
        ImportResult::Applied
    );
}

#[test]
fn v2_real_files_two_vaults_keep_the_padding_across_restarts() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let mut vaults = TwoVaults::create();
    let draft = padded_source();
    let first = draft.first_position();
    let filler = if first > 1 { 1 } else { 16 };
    let id = vaults.deliver(draft, &[first + 2]);
    let initial = read_exchange(&vaults.path("initial.slines")).unwrap();
    accept_initial(&mut vaults.viewer, &initial).unwrap();
    let request_path = vaults.path("request.slines");
    let filler_path = vaults.path("filler.slines");
    for (position, path) in [(first + 1, &request_path), (filler, &filler_path)] {
        assert!(matches!(
            make_request(&mut vaults.viewer, &id, position, Some(Output::File(path))).unwrap(),
            ExportResult::Written { .. }
        ));
    }
    let mut vaults = vaults.restart();
    padding_survives_and_only_the_message_is_granted(&mut vaults, &id, first);
    let viewer = vaults.viewer.load_viewer(&id).unwrap();
    assert_eq!(viewer.format_version(), 2);
    let lines = viewer.visible_lines();
    assert_eq!(lines.len(), 16);
    let shown: Vec<_> = lines
        .iter()
        .filter_map(|line| match line {
            sealedlines_protocol::VisibleLine::Revealed { position, .. } => Some(*position),
            sealedlines_protocol::VisibleLine::Private { .. } => None,
        })
        .collect();
    assert_eq!(shown, [first + 1, first + 2]);
}

#[test]
fn v14_v15_cancelled_request_cannot_be_reexported_or_answered() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let directory = directory();
    let mut origin =
        Vault::create(&directory.path().join("source.db"), Mode::Source, phrase()).unwrap();
    let mut viewer =
        Vault::create(&directory.path().join("viewer.db"), Mode::Viewer, phrase()).unwrap();
    let draft = source();
    let preview = draft.preview_initial_now(&[3]).unwrap();
    let initial = directory.path().join("initial.slines");
    commit_initial(
        &mut origin,
        draft,
        preview,
        Some(Output::File(&initial)),
        false,
    )
    .unwrap();
    let id = accept_initial(&mut viewer, &read_exchange(&initial).unwrap()).unwrap();
    let request_path = directory.path().join("request.slines");
    let result = make_request(&mut viewer, &id, 1, Some(Output::File(&request_path))).unwrap();
    let ExportResult::Written { operation_id, .. } = result else {
        panic!("Petición escrita");
    };
    let preview = origin
        .load_source(&id)
        .unwrap()
        .preview_request_now(&read_exchange(&request_path).unwrap())
        .unwrap();
    assert_eq!(
        decide_request(&mut origin, &id, preview, Decision::Deny, None).unwrap(),
        ExportResult::Denied
    );
    let mut case = viewer.load_viewer(&id).unwrap();
    case.cancel_request(1).unwrap();
    viewer.save_viewer(&case, None).unwrap();
    let copy = directory.path().join("copy.slines");
    assert!(retry_export(&mut viewer, &id, &operation_id, Some(Output::File(&copy))).is_err());
    assert!(!copy.exists());
    assert_eq!(
        std::fs::read_dir(directory.path())
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.path().extension().is_some_and(|e| e == "slines"))
            .count(),
        2
    );
}
