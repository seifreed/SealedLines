//! Catálogo de acciones: la etiqueta y el JSON mínimo de cada variante.
use super::*;

/// Etiqueta serde y JSON mínimo de cada variante.
pub(super) const ACTIONS: [(&str, &str); 39] = [
    ("status", r#"{"type":"status"}"#),
    ("interact", r#"{"type":"interact"}"#),
    ("home", r#"{"type":"home"}"#),
    ("lock", r#"{"type":"lock"}"#),
    ("select_mode", r#"{"type":"select_mode","mode":"source"}"#),
    (
        "unlock",
        r#"{"type":"unlock","phrase":"x","confirmation":null}"#,
    ),
    ("list", r#"{"type":"list","page":0}"#),
    ("open_case", r#"{"type":"open_case","id":"x"}"#),
    ("import", r#"{"type":"import","filter":"Filtro"}"#),
    (
        "review_page",
        r#"{"type":"review_page","page":0,"query":""}"#,
    ),
    ("mark_barrier", r#"{"type":"mark_barrier","record":1}"#),
    (
        "set_date_order",
        r#"{"type":"set_date_order","day_first":true}"#,
    ),
    (
        "prepare_range",
        r#"{"type":"prepare_range","start":1,"end":2}"#,
    ),
    (
        "accept_range",
        r#"{"type":"accept_range","boundaries":true,"participants":true,"warnings":true}"#,
    ),
    (
        "preview_initial",
        r#"{"type":"preview_initial","label":"x","slots":[1]}"#,
    ),
    (
        "commit",
        r#"{"type":"commit","preview_id":"x","confirm_all":false}"#,
    ),
    (
        "choose_exchange",
        r#"{"type":"choose_exchange","filter":"Filtro"}"#,
    ),
    ("codes_done", r#"{"type":"codes_done"}"#),
    ("scan_start", r#"{"type":"scan_start"}"#),
    (
        "scan_frame",
        r#"{"type":"scan_frame","width":64,"height":64,"luma":""}"#,
    ),
    ("scan_cancel", r#"{"type":"scan_cancel"}"#),
    (
        "accept_delivery",
        r#"{"type":"accept_delivery","preview_id":"x"}"#,
    ),
    (
        "decide",
        r#"{"type":"decide","preview_id":"x","approve":true,"confirm_all":false}"#,
    ),
    ("request", r#"{"type":"request","position":1}"#),
    ("compare", r#"{"type":"compare","id":"x"}"#),
    (
        "cancel_request",
        r#"{"type":"cancel_request","position":1}"#,
    ),
    (
        "reactivate_request",
        r#"{"type":"reactivate_request","position":1}"#,
    ),
    ("retry", r#"{"type":"retry","operation":"x"}"#),
    ("delete", r#"{"type":"delete","confirmed":true}"#),
    ("share_again", r#"{"type":"share_again"}"#),
    ("discard", r#"{"type":"discard"}"#),
    ("cancel_preview", r#"{"type":"cancel_preview"}"#),
    (
        "demo",
        r#"{"type":"demo","label":"x","other_label":"y","texts":["a","b","c"]}"#,
    ),
    ("demo_step", r#"{"type":"demo_step","approve":true}"#),
    (
        "demo_check",
        r#"{"type":"demo_check","different_receipt":false}"#,
    ),
    ("demo_recipient", r#"{"type":"demo_recipient"}"#),
    (
        "panic",
        r#"{"type":"panic","scope":"all","confirmed":true}"#,
    ),
    (
        "set_duress",
        r#"{"type":"set_duress","current":"x","phrase":"y","confirmation":"y"}"#,
    ),
    ("clear_duress", r#"{"type":"clear_duress"}"#),
];
/// Posición de la variante en `ACTIONS`. Al añadir una acción, este `match`
/// deja de compilar hasta que se incorpora a la lista y a la prueba.
pub(super) fn action_index(action: &Action) -> usize {
    match action {
        Action::Status {} => 0,
        Action::Interact {} => 1,
        Action::Home {} => 2,
        Action::Lock {} => 3,
        Action::SelectMode(_) => 4,
        Action::Unlock(_) => 5,
        Action::List(_) => 6,
        Action::OpenCase(_) => 7,
        Action::Import(_) => 8,
        Action::ReviewPage(_) => 9,
        Action::MarkBarrier(_) => 10,
        Action::SetDateOrder(_) => 11,
        Action::PrepareRange(_) => 12,
        Action::AcceptRange(_) => 13,
        Action::PreviewInitial(_) => 14,
        Action::Commit(_) => 15,
        Action::ChooseExchange(_) => 16,
        Action::CodesDone {} => 17,
        Action::ScanStart {} => 18,
        Action::ScanFrame(_) => 19,
        Action::ScanCancel {} => 20,
        Action::AcceptDelivery(_) => 21,
        Action::Decide(_) => 22,
        Action::Request(_) => 23,
        Action::Compare(_) => 24,
        Action::CancelRequest(_) => 25,
        Action::ReactivateRequest(_) => 26,
        Action::Retry(_) => 27,
        Action::Delete(_) => 28,
        Action::ShareAgain {} => 29,
        Action::Discard {} => 30,
        Action::CancelPreview {} => 31,
        Action::Demo(_) => 32,
        Action::DemoStep(_) => 33,
        Action::DemoCheck(_) => 34,
        Action::DemoRecipient {} => 35,
        Action::Panic(_) => 36,
        Action::SetDuress(_) => 37,
        Action::ClearDuress {} => 38,
    }
}
