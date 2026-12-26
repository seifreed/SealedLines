//! La proyección decide: lo que una vista dice que se puede hacer, el núcleo
//! lo acepta; lo que dice que no, lo rechaza. Cada prueba lee el permiso de
//! la proyección y ejecuta después la acción real.
use super::*;
use crate::failure::Failure;
/// Ejecuta la acción y dice si el núcleo la aceptó.
fn accepted(desk: &mut Desk, action: Action) -> bool {
    desk.attempt(action).error.is_none()
}

/// Conversación sintética de `count` mensajes en el formato de Android.
fn transcript(count: usize) -> Vec<u8> {
    (0..count)
        .map(|index| {
            format!(
                "21/12/26, 9:{:02} - Iris: Mensaje ficticio {index}\n",
                index % 60
            )
        })
        .collect::<String>()
        .into_bytes()
}

mod demo;
mod exposure;
mod import;
mod limits;
mod requests;
mod roles;
mod words;
