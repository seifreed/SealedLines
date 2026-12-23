use crate::tests::compose::ByStoredText as _;
use crate::{
    tests::compose::{
        accept_grant, accept_initial, commit_initial, decide_request, make_request, read_bounded,
        read_exchange, read_transcript, retry_export,
    },
    vault::{Mode, Vault},
};
use sealedlines_app::ports::Cases as _;
use sealedlines_app::{AppError, ExportResult, Output, VaultError};
use sealedlines_protocol::{
    Decision, Error, ImportResult, SourceCase,
    test_support::SystemTimed as _,
    transcript::{Confirmations, ImportError, ImportSession},
};
use std::path::{Path, PathBuf};
use zeroize::Zeroizing;
/// Aprobar una vista que no deja todo el tramo a la vista.
const APPROVE: Decision = Decision::Approve { confirm_all: false };
fn phrase() -> Zeroizing<String> {
    Zeroizing::new("frase exclusiva del ensayo de archivos".into())
}
fn directory() -> tempfile::TempDir {
    let directory = tempfile::tempdir().unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(directory.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    directory
}
fn source() -> SourceCase {
    let mut session =
        ImportSession::parse(include_bytes!("../../../../examples/whatsapp/android.txt")).unwrap();
    let review = session.review_range(2, 4).unwrap();
    SourceCase::new(
        session.accept(&review, Confirmations::ALL).unwrap(),
        "Destino ficticio".into(),
    )
    .unwrap()
}
/// Almacén de la fuente y del lector en una misma carpeta privada.
struct TwoVaults {
    directory: tempfile::TempDir,
    source: Vault,
    viewer: Vault,
}
impl TwoVaults {
    fn create() -> Self {
        let directory = directory();
        let source = Vault::create(
            &directory.path().join("source.db"),
            Mode::Source,
            phrase(),
            phrase(),
        )
        .unwrap();
        let viewer = Vault::create(
            &directory.path().join("viewer.db"),
            Mode::Viewer,
            phrase(),
            phrase(),
        )
        .unwrap();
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
        Err(AppError::Vault(VaultError::Write))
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
    let mut session =
        ImportSession::parse(include_bytes!("../../../../examples/whatsapp/android.txt")).unwrap();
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
    let mut origin = Vault::create(
        &directory.path().join("source.db"),
        Mode::Source,
        phrase(),
        phrase(),
    )
    .unwrap();
    let mut viewer = Vault::create(
        &directory.path().join("viewer.db"),
        Mode::Viewer,
        phrase(),
        phrase(),
    )
    .unwrap();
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

#[test]
fn imp_input_single_descriptor_regular_files_and_limits() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let directory = directory();
    let path = directory.path().join("conversation.TXT");
    let original = include_bytes!("../../../../examples/whatsapp/ios.txt");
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
        include_bytes!("../../../../examples/telegram/result.json"),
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
// --- Registro de diagnóstico ---

use sealedlines_diagnostics::testing::{capture as capture_all, named};
use serde_json::Value;

/// Solo los eventos de este nivel (almacén, servicio y carpetas): otros
/// módulos del núcleo emiten los suyos y tienen sus propias pruebas.
fn capture<T>(run: impl FnOnce() -> T) -> (T, Vec<Value>) {
    let (result, mut events) = capture_all(run);
    events.retain(|e| matches!(e["component"].as_str(), Some("vault" | "app" | "privacy")));
    (result, events)
}

/// Todo evento lleva nombre y ninguno perdió un campo por no ser admitido.
fn assert_clean(events: &[Value]) {
    assert!(!events.is_empty());
    for event in events {
        assert!(
            event["event_name"].is_string(),
            "evento sin nombre: {event}"
        );
        assert!(!event.to_string().contains("[redacted]"), "{event}");
    }
}

/// Emisión cancelada: un único evento de detalle, sin avisos.
fn assert_cancelled_commit_logged(vault: &mut Vault) {
    let draft = source();
    let preview = draft.preview_initial_now(&[3]).unwrap();
    let (result, events) = capture(|| commit_initial(vault, draft, preview, None, false).unwrap());
    assert_eq!(result, ExportResult::Cancelled);
    assert_clean(&events);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["event_name"], "delivery.initial");
    assert_eq!(events[0]["result"], "cancelled");
}
/// Emisión escrita: reserva, escritura y resultado, con el tamaño del archivo.
fn assert_written_commit_logged(vault: &mut Vault, path: &Path) -> String {
    let draft = source();
    let preview = draft.preview_initial_now(&[3]).unwrap();
    let (result, events) =
        capture(|| commit_initial(vault, draft, preview, Some(Output::File(path)), false).unwrap());
    let ExportResult::Written { receipt_id: id, .. } = result else {
        panic!("Se debe crear la entrega");
    };
    assert_clean(&events);
    assert!(
        events
            .iter()
            .all(|e| e["level"] != "WARN" && e["level"] != "ERROR")
    );
    let size = std::fs::metadata(path).unwrap().len();
    let reserved = named(&events, "outbox.reserve");
    assert_eq!(reserved[0]["kind"], "initial");
    assert_eq!(reserved[0]["bytes"], size);
    let written = named(&events, "delivery.written");
    assert_eq!(written.len(), 1);
    assert_eq!(written[0]["level"], "INFO");
    assert_eq!(written[0]["bytes"], size);
    let resolved = named(&events, "delivery.initial");
    assert_eq!(resolved.len(), 1);
    assert_eq!(resolved[0]["level"], "DEBUG");
    assert_eq!(resolved[0]["result"], "written");
    id
}
/// El destino existe: no se sustituye y la salida queda pendiente.
fn assert_overwrite_refusal_logged(vault: &mut Vault, id: &str, path: &Path) {
    let (result, events) =
        capture(|| retry_export(vault, id, "initial", Some(Output::File(path))).unwrap());
    assert!(matches!(result, ExportResult::Pending { .. }));
    assert_clean(&events);
    let refused = named(&events, "file.overwrite_refused");
    assert_eq!(refused.len(), 1);
    assert_eq!(refused[0]["level"], "WARN");
    assert_eq!(refused[0]["step"], "persist");
    assert_eq!(refused[0]["error_type"], "AlreadyExists");
    assert!(named(&events, "delivery.pending").is_empty());
    assert_eq!(named(&events, "delivery.retry")[0]["result"], "pending");
    assert!(events.iter().all(|e| e["level"] != "ERROR"));
}
/// La carpeta de destino no existe: pendiente, con el paso y el tipo de error.
fn assert_missing_folder_logged(vault: &mut Vault, id: &str, absent: &Path) {
    let (result, events) =
        capture(|| retry_export(vault, id, "initial", Some(Output::File(absent))).unwrap());
    assert!(matches!(result, ExportResult::Pending { .. }));
    assert_clean(&events);
    let pending = named(&events, "delivery.pending");
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0]["level"], "WARN");
    assert_eq!(pending[0]["step"], "tempfile");
    assert_eq!(pending[0]["error_type"], "NotFound");
    assert!(named(&events, "file.overwrite_refused").is_empty());
    assert_eq!(named(&events, "delivery.retry")[0]["result"], "pending");
}
/// Operación inexistente: un aviso del almacén y ningún resultado.
fn assert_unknown_operation_logged(vault: &mut Vault, id: &str, absent: &Path) {
    let (result, events) =
        capture(|| retry_export(vault, id, "desconocida", Some(Output::File(absent))));
    assert_eq!(result, Err(AppError::Vault(VaultError::Open)));
    assert_clean(&events);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["event_name"], "outbox.not_found");
    assert_eq!(events[0]["level"], "WARN");
    for event in &events {
        assert!(!event.to_string().contains(id));
    }
}
#[test]
fn log_export_results_overwrite_refused_and_pending_carry_step_and_kind() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let directory = directory();
    let mut vault = Vault::create(
        &directory.path().join("source.db"),
        Mode::Source,
        phrase(),
        phrase(),
    )
    .unwrap();
    assert_cancelled_commit_logged(&mut vault);
    let path = directory.path().join("initial.slines");
    let id = assert_written_commit_logged(&mut vault, &path);
    assert_overwrite_refusal_logged(&mut vault, &id, &path);
    let absent = directory.path().join("absent").join("initial.slines");
    assert_missing_folder_logged(&mut vault, &id, &absent);
    assert_unknown_operation_logged(&mut vault, &id, &absent);
}

