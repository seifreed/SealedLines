//! Lo que el vigilante decide en cada vuelta, sin ventana: la pérdida del
//! monitor de energía (auditoría 9, B2 y B3) y el recordatorio de estado.
use super::*;
use crate::session::tests::{store_is_open, unlocked};
use crate::test_support::scratch;
use sealedlines_diagnostics::testing::{capture, named};
use std::cell::Cell;

/// Lo que anotó el adaptador, sin lo que el núcleo y el almacén anotan al
/// cerrar.
#[cfg(any(target_os = "macos", target_os = "windows"))]
fn noted_by_the_adapter(events: &[serde_json::Value]) -> Vec<&serde_json::Value> {
    let adapter = |event: &&serde_json::Value| event["component"] == "sealedlines";
    events.iter().filter(adapter).collect()
}

/// Vueltas del vigilante sin monitor: lo que tarda una persona en confirmar
/// un borrado de pánico, de sobra.
#[cfg(any(target_os = "macos", target_os = "windows"))]
const LAPS: usize = 30;

/// Auditoría 9, B2: perder el monitor cierra el almacén, apaga el testigo y
/// avisa a la interfaz una sola vez, dure lo que dure la pérdida. Repetir el
/// aviso cada segundo cerraba los diálogos de la interfaz en cada vuelta.
#[cfg(any(target_os = "macos", target_os = "windows"))]
#[test]
fn losing_the_monitor_announces_the_lock_once_however_long_it_lasts() {
    let (_temp, root) = scratch();
    let shared = unlocked(&root);
    let announced = Cell::new(0);
    let ((), events) = capture(|| {
        // Como arranca el hilo: da el monitor por bueno hasta mirarlo.
        let mut reading = true;
        for _ in 0..LAPS {
            reading = guard_monitor(&shared, false, reading, || {
                announced.set(announced.get() + 1);
            });
            assert!(!reading);
        }
    });
    assert_eq!(announced.get(), 1);
    assert!(!store_is_open(&shared));
    assert!(!shared.monitor_is_ready());
    let lost = named(&events, "session.monitor_lost");
    assert_eq!(lost.len(), 1);
    assert_eq!(lost[0]["level"], "WARN");
    let revoked = named(&events, "session.revoked");
    assert_eq!(revoked.len(), 1);
    assert_eq!(revoked[0]["reason"], "monitor_lost");
    let noted = noted_by_the_adapter(&events).len();
    assert_eq!(noted, 2, "las vueltas siguientes no anotan nada");
    assert_eq!(named(&events, "vault.close").len(), 1);
}

/// Las vueltas siguientes a la pérdida siguen revocando, en silencio: lo
/// que quedara abierto se cierra sin aviso ni constancia nueva.
#[cfg(any(target_os = "macos", target_os = "windows"))]
#[test]
fn later_laps_without_a_monitor_revoke_in_silence() {
    let (_temp, root) = scratch();
    let shared = unlocked(&root);
    let (reading, events) = capture(|| {
        guard_monitor(&shared, false, false, || {
            unreachable!("la pérdida ya se anunció en su vuelta")
        })
    });
    assert!(!reading);
    assert!(!store_is_open(&shared));
    assert!(!shared.monitor_is_ready());
    assert_eq!(named(&events, "vault.close").len(), 1);
    assert!(noted_by_the_adapter(&events).is_empty(), "{events:?}");
}

/// Con el monitor leyendo el vigilante no toca nada. Si vuelve a leer tras
/// una pérdida tampoco enciende el testigo: eso solo lo hace el arranque.
#[cfg(any(target_os = "macos", target_os = "windows"))]
#[test]
fn monitor_that_reads_changes_nothing() {
    let (_temp, root) = scratch();
    let shared = unlocked(&root);
    let quiet = || unreachable!("no hay nada que anunciar");
    let (reading, events) = capture(|| guard_monitor(&shared, true, true, quiet));
    assert!(reading);
    assert!(store_is_open(&shared));
    assert!(shared.monitor_is_ready());
    assert!(events.is_empty(), "{events:?}");

    assert!(!guard_monitor(&shared, false, true, || {}));
    let quiet = || unreachable!("no hay nada que anunciar");
    assert!(guard_monitor(&shared, true, false, quiet));
    assert!(!shared.monitor_is_ready());
    assert!(!store_is_open(&shared));
}

/// Con el almacén abierto no se recuerda nada a la interfaz, y el resultado
/// del último aviso se conserva tal cual.
#[test]
fn open_store_is_not_announced_as_locked() {
    let (_temp, root) = scratch();
    let shared = unlocked(&root);
    for was_delivered in [true, false] {
        let delivered = announce_locked(&shared, was_delivered, || {
            unreachable!("el almacén está abierto")
        });
        assert_eq!(delivered, was_delivered);
    }
    assert!(store_is_open(&shared));
}

/// Con el almacén cerrado se pide refrescar el estado en cada vuelta. Si el
/// aviso no llega se anota el primer fallo de la racha, no uno por segundo.
#[test]
fn closed_store_is_announced_and_only_the_first_lost_notice_is_noted() {
    let (_temp, root) = scratch();
    let shared = unlocked(&root);
    shared.enforce_lock();
    let emitted = Cell::new(0);
    let emit = |arrives: bool| {
        emitted.set(emitted.get() + 1);
        arrives
    };
    let ((), events) = capture(|| {
        let mut delivered = true;
        for arrives in [true, false, false, false, true, false] {
            delivered = announce_locked(&shared, delivered, || emit(arrives));
            assert_eq!(delivered, arrives);
        }
    });
    assert_eq!(emitted.get(), 6);
    let failed = named(&events, "ipc.emit_failed");
    assert_eq!(failed.len(), 2, "una constancia por racha de fallos");
    assert_eq!(failed[0]["kind"], "vault-status");
    assert_eq!(events.len(), 2);
}
