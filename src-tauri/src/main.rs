#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Adaptador de escritorio de SealedLines: compone el núcleo con la ventana.
//! Las decisiones son del núcleo; aquí solo se arranca y se conecta.
mod camera;
mod ipc;
mod lifecycle;
mod session;
mod setup;
#[cfg(test)]
mod test_support;
mod watchdog;

/// Única ventana que puede hablar con el núcleo y recibir la cámara.
const MAIN_WINDOW: &str = "main";

/// Destino de los eventos de `setup`, `watchdog`, `session` e `ipc`. El campo `component` del
/// registro sale del último segmento del destino: estos eventos nacieron en
/// la raíz del adaptador y conservan `sealedlines` aunque cambien de módulo.
const LOG_TARGET: &str = "sealedlines";

fn main() -> std::process::ExitCode {
    setup::run()
}