#[test]
fn log_read_rejections_carry_reason_kind_and_limit() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let directory = directory();
    let path = directory.path().join("conversation.TXT");
    std::fs::write(
        &path,
        include_bytes!("../../../../examples/whatsapp/ios.txt"),
    )
    .unwrap();
    let ((), events) = capture(|| {
        read_transcript(&path).unwrap();
    });
    let read: Vec<_> = named(&events, "file.read");
    assert_eq!(read.len(), 1);
    assert_eq!(read[0]["level"], "DEBUG");
    assert_eq!(read[0]["bytes"], std::fs::metadata(&path).unwrap().len());

    let ((), events) = capture(|| {
        assert!(read_exchange(directory.path()).is_err());
        assert!(read_bounded(&path, 3).is_err());
        assert!(read_exchange(&directory.path().join("ausente.slines")).is_err());
        assert!(read_transcript(&directory.path().join("conversation.zip")).is_err());
    });
    assert_clean(&events);
    let rejected = named(&events, "file.read_rejected");
    assert_eq!(rejected.len(), 4);
    assert_eq!(events.len(), 4);
    assert!(rejected.iter().all(|e| e["level"] == "WARN"));
    // Windows no deja abrir un directorio: el rechazo llega un paso antes.
    let directory_reason = if cfg!(windows) { "open" } else { "not_regular" };
    assert_eq!(rejected[0]["reason"], directory_reason);
    assert_eq!(rejected[0]["limit"], sealedlines_protocol::DELIVERY_LIMIT);
    assert_eq!(rejected[0]["error_code"], "APP_INPUT");
    assert_eq!(rejected[1]["reason"], "limit");
    assert_eq!(rejected[1]["limit"], 3);
    assert_eq!(rejected[1]["error_code"], "PROTO_LIMIT");
    assert_eq!(rejected[2]["reason"], "open");
    assert_eq!(rejected[2]["error_type"], "NotFound");
    assert_eq!(rejected[3]["reason"], "extension");
}

