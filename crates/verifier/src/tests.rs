//! La sesión del proceso: lo que responden las funciones que enlazan las dos
//! plataformas y lo que queda de ella cuando una operación falla a medias.
use super::{Answers, INTERNAL, answered, compare, open_file, reset, scan_frame};
use std::{
    panic::resume_unwind,
    sync::{Mutex, MutexGuard, PoisonError},
};

const INITIAL: &[u8] = include_bytes!("../../../examples/interop/01-inicial.slines");
/// `receiptId` de `examples/interop/esperado.json`.
const RECEIPT_ID: &str = "456Dnf6bUWrnYAxSMNzXhS75-YneQ-iTTXvSJP_k1bQ";

/// La sesión es una por proceso: las pruebas que la usan van de una en una.
static PROCESS: Mutex<()> = Mutex::new(());

/// Turno sobre la sesión del proceso, que empieza vacía.
fn process() -> MutexGuard<'static, ()> {
    let turn = PROCESS.lock().unwrap_or_else(PoisonError::into_inner);
    reset();
    turn
}

/// Lo que respondería una sesión nueva al cotejo: no hay recibo comprobado.
fn unavailable() -> String {
    Answers::default().compare(RECEIPT_ID)
}

/// La sesión del proceso recuerda el recibo entre llamadas, y `reset` lo
/// olvida.
#[test]
fn process_session_keeps_the_receipt_until_reset() {
    let _turn = process();
    assert_eq!(compare(RECEIPT_ID), unavailable());
    assert_eq!(open_file(INITIAL), Answers::default().open_file(INITIAL));
    let matched = compare(RECEIPT_ID);
    assert_ne!(matched, unavailable());
    assert_eq!(compare(RECEIPT_ID), matched);
    reset();
    assert_eq!(compare(RECEIPT_ID), unavailable());
}

/// Auditoría 9, menor 3: una operación que falla a medias responde con el
/// rechazo interno y deja la sesión olvidada, en las dos plataformas. El
/// fallo no sale como pánico ni deja el candado envenenado.
#[test]
fn failed_operation_forgets_the_session() {
    let _turn = process();
    open_file(INITIAL);
    assert_ne!(compare(RECEIPT_ID), unavailable());
    // Sin mensaje: el fallo solo sirve para interrumpir la operación.
    let answer = answered(|_| resume_unwind(Box::new(())));
    assert_eq!(answer, INTERNAL);
    assert!(!super::CURRENT.is_poisoned());
    assert_eq!(compare(RECEIPT_ID), unavailable());
    // La sesión siguiente funciona como una nueva.
    assert_eq!(open_file(INITIAL), Answers::default().open_file(INITIAL));
    assert_ne!(compare(RECEIPT_ID), unavailable());
}

/// Lo que la interfaz recibe de una imagen sin códigos, tal como está en
/// su contrato.
const IDLE: &str =
    include_str!("../../../mobile/android/app/src/test/resources/contract/scan-idle.json");

/// Una imagen de la cámara se contesta con el JSON del contrato, también
/// por la sesión del proceso.
#[test]
fn camera_image_is_answered_with_the_contract_json() {
    let _turn = process();
    let blank = [235_u8; 64 * 64];
    assert_eq!(
        Answers::default().scan_frame(64, 64, &blank),
        IDLE.trim_end()
    );
    assert_eq!(scan_frame(64, 64, &blank), IDLE.trim_end());
}
