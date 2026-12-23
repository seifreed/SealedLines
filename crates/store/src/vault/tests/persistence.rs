//! Guardar y recuperar expedientes: reapertura, escrituras obsoletas y fallidas.
use super::*;
use sealedlines_protocol::{ImportResult, VisibleLine, verify_initial};
use std::path::PathBuf;

fn persistence_case() -> SourceCase {
    issue_v1(
        frozen(&[
            ("A", "PRIVADO_PERSISTENCIA"),
            ("A", "Contexto ficticio"),
            ("B", "Mensaje ficticio"),
        ]),
        "DESTINO_PRIVADO".into(),
    )
    .unwrap()
}

/// Los dos almacenes de un intercambio, en una misma carpeta privada.
struct TwoStores {
    _temp: tempfile::TempDir,
    source_path: PathBuf,
    viewer_path: PathBuf,
}

impl TwoStores {
    /// Crea los dos almacenes y los deja abiertos.
    fn create() -> (Self, Vault, Vault) {
        let temp = private_temp();
        let source_path = temp.path().join("source.db");
        let viewer_path = temp.path().join("viewer.db");
        let source_vault = Vault::create(&source_path, Mode::Source, phrase()).unwrap();
        let viewer_vault = Vault::create(&viewer_path, Mode::Viewer, phrase()).unwrap();
        let stores = Self {
            _temp: temp,
            source_path,
            viewer_path,
        };
        (stores, source_vault, viewer_vault)
    }
    /// Abre los dos almacenes, como en una sesión posterior.
    fn unlock(&self) -> (Vault, Vault) {
        (
            Vault::unlock(&self.source_path, Mode::Source, phrase()).unwrap(),
            Vault::unlock(&self.viewer_path, Mode::Viewer, phrase()).unwrap(),
        )
    }
}

/// Un intercambio en marcha, con sus expedientes aún en memoria: entrega
/// emitida y recibida, recibo cotejado y petición de la posición 2 hecha.
struct Exchange {
    source: SourceCase,
    viewer: ViewerCase,
    id: String,
    initial: Vec<u8>,
    request: Vec<u8>,
}

/// Empieza el intercambio y guarda cada paso en su almacén.
fn start_exchange(source_vault: &mut Vault, viewer_vault: &mut Vault) -> Exchange {
    let mut source = persistence_case();
    let initial = source
        .decide_now(source.preview_initial_now(&[3]).unwrap(), APPROVE)
        .unwrap()
        .unwrap();
    source_vault.save_source(&source, None).unwrap();
    let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap()).unwrap();
    viewer_vault.save_viewer(&viewer, None).unwrap();
    let id = viewer.receipt_id().to_owned();
    assert_eq!(viewer.compare_receipt(&id), Comparison::Matched);
    viewer_vault.save_viewer(&viewer, None).unwrap();
    let request = viewer.make_request(2).unwrap();
    viewer_vault.save_viewer(&viewer, None).unwrap();
    Exchange {
        source,
        viewer,
        id,
        initial,
        request,
    }
}

/// Lo que queda de la primera sesión una vez cerrados los dos almacenes.
struct FirstSession {
    stores: TwoStores,
    id: String,
    initial: Vec<u8>,
    request: Vec<u8>,
}

/// Primera sesión completa: el intercambio empezado, guardado y cerrado.
fn first_session() -> FirstSession {
    let (stores, mut source_vault, mut viewer_vault) = TwoStores::create();
    let Exchange {
        id,
        initial,
        request,
        ..
    } = start_exchange(&mut source_vault, &mut viewer_vault);
    source_vault.lock();
    viewer_vault.lock();
    FirstSession {
        stores,
        id,
        initial,
        request,
    }
}

/// Segunda sesión completa: la fuente concede la petición y el lector la
/// incorpora; todo guardado y cerrado. Devuelve la ampliación.
fn second_session(first: &FirstSession) -> Vec<u8> {
    let (mut source_vault, mut viewer_vault) = first.stores.unlock();
    let mut source = source_vault.load_source(&first.id).unwrap();
    let mut viewer = viewer_vault.load_viewer(&first.id).unwrap();
    let grant = source
        .decide_now(source.preview_request_now(&first.request).unwrap(), APPROVE)
        .unwrap()
        .unwrap();
    source_vault.save_source(&source, None).unwrap();
    viewer.incorporate(&grant).unwrap();
    viewer_vault.save_viewer(&viewer, None).unwrap();
    grant
}

/// V27: cada almacén deniega lo que es del otro modo.
#[test]
fn v27_source_vault_refuses_to_save_a_viewer_case() {
    let _serial = TEST_LOCK.lock();
    let (_stores, mut source_vault, mut viewer_vault) = TwoStores::create();
    let Exchange { viewer, .. } = start_exchange(&mut source_vault, &mut viewer_vault);
    assert!(matches!(
        source_vault.save_viewer(&viewer, None),
        Err(VaultError::Mode)
    ));
}

#[test]
fn v27_viewer_vault_refuses_to_save_a_source_case() {
    let _serial = TEST_LOCK.lock();
    let (_stores, mut source_vault, mut viewer_vault) = TwoStores::create();
    let Exchange { source, .. } = start_exchange(&mut source_vault, &mut viewer_vault);
    assert!(matches!(
        viewer_vault.save_source(&source, None),
        Err(VaultError::Mode)
    ));
}

