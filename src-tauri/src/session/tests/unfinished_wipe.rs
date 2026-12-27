//! Auditoría 10, B2: una revocación que coincide con una acción cierra el
//! almacén, pero no borra lo que le pasó a la acción. Un borrado de pánico
//! que no se completó sale con su fallo aunque la sesión se revoque mientras
//! sobrescribe archivos, y el núcleo lo sigue diciendo en cada consulta por
//! si la interfaz descartó esa respuesta.
use super::first_half::trapped;
use super::*;
use crate::test_support::scratch;
use sealedlines_desktop::{Notice, Refusal};

/// El borrado de pánico de los dos almacenes, confirmado.
fn wipe_everything() -> Action {
    action(r#"{"type":"panic","scope":"all","confirmed":true}"#)
}

/// Otra sesión, ajena a la que se prueba, con el almacén del lector abierto
/// bajo `root`: mientras viva, ningún borrado que lo incluya puede terminar.
fn viewer_held_open(root: &Path) -> Shared {
    let other = shared_over(root.to_owned());
    run_action(&other, action(r#"{"type":"select_mode","mode":"viewer"}"#)).unwrap();
    assert!(!run_action(&other, unlock_action()).unwrap().locked);
    other
}

/// La reproducción del informe: el borrado no puede terminar porque otra
/// sesión tiene el lector, y la revocación llega con el controlador tomado.
/// La respuesta es la pantalla de inicio con el fallo y con el aviso.
#[test]
fn failed_wipe_racing_a_revocation_still_says_it_failed() {
    let (_temp, root) = scratch();
    let (shared, trap) = trapped(root.clone());
    let other = viewer_held_open(&root);
    trap.armed.store(true, Ordering::SeqCst);
    let view = run_action(&shared, wipe_everything()).unwrap();
    assert_eq!(*trap.found.lock().unwrap(), [RevokeLock::Busy]);
    assert!(view.locked);
    assert!(matches!(view.screen, Screen::Home {}));
    assert_eq!(view.error, Some(Refusal::VaultBusy));
    assert_eq!(view.error_code, Some("VAULT_LOCKED"));
    assert_eq!(view.notice, Some(Notice::WipeUnfinished));
    assert!(root.join("viewer.db").exists());
    assert!(!store_is_open(&shared));
    drop(other);
}

/// La interfaz descarta la respuesta en curso cuando el núcleo avisa de un
/// bloqueo: lo siguiente que recibe es una consulta de estado, y también lo
/// dice. El vigilante, que pone al día la sesión cada segundo, no lo retira.
#[test]
fn failed_wipe_is_still_said_by_the_next_status_poll() {
    let (_temp, root) = scratch();
    let (shared, trap) = trapped(root.clone());
    let other = viewer_held_open(&root);
    trap.armed.store(true, Ordering::SeqCst);
    run_action(&shared, wipe_everything()).unwrap();
    assert_eq!(*trap.found.lock().unwrap(), [RevokeLock::Busy]);
    assert!(shared.settle_when_free());
    for _ in 0..3 {
        let status = run_action(&shared, action(r#"{"type":"status"}"#)).unwrap();
        assert_eq!(status.notice, Some(Notice::WipeUnfinished));
        assert!(status.locked && status.error.is_none());
    }
    drop(other);
}

/// Repetido cuando ya puede terminar, el borrado se completa y el aviso se
/// retira.
#[test]
fn failed_wipe_repeated_until_it_finishes_withdraws_the_notice() {
    let (_temp, root) = scratch();
    let (shared, trap) = trapped(root.clone());
    let other = viewer_held_open(&root);
    trap.armed.store(true, Ordering::SeqCst);
    run_action(&shared, wipe_everything()).unwrap();
    assert_eq!(*trap.found.lock().unwrap(), [RevokeLock::Busy]);
    drop(other);
    let view = run_action(&shared, wipe_everything()).unwrap();
    assert!(view.error.is_none());
    assert_eq!(view.notice, None);
    assert!(!root.exists());
}

/// Lo mismo vale para cualquier acción: el desbloqueo con una frase que no
/// es la del almacén sale con su fallo aunque coincida con una revocación.
#[test]
fn refused_unlock_racing_a_revocation_keeps_its_refusal() {
    let (_temp, root) = scratch();
    let (shared, trap) = trapped(root);
    assert!(
        run_action(&shared, action(r#"{"type":"lock"}"#))
            .unwrap()
            .locked
    );
    let wrong =
        r#"{"type":"unlock","phrase":"otra frase sintética que no abre","confirmation":null}"#;
    trap.armed.store(true, Ordering::SeqCst);
    let view = run_action(&shared, action(wrong)).unwrap();
    assert_eq!(*trap.found.lock().unwrap(), [RevokeLock::Busy]);
    assert!(view.locked);
    assert_eq!(
        (view.error, view.error_code),
        (Some(Refusal::VaultUnopenable), Some("VAULT_OPEN"))
    );
    assert!(!store_is_open(&shared));
}

/// Sin fallo que conservar, la revocación deja la vista bloqueada y limpia.
#[test]
fn accepted_action_racing_a_revocation_reports_no_failure() {
    let (_temp, root) = scratch();
    let (shared, trap) = trapped(root);
    trap.armed.store(true, Ordering::SeqCst);
    let view = run_action(&shared, action(r#"{"type":"list","page":0}"#)).unwrap();
    assert_eq!(*trap.found.lock().unwrap(), [RevokeLock::Busy]);
    assert!(view.locked);
    assert_eq!(view.notice, Some(Notice::Locked));
    assert!(!store_is_open(&shared));
}
