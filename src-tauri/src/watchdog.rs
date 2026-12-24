//! Vigilante: el hilo que cada segundo comprueba que la vigilancia de
//! energía sigue leyendo y recuerda a la interfaz que el almacén está
//! cerrado. Qué hace en cada vuelta lo deciden funciones sin ventana
//! ([`guard_monitor`], [`announce_locked`]); el hilo solo las conecta.
#[cfg(any(target_os = "macos", target_os = "windows"))]
use crate::ipc::announce_lock;
use crate::ipc::emit_failed;
use crate::session::Shared;
#[cfg(any(target_os = "macos", target_os = "windows"))]
use crate::session::reason;
#[cfg(any(target_os = "macos", target_os = "windows"))]
use crate::{LOG_TARGET, lifecycle};
use sealedlines_desktop::UiEvent;
use std::{sync::Arc, time::Duration};
use tauri::Emitter;
#[cfg(any(target_os = "macos", target_os = "windows"))]
use tauri::Manager;

/// Cada cuánto se comprueba la vigilancia de sesión y se refresca el estado.
const WATCH_INTERVAL: Duration = Duration::from_secs(1);

/// Arranca el hilo del vigilante, que vive lo que el proceso.
pub(crate) fn spawn(handle: tauri::AppHandle, shared: Arc<Shared>) {
    std::thread::spawn(move || {
        // El bucle corre cada segundo: solo se registran los cambios de estado.
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        let mut reading = true;
        let mut status_delivered = true;
        loop {
            std::thread::sleep(WATCH_INTERVAL);
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            {
                reading = watch_power(&handle, &shared, reading);
            }
            status_delivered = announce_locked(&shared, status_delivered, || {
                handle.emit(UiEvent::VaultStatus.name(), ()).is_ok()
            });
        }
    });
}

/// Comprueba el monitor de energía y atiende los avisos que tenga
/// pendientes. Devuelve si el monitor lee, para la vuelta siguiente.
#[cfg(any(target_os = "macos", target_os = "windows"))]
fn watch_power(handle: &tauri::AppHandle, shared: &Shared, was_reading: bool) -> bool {
    let power = handle.state::<lifecycle::PowerWatch>();
    let reading = guard_monitor(shared, power.is_reading(), was_reading, || {
        announce_lock(handle);
    });
    // Lo que el monitor no haya entregado ya por su propio aviso.
    power.attend(handle, shared);
    reading
}

/// Mantiene la sesión cerrada mientras el monitor de energía no lea
/// (`reading`), y devuelve si lee.
///
/// La vuelta en la que se pierde (`was_reading`) apaga el testigo que el
/// núcleo consulta antes de abrir un almacén, revoca, lo anota y avisa a la
/// interfaz con `announce`: una vez. Las siguientes repiten la revocación en
/// silencio (nada debería quedar abierto, y comprobarlo no cuesta) y no
/// vuelven a avisar. El aviso vacía la pantalla y cierra los diálogos de la
/// interfaz; repetido cada segundo no dejaría confirmar un borrado de pánico
/// ni usar el ejemplo ficticio, que no necesitan ningún almacén. Sin testigo
/// no se abre ninguno, así que no queda nada nuevo que anunciar, y el estado
/// lo sigue refrescando [`announce_locked`].
///
/// Un monitor que volviera a leer no enciende el testigo: eso solo lo hace
/// el arranque, y hasta reiniciar la aplicación no se abre ningún almacén.
#[cfg(any(target_os = "macos", target_os = "windows"))]
fn guard_monitor(
    shared: &Shared,
    reading: bool,
    was_reading: bool,
    announce: impl FnOnce(),
) -> bool {
    if reading {
        return true;
    }
    shared.set_monitor_ready(false);
    if was_reading {
        tracing::warn!(target: LOG_TARGET, event_name = "session.monitor_lost",
            "Se perdió la vigilancia de sesión y energía"
        );
        shared.revoke_unannounced(reason::MONITOR_LOST);
        announce();
    } else {
        shared.enforce_lock();
    }
    false
}

/// Con el almacén cerrado y libre, pide a la interfaz que refresque el
/// estado con `emit`, que dice si el aviso llegó. Devuelve si el último
/// llegó, para anotar solo el primer fallo de una racha.
fn announce_locked(shared: &Shared, was_delivered: bool, emit: impl FnOnce() -> bool) -> bool {
    if !shared.settle_when_free() {
        return was_delivered;
    }
    let delivered = emit();
    if !delivered && was_delivered {
        emit_failed(UiEvent::VaultStatus.name());
    }
    delivered
}

#[cfg(test)]
mod tests;