/// V03: tras reiniciar permanece el estado de cotejo correcto.
#[test]
fn v03_reopened_viewer_case_keeps_its_matched_comparison() {
    let _serial = TEST_LOCK.lock();
    let first = first_session();
    let (_source_vault, viewer_vault) = first.stores.unlock();
    let viewer = viewer_vault.load_viewer(&first.id).unwrap();
    assert_eq!(viewer.comparison(), Comparison::Matched);
}

/// V19: el reintento conserva los bytes exactos.
#[test]
fn v19_reopened_source_case_exports_the_same_initial_bytes() {
    let _serial = TEST_LOCK.lock();
    let FirstSession {
        stores,
        id,
        initial,
        ..
    } = first_session();
    let (source_vault, _viewer_vault) = stores.unlock();
    let source = source_vault.load_source(&id).unwrap();
    assert_eq!(source.retry_export(None).unwrap(), initial);
}

#[test]
fn v05_reopened_viewer_case_repeats_the_same_request() {
    let _serial = TEST_LOCK.lock();
    let FirstSession {
        stores,
        id,
        request,
        ..
    } = first_session();
    let (_source_vault, viewer_vault) = stores.unlock();
    let mut viewer = viewer_vault.load_viewer(&id).unwrap();
    assert_eq!(viewer.make_request(2).unwrap(), request);
}

/// V05: el mismo recibo continúa tras reiniciar.
#[test]
fn v05_grant_decided_after_reopening_is_applied_by_the_reopened_viewer() {
    let _serial = TEST_LOCK.lock();
    let first = first_session();
    let request = &first.request;
    let (source_vault, viewer_vault) = first.stores.unlock();
    let mut source = source_vault.load_source(&first.id).unwrap();
    let mut viewer = viewer_vault.load_viewer(&first.id).unwrap();
    let grant = source
        .decide_now(source.preview_request_now(request).unwrap(), APPROVE)
        .unwrap()
        .unwrap();
    assert_eq!(viewer.incorporate(&grant), Ok(ImportResult::Applied));
}

/// V05: en una tercera sesión la ampliación ya aplicada sigue ahí.
#[test]
fn v05_applied_grant_is_still_there_in_a_third_session() {
    let _serial = TEST_LOCK.lock();
    let first = first_session();
    let grant = second_session(&first);
    let (grant, id) = (grant.as_slice(), first.id.as_str());
    let (_source_vault, viewer_vault) = first.stores.unlock();
    let mut viewer = viewer_vault.load_viewer(id).unwrap();
    assert_eq!(viewer.incorporate(grant), Ok(ImportResult::AlreadyApplied));
    assert!(matches!(
        viewer.visible_lines()[0],
        VisibleLine::Private { position: 1 }
    ));
    assert!(
        matches!(&viewer.visible_lines()[1],VisibleLine::Revealed {position:2,text,..} if text=="Contexto ficticio")
    );
    assert_eq!(viewer.receipt_id(), id);
}

/// V26: cada almacén borra lo suyo; la copia recibida continúa.
#[test]
fn v26_deleting_the_source_case_leaves_the_received_copy_in_the_viewer() {
    let _serial = TEST_LOCK.lock();
    let first = first_session();
    second_session(&first);
    let id = first.id.as_str();
    let (mut source_vault, viewer_vault) = first.stores.unlock();
    source_vault.delete_case_with(id, true).unwrap();
    assert!(source_vault.load_source(id).is_err());
    assert_eq!(viewer_vault.load_viewer(id).unwrap().receipt_id(), id);
}

/// V21: sin base en claro.
#[test]
fn v21_stores_after_a_whole_exchange_hold_no_plaintext_on_disk() {
    let _serial = TEST_LOCK.lock();
    let first = first_session();
    second_session(&first);
    for path in [&first.stores.source_path, &first.stores.viewer_path] {
        let bytes = std::fs::read(path).unwrap();
        for marker in [
            "PRIVADO_PERSISTENCIA",
            "DESTINO_PRIVADO",
            "Contexto ficticio",
        ] {
            assert!(!bytes.windows(marker.len()).any(|w| w == marker.as_bytes()));
        }
    }
}

#[test]
fn v19_stale_write_is_refused_and_keeps_the_stored_case() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let (mut vault, viewer) = viewer_vault(&temp.path().join("viewer.db"));
    let id = viewer.receipt_id();
    let mut first = vault.load_viewer(id).unwrap();
    let mut stale = vault.load_viewer(id).unwrap();
    first.make_request(1).unwrap();
    vault.save_viewer(&first, None).unwrap();
    assert_eq!(stale.compare_receipt(id), Comparison::Matched);
    assert!(matches!(
        vault.save_viewer(&stale, None),
        Err(VaultError::Write)
    ));
    assert_eq!(stored_comparison(&vault, id), Comparison::Pending);
}

#[test]
fn v20_failed_write_rolls_back_and_keeps_the_stored_case() {
    let _serial = TEST_LOCK.lock();
    let temp = private_temp();
    let (mut vault, viewer) = viewer_vault(&temp.path().join("viewer.db"));
    let id = viewer.receipt_id();
    let mut first = vault.load_viewer(id).unwrap();
    first.make_request(1).unwrap();
    vault.save_viewer(&first, None).unwrap();
    vault.connection.execute_batch("CREATE TRIGGER synthetic_write_failure BEFORE UPDATE ON cases BEGIN SELECT RAISE(FAIL,'synthetic'); END;").unwrap();
    assert_eq!(first.compare_receipt(id), Comparison::Matched);
    assert!(matches!(
        vault.save_viewer(&first, None),
        Err(VaultError::Write)
    ));
    assert_eq!(stored_comparison(&vault, id), Comparison::Pending);
}