const LEAK_PHRASE: &str = "FRASE_CENTINELA_de_acceso_91";
const LEAK_WRONG: &str = "OTRA_FRASE_CENTINELA_err_92";
const LEAK_FOLDER: &str = "CARPETA_CENTINELA_";
const LEAK_FILE: &str = "ARCHIVO_CENTINELA";
const LEAK_TEXT: &str = "TEXTO_CENTINELA_PRIVADO";
const LEAK_LABEL: &str = "ETIQUETA_CENTINELA";
/// Eventos por los que la prueba de fugas debe pasar: éxitos, avisos y errores.
const LEAK_EVENTS: [&str; 35] = [
    "vault.create",
    "vault.open",
    "vault.close",
    "vault.migrate",
    "vault.save",
    "vault.key_rejected",
    "vault.lock_contention",
    "vault.open_rejected",
    "vault.create_rejected",
    "vault.mode_mismatch",
    "vault.stale_write",
    "vault.write_failed",
    "outbox.reserve",
    "outbox.read",
    "outbox.mark_written",
    "outbox.not_found",
    "outbox.list",
    "case.load",
    "case.list",
    "case.not_found",
    "case.delete",
    "case.delete_refused",
    "file.read",
    "file.read_rejected",
    "file.overwrite_refused",
    "privacy.directory_failed",
    "delivery.pending",
    "delivery.written",
    "delivery.initial",
    "delivery.decision",
    "delivery.accept_initial",
    "delivery.accept_grant",
    "delivery.rejected",
    "delivery.retry",
    "request.make",
];

