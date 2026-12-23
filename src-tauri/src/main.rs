#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Adaptador de escritorio de SealedLines: compone el núcleo con la ventana.
//! Las decisiones son del núcleo; aquí solo se arranca y se conecta.
mod camera;
mod ipc;
mod lifecycle;
mod setup;

fn main() -> std::process::ExitCode {
    setup::run()
}
