//! Lo que las pruebas miran del controlador sin pasar por la proyección.
//! Es el único sitio que lee su estado, y no lo escribe.
use super::Controller;
use sealedlines_app::{
    ports::{CaseIndex, SourceStore, ViewerStore},
    test_support::DemoFiles as _,
};

/// Hay un borrador en memoria.
pub(super) fn has_draft(controller: &Controller) -> bool {
    controller.drafting.draft().is_ok()
}
/// Hay un almacén abierto.
/// Queda una vista de consentimiento a la espera de decisión.
pub(super) fn holds_view(controller: &Controller) -> bool {
    controller.focus.ticket.is_shown()
}
pub(super) fn is_open(controller: &Controller) -> bool {
    controller.session.vault.is_some()
}
/// Hay un modo elegido.
pub(super) fn has_mode(controller: &Controller) -> bool {
    controller.session.mode.is_some()
}
/// El lector de códigos está abierto.
pub(super) fn is_scanning(controller: &Controller) -> bool {
    controller.scan.is_some()
}
/// El ejemplo ficticio está abierto.
pub(super) fn has_demo(controller: &Controller) -> bool {
    controller.demo.is_some()
}
/// Recibo del ejemplo ficticio abierto.
pub(super) fn demo_receipt(controller: &Controller) -> String {
    let demo = controller.demo.as_ref().unwrap();
    demo.viewer().receipt_id().to_owned()
}
/// Estado completo del lector ficticio.
pub(super) fn demo_snapshot(controller: &Controller) -> Vec<u8> {
    let demo = controller.demo.as_ref().unwrap();
    demo.viewer().snapshot().unwrap().to_vec()
}
/// Entregas que la fuente ficticia ha emitido.
pub(super) fn demo_deliveries(controller: &Controller) -> usize {
    controller.demo.as_ref().unwrap().files().len()
}
/// El índice del almacén abierto, para mirar lo guardado.
pub(super) fn store(controller: &mut Controller) -> &mut dyn CaseIndex {
    controller.session.vault.as_mut().unwrap().index_mut()
}
/// El almacén abierto de la fuente, para sembrarlo o mirar lo guardado.
pub(super) fn source_store(controller: &mut Controller) -> &mut dyn SourceStore {
    controller.session.vault.as_mut().unwrap().source().unwrap()
}
/// El almacén abierto del lector, para mirar lo guardado.
pub(super) fn viewer_store(controller: &mut Controller) -> &mut dyn ViewerStore {
    controller.session.vault.as_mut().unwrap().viewer().unwrap()
}