fn leak_secret(text: &str) -> Zeroizing<String> {
    Zeroizing::new(String::from(text))
}
/// Carpeta y nombres de archivo con centinelas que no pueden salir en un registro.
struct LeakBench {
    directory: tempfile::TempDir,
}
/// Lo que el camino feliz deja para provocar después los fallos.
struct LeakExchange {
    id: String,
    request_id: String,
    grant_id: String,
    delivery: Vec<u8>,
    grant: Vec<u8>,
    request_path: PathBuf,
    grant_path: PathBuf,
}
impl LeakBench {
    fn new() -> Self {
        let directory = tempfile::Builder::new()
            .prefix(LEAK_FOLDER)
            .tempdir()
            .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(directory.path(), std::fs::Permissions::from_mode(0o700))
                .unwrap();
        }
        Self { directory }
    }
    fn file(&self, name: &str) -> PathBuf {
        self.directory.path().join(format!("{LEAK_FILE}_{name}"))
    }
    fn draft(&self) -> SourceCase {
        SourceCase::new(
            (1..=3)
                .map(|n| sealedlines_protocol::FrozenLine {
                    // El protocolo solo admite alias de una letra.
                    alias: if n == 2 { "B" } else { "A" }.into(),
                    text: format!("{LEAK_TEXT} número {n}"),
                })
                .collect(),
            LEAK_LABEL.into(),
        )
        .unwrap()
    }
    /// Todo lo que la prueba ejerce, entre dos almacenes. Devuelve los
    /// identificadores que tampoco pueden salir en el registro.
    fn exercise(&self) -> Vec<String> {
        let source_path = self.file("source.db");
        let viewer_path = self.file("viewer.db");
        let mut origin = Vault::create(
            &source_path,
            Mode::Source,
            leak_secret(LEAK_PHRASE),
            leak_secret(LEAK_PHRASE),
        )
        .unwrap();
        let mut viewer = Vault::create(
            &viewer_path,
            Mode::Viewer,
            leak_secret(LEAK_PHRASE),
            leak_secret(LEAK_PHRASE),
        )
        .unwrap();
        let exchange = self.happy_path(&mut origin, &mut viewer);
        self.failed_exports(&mut origin, &mut viewer, &exchange);
        self.failed_inputs(&mut viewer, &exchange.id);
        assert!(origin.delete_case_with(&exchange.id, false).is_err());
        assert!(Vault::unlock(&source_path, Mode::Source, leak_secret(LEAK_PHRASE)).is_err());
        origin.delete_case_with(&exchange.id, true).unwrap();
        origin.lock();
        viewer.lock();
        self.failed_openings(&source_path);
        Vault::unlock(&viewer_path, Mode::Viewer, leak_secret(LEAK_PHRASE))
            .unwrap()
            .lock();
        vec![exchange.id, exchange.request_id, exchange.grant_id]
    }
    /// Camino feliz completo entre los dos almacenes.
    fn happy_path(&self, origin: &mut Vault, viewer: &mut Vault) -> LeakExchange {
        let case = self.draft();
        let preview = case.preview_initial_now(&[3]).unwrap();
        let initial = self.file("initial.slines");
        let ExportResult::Written { receipt_id: id, .. } =
            commit_initial(origin, case, preview, Some(Output::File(&initial)), false).unwrap()
        else {
            panic!("Se debe crear la entrega");
        };
        let delivery = read_exchange(&initial).unwrap();
        assert_eq!(accept_initial(viewer, &delivery).unwrap(), id);
        assert_eq!(accept_initial(viewer, &delivery).unwrap(), id);
        let request_path = self.file("request.slines");
        let ExportResult::Written {
            operation_id: request_id,
            ..
        } = make_request(viewer, &id, 2, Some(Output::File(&request_path))).unwrap()
        else {
            panic!("Petición escrita");
        };
        let (grant_id, grant_path, grant) = self.granted(origin, viewer, &id, &request_path);
        assert_eq!(origin.list_cases(0).unwrap(), std::slice::from_ref(&id));
        assert_eq!(origin.operations(&id).unwrap().len(), 2);
        LeakExchange {
            id,
            request_id: request_id.as_str().to_owned(),
            grant_id,
            delivery,
            grant,
            request_path,
            grant_path,
        }
    }
    /// La fuente concede la petición —primero hacia una carpeta ausente— y el
    /// lector incorpora la ampliación.
    fn granted(
        &self,
        origin: &mut Vault,
        viewer: &mut Vault,
        id: &str,
        request_path: &Path,
    ) -> (String, PathBuf, Vec<u8>) {
        let request = read_exchange(request_path).unwrap();
        let preview = origin
            .load_source(id)
            .unwrap()
            .preview_request_now(&request)
            .unwrap();
        let ExportResult::Pending {
            operation_id: grant_id,
            ..
        } = decide_request(
            origin,
            id,
            preview,
            APPROVE,
            Some(Output::File(&self.file("absent").join("grant.slines"))),
        )
        .unwrap()
        else {
            panic!("Salida recuperable");
        };
        let grant_path = self.file("grant.slines");
        assert!(matches!(
            retry_export(origin, id, &grant_id, Some(Output::File(&grant_path))).unwrap(),
            ExportResult::Written { .. }
        ));
        let grant = read_exchange(&grant_path).unwrap();
        assert_eq!(
            accept_grant(viewer, id, &grant).unwrap(),
            ImportResult::Applied
        );
        assert_eq!(
            accept_grant(viewer, id, &grant).unwrap(),
            ImportResult::AlreadyApplied
        );
        (grant_id.as_str().to_owned(), grant_path, grant)
    }
    /// Caminos de fallo de las salidas y de las entregas.
    fn failed_exports(&self, origin: &mut Vault, viewer: &mut Vault, exchange: &LeakExchange) {
        let LeakExchange {
            id,
            grant_id,
            delivery,
            grant,
            request_path,
            grant_path,
            ..
        } = exchange;
        assert!(matches!(
            retry_export(origin, id, grant_id, Some(Output::File(grant_path))).unwrap(),
            ExportResult::Pending { .. }
        ));
        assert!(
            retry_export(
                origin,
                id,
                "OPERACION_CENTINELA",
                Some(Output::File(grant_path))
            )
            .is_err()
        );
        assert!(retry_export(origin, id, grant_id, None).is_ok());
        let duplicate = self.draft();
        let preview = duplicate.preview_initial_now(&[3]).unwrap();
        assert!(
            commit_initial(
                origin,
                duplicate,
                preview,
                Some(Output::File(&self.file("duplicate.slines"))),
                false
            )
            .is_err()
        );
        assert!(accept_grant(viewer, id, delivery).is_err());
        assert!(accept_grant(viewer, "RECIBO_CENTINELA", grant).is_err());
        assert!(accept_initial(origin, delivery).is_err());
        assert!(make_request(origin, id, 1, Some(Output::File(request_path))).is_err());
        assert!(origin.load_source("RECIBO_CENTINELA").is_err());
    }
    /// Escritura obsoleta y archivos de entrada que se rechazan.
    fn failed_inputs(&self, viewer: &mut Vault, id: &str) {
        let mut stale = viewer.load_viewer(id).unwrap();
        let mut current = viewer.load_viewer(id).unwrap();
        current.compare_receipt(id).unwrap();
        viewer.save_viewer(&current, None).unwrap();
        stale.make_request(1).unwrap();
        assert!(viewer.save_viewer(&stale, None).is_err());
        assert!(read_exchange(&self.file("ausente.slines")).is_err());
        assert!(read_exchange(self.directory.path()).is_err());
        assert!(read_transcript(&self.file("conversation.zip")).is_err());
        std::fs::write(
            self.file("conversation.txt"),
            format!("{LEAK_TEXT} sin formato"),
        )
        .unwrap();
        let _ = read_transcript(&self.file("conversation.txt"));
        assert!(read_bounded(&self.file("conversation.txt"), 3).is_err());
        assert!(
            crate::privacy::private_directory(&self.file("conversation.txt").join("sub")).is_err()
        );
    }
    /// Aperturas y creaciones que el almacén rechaza.
    fn failed_openings(&self, source_path: &Path) {
        let secret = leak_secret;
        assert!(Vault::unlock(source_path, Mode::Source, secret(LEAK_WRONG)).is_err());
        assert!(Vault::unlock(source_path, Mode::Viewer, secret(LEAK_PHRASE)).is_err());
        assert!(Vault::unlock(source_path, Mode::Source, secret("corta")).is_err());
        assert!(
            Vault::create(
                source_path,
                Mode::Source,
                secret(LEAK_PHRASE),
                secret(LEAK_PHRASE)
            )
            .is_err()
        );
        assert!(
            Vault::create(
                &self.file("otra.db"),
                Mode::Source,
                secret(LEAK_PHRASE),
                secret(LEAK_WRONG)
            )
            .is_err()
        );
        assert!(
            Vault::unlock(&self.file("ausente.db"), Mode::Source, secret(LEAK_PHRASE)).is_err()
        );
        std::fs::write(
            self.file("ajeno.db"),
            format!("{LEAK_TEXT} que no es un almacén"),
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(
                self.file("ajeno.db"),
                std::fs::Permissions::from_mode(0o600),
            )
            .unwrap();
        }
        assert!(Vault::unlock(&self.file("ajeno.db"), Mode::Source, secret(LEAK_PHRASE)).is_err());
    }
    /// Textos que ningún evento puede contener.
    fn forbidden(&self, identifiers: Vec<String>) -> Vec<String> {
        let folder = self.directory.path().to_string_lossy().into_owned();
        let folder_name = self
            .directory
            .path()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let mut forbidden: Vec<String> = [
            LEAK_PHRASE,
            LEAK_WRONG,
            "corta",
            LEAK_FOLDER,
            LEAK_FILE,
            LEAK_TEXT,
            LEAK_LABEL,
            "CENTINELA",
            ".slines",
            ".db",
            ".txt",
            ".zip",
        ]
        .map(String::from)
        .to_vec();
        forbidden.push(folder);
        forbidden.push(folder_name);
        if let Some(temporary) = std::env::temp_dir().to_str() {
            forbidden.push(temporary.trim_end_matches('/').to_owned());
        }
        forbidden.extend(identifiers);
        forbidden
    }
}

#[test]
fn log_never_leaks_paths_phrases_text_labels_or_identifiers() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let bench = LeakBench::new();
    let (identifiers, events) = capture_all(|| bench.exercise());
    assert_clean(&events);
    // La prueba no es vacía: ha pasado por éxitos, avisos y errores.
    for name in LEAK_EVENTS {
        assert!(!named(&events, name).is_empty(), "falta {name}");
    }
    let all: String = events.iter().map(|e| format!("{e}\n")).collect();
    for secret in &bench.forbidden(identifiers) {
        assert!(secret.len() >= 3, "centinela demasiado corto");
        assert!(!all.contains(secret.as_str()), "fuga de {secret:?}");
    }
}
