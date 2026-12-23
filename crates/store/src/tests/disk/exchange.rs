//! Intercambio completo con archivos y dos almacenes reales.
use super::vaults::TwoVaults;
use super::*;
use sealedlines_app::OperationId;

/// Entrega emitida y abierta por el lector, con la petición de la posición 2
/// en `request.slines`, y los dos almacenes reabiertos después.
fn requested_and_restarted() -> (TwoVaults, String) {
    let mut vaults = TwoVaults::create();
    let id = vaults.deliver(source(), &[3]);
    vaults.receive();
    let request_path = vaults.path("request.slines");
    make_request(
        &mut vaults.viewer,
        &id,
        2,
        Some(Output::File(&request_path)),
    )
    .unwrap();
    (vaults.restart(), id)
}

/// La fuente aprueba la petición hacia una carpeta que no existe: la
/// ampliación queda firmada y pendiente de escribir.
fn pending_grant(vaults: &mut TwoVaults, id: &str) -> OperationId {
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
    operation_id
}

/// La ampliación pendiente, recuperada en `grant.slines`. Devuelve la
/// operación y los bytes escritos.
fn recovered_grant(vaults: &mut TwoVaults, id: &str) -> (OperationId, Vec<u8>) {
    let operation_id = pending_grant(vaults, id);
    let grant_path = vaults.path("grant.slines");
    retry_export(
        &mut vaults.source,
        id,
        &operation_id,
        Some(Output::File(&grant_path)),
    )
    .unwrap();
    (operation_id, read_exchange(&grant_path).unwrap())
}

/// V19: antes del compromiso no hay salida.
#[test]
fn v19_cancelled_initial_leaves_no_case() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let mut vaults = TwoVaults::create();
    let draft = source();
    let preview = draft.preview_initial_now(&[3]).unwrap();
    assert_eq!(
        commit_initial(&mut vaults.source, draft, preview, None, false).unwrap(),
        ExportResult::Cancelled
    );
    assert!(vaults.source.list_cases(0).unwrap().is_empty());
}

/// V20: una emisión ya hecha no se duplica.
#[test]
fn v20_second_initial_for_a_label_in_use_is_refused_without_file_or_case() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let mut vaults = TwoVaults::create();
    vaults.deliver(source(), &[3]);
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
}

/// V20: el destino existe; no se sustituye y el error es recuperable.
#[test]
fn v20_retry_onto_the_written_initial_stays_pending_and_keeps_the_file() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let mut vaults = TwoVaults::create();
    let id = vaults.deliver(source(), &[3]);
    let initial_path = vaults.path("initial.slines");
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
}

#[test]
fn v05_request_for_a_received_delivery_is_written_to_its_file() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let mut vaults = TwoVaults::create();
    let id = vaults.deliver(source(), &[3]);
    vaults.receive();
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
}

/// V19: después del compromiso la operación es recuperable, también tras
/// reiniciar, sin volver a firmar.
#[test]
fn v19_grant_left_pending_is_written_on_retry_after_a_restart() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let (mut vaults, id) = requested_and_restarted();
    let id = id.as_str();
    let operation_id = pending_grant(&mut vaults, id);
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
}

/// V05: el lector incorpora la ampliación una sola vez y lo no concedido
/// permanece privado.
#[test]
fn v05_recovered_grant_is_applied_once_and_keeps_the_rest_private() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let (mut vaults, id) = requested_and_restarted();
    let id = id.as_str();
    let (_, grant) = recovered_grant(&mut vaults, id);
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
}

/// V19: el reintento conserva los bytes exactos.
#[test]
fn v19_written_grant_is_exported_again_with_the_same_bytes() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let (mut vaults, id) = requested_and_restarted();
    let id = id.as_str();
    let (operation_id, grant) = recovered_grant(&mut vaults, id);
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
