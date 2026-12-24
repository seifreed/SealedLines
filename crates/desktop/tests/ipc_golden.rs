//! Prueba dorada del contrato IPC, acciones: el JSON que la interfaz envía
//! (`Action`). Cualquier cambio de etiqueta, campo o valor por omisión rompe
//! esta prueba antes de llegar a la interfaz. Lo que la interfaz recibe está en
//! `ipc_golden_views.rs` y los conjuntos cerrados en `ipc_golden_sets.rs`.
//! Cada acción es además una entrada de `golden/actions.json`, la dorada
//! compartida con la que las pruebas de la interfaz comparan lo que su tipo
//! `Action` permite enviar (decisión 0030).
mod shared;

use sealedlines_desktop::{Action, DesktopMode, WipeScope, payload};

type Check = fn(&Action) -> bool;

/// Caso dorado de cada variante, por su nombre en `golden/actions.json`, que
/// la trae con todos sus campos, y la comprobación de que cada valor llega
/// al campo que le corresponde.
const ACTIONS: [(&str, Check); 39] = [
    ("status", |a| matches!(a, Action::Status {})),
    ("interact", |a| matches!(a, Action::Interact {})),
    ("home", |a| matches!(a, Action::Home {})),
    ("lock", |a| matches!(a, Action::Lock {})),
    (
        "select_mode",
        |a| matches!(a, Action::SelectMode(payload::SelectMode { mode }) if *mode == DesktopMode::Viewer),
    ),
    ("unlock", |a| {
        matches!(a, Action::Unlock(payload::Unlock { phrase, confirmation })
                if phrase.as_str() == "frase"
                    && confirmation.as_ref().map(|text| text.as_str()) == Some("otra"))
    }),
    ("list", |a| {
        matches!(a, Action::List(payload::List { page: 3 }))
    }),
    (
        "open_case",
        |a| matches!(a, Action::OpenCase(payload::OpenCase { id }) if id == "caso"),
    ),
    (
        "import",
        |a| matches!(a, Action::Import(payload::Import { filter }) if filter.as_str() == "Conversación"),
    ),
    (
        "review_page",
        |a| matches!(a, Action::ReviewPage(payload::ReviewPage { page: 2, query }) if query == "busca"),
    ),
    ("mark_barrier", |a| {
        matches!(a, Action::MarkBarrier(payload::MarkBarrier { record: 7 }))
    }),
    ("set_date_order", |a| {
        matches!(
            a,
            Action::SetDateOrder(payload::SetDateOrder { day_first: true })
        )
    }),
    ("prepare_range", |a| {
        matches!(
            a,
            Action::PrepareRange(payload::PrepareRange { start: 4, end: 9 })
        )
    }),
    ("accept_range", |a| {
        matches!(
            a,
            Action::AcceptRange(payload::AcceptRange {
                boundaries: true,
                participants: false,
                warnings: true
            })
        )
    }),
    ("preview_initial", |a| {
        matches!(a, Action::PreviewInitial(payload::PreviewInitial { label, slots })
                if label == "rótulo" && slots == &[1, 5])
    }),
    ("commit", |a| {
        matches!(a, Action::Commit(payload::Commit { preview_id, confirm_all: true, codes: true, file: Some(file) })
                if preview_id == "vista" && file.file() == "entrega.slines")
    }),
    (
        "choose_exchange",
        |a| matches!(a, Action::ChooseExchange(payload::ChooseExchange { filter }) if filter.as_str() == "Archivo"),
    ),
    ("codes_done", |a| matches!(a, Action::CodesDone {})),
    ("scan_start", |a| matches!(a, Action::ScanStart {})),
    (
        "scan_frame",
        |a| matches!(a, Action::ScanFrame(payload::ScanFrame { width: 64, height: 48, luma }) if luma == "AAEC"),
    ),
    ("scan_cancel", |a| matches!(a, Action::ScanCancel {})),
    (
        "accept_delivery",
        |a| matches!(a, Action::AcceptDelivery(payload::AcceptDelivery { preview_id }) if preview_id == "vista"),
    ),
    ("decide", |a| {
        matches!(a, Action::Decide(payload::Decide { preview_id, approve: true, confirm_all: false, codes: true, file: Some(file) })
                if preview_id == "vista" && file.file() == "ampliacion.slines")
    }),
    ("request", |a| {
        matches!(
            a,
            Action::Request(payload::Request {
                position: 12,
                codes: true,
                file: Some(file),
            }) if file.file() == "solicitud.slines"
        )
    }),
    (
        "compare",
        |a| matches!(a, Action::Compare(payload::Compare { id }) if id == "abc"),
    ),
    ("cancel_request", |a| {
        matches!(
            a,
            Action::CancelRequest(payload::CancelRequest { position: 3 })
        )
    }),
    ("reactivate_request", |a| {
        matches!(
            a,
            Action::ReactivateRequest(payload::ReactivateRequest { position: 4 })
        )
    }),
    (
        "retry",
        |a| matches!(a, Action::Retry(payload::Retry { operation }) if operation == "op"),
    ),
    ("delete", |a| {
        matches!(a, Action::Delete(payload::Delete { confirmed: true }))
    }),
    ("share_again", |a| matches!(a, Action::ShareAgain {})),
    ("discard", |a| matches!(a, Action::Discard {})),
    ("cancel_preview", |a| matches!(a, Action::CancelPreview {})),
    ("demo", |a| {
        matches!(a, Action::Demo(payload::Demo { label, other_label, texts })
                if label == "ejemplo" && other_label == "otro" && texts == &["uno", "dos", "tres"])
    }),
    ("demo_step", |a| {
        matches!(a, Action::DemoStep(payload::DemoStep { approve: false }))
    }),
    ("demo_check", |a| {
        matches!(
            a,
            Action::DemoCheck(payload::DemoCheck {
                different_receipt: true
            })
        )
    }),
    ("demo_recipient", |a| matches!(a, Action::DemoRecipient {})),
    (
        "panic",
        |a| matches!(a, Action::Panic(payload::Panic { scope, confirmed: true }) if *scope == WipeScope::Current),
    ),
    ("set_duress", |a| {
        matches!(a, Action::SetDuress(payload::SetDuress { current, phrase, confirmation })
                if current.as_str() == "a" && phrase.as_str() == "b" && confirmation.as_str() == "c")
    }),
    ("clear_duress", |a| matches!(a, Action::ClearDuress {})),
];

/// Entrada de `golden/actions.json` de cada acción. Sin comodín: una variante
/// nueva no compila hasta nombrar aquí su caso dorado, y las pruebas exigen
/// que ese caso exista en la dorada y en [`ACTIONS`].
fn golden_entry(action: &Action) -> &'static str {
    match action {
        Action::Status {} => "status",
        Action::Interact {} => "interact",
        Action::Home {} => "home",
        Action::Lock {} => "lock",
        Action::SelectMode(_) => "select_mode",
        Action::Unlock(_) => "unlock",
        Action::List(_) => "list",
        Action::OpenCase(_) => "open_case",
        Action::Import(_) => "import",
        Action::ReviewPage(_) => "review_page",
        Action::MarkBarrier(_) => "mark_barrier",
        Action::SetDateOrder(_) => "set_date_order",
        Action::PrepareRange(_) => "prepare_range",
        Action::AcceptRange(_) => "accept_range",
        Action::PreviewInitial(_) => "preview_initial",
        Action::Commit(_) => "commit",
        Action::ChooseExchange(_) => "choose_exchange",
        Action::CodesDone {} => "codes_done",
        Action::ScanStart {} => "scan_start",
        Action::ScanFrame(_) => "scan_frame",
        Action::ScanCancel {} => "scan_cancel",
        Action::AcceptDelivery(_) => "accept_delivery",
        Action::Decide(_) => "decide",
        Action::Request(_) => "request",
        Action::Compare(_) => "compare",
        Action::CancelRequest(_) => "cancel_request",
        Action::ReactivateRequest(_) => "reactivate_request",
        Action::Retry(_) => "retry",
        Action::Delete(_) => "delete",
        Action::ShareAgain {} => "share_again",
        Action::Discard {} => "discard",
        Action::CancelPreview {} => "cancel_preview",
        Action::Demo(_) => "demo",
        Action::DemoStep(_) => "demo_step",
        Action::DemoCheck(_) => "demo_check",
        Action::DemoRecipient {} => "demo_recipient",
        Action::Panic(_) => "panic",
        Action::SetDuress(_) => "set_duress",
        Action::ClearDuress {} => "clear_duress",
    }
}

/// JSON de la entrada `name` de la dorada compartida, tal como lo envía la
/// interfaz. Es la única copia: aquí no se repite.
fn golden(name: &str) -> String {
    let shared = shared::read(include_str!("golden/actions.json"));
    shared.entry(name).to_string()
}

fn parse(json: &str) -> Result<Action, serde_json::Error> {
    serde_json::from_str(json)
}

/// Cada acción es, por su nombre, una entrada de la dorada compartida, y la
/// dorada no trae ninguna que el núcleo no lea.
#[test]
fn ipc_golden_shared_actions_are_the_ones_read_here() {
    let shared = shared::read(include_str!("golden/actions.json"));
    let mut names = Vec::new();
    for (name, _) in ACTIONS {
        let entry = parse(&golden(name)).map(|action| golden_entry(&action));
        assert_eq!(entry.ok(), Some(name));
        names.push(name);
    }
    names.sort_unstable();
    assert_eq!(shared.names(), names);
}

#[test]
fn ipc_golden_every_action_reads_its_tag_and_fields() {
    let mut names = std::collections::BTreeSet::new();
    for (name, check) in ACTIONS {
        let json = golden(name);
        let action = parse(&json).unwrap_or_else(|_| panic!("{json}"));
        assert!(check(&action), "{json}");
        // La etiqueta de la acción es el nombre de su caso dorado.
        assert_eq!(action.name(), name);
        assert!(names.insert(action.name()), "{json}");
    }
    assert_eq!(names.len(), ACTIONS.len());
}

/// `codes` y `file` son los únicos campos con valor por omisión: sin ellos la
/// salida va a un archivo y el diálogo no propone ningún nombre.
#[test]
fn ipc_golden_action_without_codes_reads_codes_false() {
    assert!(matches!(
        parse(r#"{"type":"commit","preview_id":"x","confirm_all":false}"#).unwrap(),
        Action::Commit(payload::Commit {
            codes: false,
            file: None,
            ..
        })
    ));
    assert!(matches!(
        parse(r#"{"type":"decide","preview_id":"x","approve":false,"confirm_all":false}"#).unwrap(),
        Action::Decide(payload::Decide {
            codes: false,
            file: None,
            ..
        })
    ));
    assert!(matches!(
        parse(r#"{"type":"request","position":1}"#).unwrap(),
        Action::Request(payload::Request {
            codes: false,
            file: None,
            ..
        })
    ));
}

/// La confirmación de la frase admite `null` y también su ausencia.
#[test]
fn ipc_golden_unlock_without_confirmation_reads_none() {
    for json in [
        r#"{"type":"unlock","phrase":"x","confirmation":null}"#,
        r#"{"type":"unlock","phrase":"x"}"#,
    ] {
        assert!(matches!(
            parse(json).unwrap(),
            Action::Unlock(payload::Unlock {
                confirmation: None,
                ..
            })
        ));
    }
}

#[test]
fn ipc_golden_select_mode_reads_the_mode_by_its_spelling() {
    assert!(matches!(
        parse(r#"{"type":"select_mode","mode":"source"}"#).unwrap(),
        Action::SelectMode(payload::SelectMode { mode }) if mode == DesktopMode::Source
    ));
}

#[test]
fn ipc_golden_panic_reads_its_scope_and_confirmation() {
    assert!(matches!(
        parse(r#"{"type":"panic","scope":"all","confirmed":false}"#).unwrap(),
        Action::Panic(payload::Panic { scope, confirmed: false }) if scope == WipeScope::All
    ));
}

/// Ninguno de estos JSON es una acción.
fn assert_rejected(cases: &[&str]) {
    for json in cases {
        assert!(parse(json).is_err(), "{json}");
    }
}

/// Etiqueta desconocida, ausente o con otra grafía.
#[test]
fn ipc_golden_action_with_an_unknown_tag_is_rejected() {
    assert_rejected(&[
        r#"{"type":"desconocida"}"#,
        r#"{}"#,
        r#"{"type":"Status"}"#,
        r#"{"type":"selectMode","mode":"source"}"#,
    ]);
}

/// Campo desconocido, también en variantes sin campos.
#[test]
fn ipc_golden_action_with_a_foreign_field_is_rejected() {
    assert_rejected(&[
        r#"{"type":"status","extra":1}"#,
        r#"{"type":"list","page":0,"extra":1}"#,
    ]);
}

/// Campo obligatorio ausente o de otro tipo.
#[test]
fn ipc_golden_action_with_a_missing_or_mistyped_field_is_rejected() {
    assert_rejected(&[
        r#"{"type":"list"}"#,
        r#"{"type":"list","page":"0"}"#,
        r#"{"type":"list","page":-1}"#,
        r#"{"type":"request","position":65536}"#,
        r#"{"type":"commit","preview_id":"x"}"#,
    ]);
}

/// Caracteres que el contrato admite en el nombre del filtro de un diálogo.
/// Los catálogos de la interfaz se escriben contra esta cifra.
const LABEL_MAX_CHARS: usize = 64;

/// El nombre del filtro de un diálogo es una línea escrita y acotada: lo que
/// no lo sea no es una acción.
#[test]
fn ipc_golden_action_with_an_unusable_dialog_label_is_rejected() {
    let long = "x".repeat(LABEL_MAX_CHARS + 1);
    assert_rejected(&[
        r#"{"type":"import"}"#,
        r#"{"type":"import","filter":""}"#,
        r#"{"type":"import","filter":"   "}"#,
        r#"{"type":"choose_exchange","filter":"dos\nlíneas"}"#,
        &format!(r#"{{"type":"choose_exchange","filter":"{long}"}}"#),
    ]);
}

/// Un nombre de filtro justo en el límite, con letras de cualquier idioma.
#[test]
fn ipc_golden_dialog_label_at_its_limit_is_read() {
    let label = "ñ".repeat(LABEL_MAX_CHARS);
    let json = format!(r#"{{"type":"import","filter":"{label}"}}"#);
    assert!(matches!(
        parse(&json).unwrap(),
        Action::Import(payload::Import { filter }) if filter.as_str() == label
    ));
}

/// Valores cerrados con otra grafía.
#[test]
fn ipc_golden_action_with_a_closed_value_spelled_otherwise_is_rejected() {
    assert_rejected(&[
        r#"{"type":"select_mode","mode":"Source"}"#,
        r#"{"type":"panic","scope":"ALL","confirmed":true}"#,
    ]);
}

/// Ninguna acción admite un campo que no sea suyo, lleve o no datos.
#[test]
fn ipc_golden_every_action_rejects_an_unknown_field() {
    for (name, _) in ACTIONS {
        let json = golden(name);
        let body = json.strip_suffix('}').unwrap_or(&json);
        let extended = format!(r#"{body},"extra":1}}"#);
        assert!(parse(&extended).is_err(), "{extended}");
    }
}

/// Texto del rechazo de un JSON que no es una acción.
fn rejection(json: &str) -> String {
    parse(json)
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default()
}

// El rechazo dice qué sobra, qué falta o qué etiqueta no existe: quien
// depura la frontera no tiene que adivinarlo.

#[test]
fn ipc_golden_rejection_of_an_unknown_tag_names_it() {
    let unknown_tag = rejection(r#"{"type":"desconocida"}"#);
    assert!(
        unknown_tag.starts_with("unknown variant `desconocida`"),
        "{unknown_tag}"
    );
}

#[test]
fn ipc_golden_rejection_of_a_missing_tag_names_the_field() {
    let missing_tag = rejection(r#"{"page":0}"#);
    assert!(
        missing_tag.starts_with("missing field `type`"),
        "{missing_tag}"
    );
}

#[test]
fn ipc_golden_rejection_of_a_foreign_field_names_it() {
    let unknown_field = rejection(r#"{"type":"list","page":0,"extra":1}"#);
    assert!(
        unknown_field.starts_with("unknown field `extra`"),
        "{unknown_field}"
    );
}

#[test]
fn ipc_golden_rejection_of_a_foreign_field_in_a_bare_action_names_it() {
    let bare_unknown_field = rejection(r#"{"type":"status","extra":1}"#);
    assert!(
        bare_unknown_field.starts_with("unknown field `extra`"),
        "{bare_unknown_field}"
    );
}

#[test]
fn ipc_golden_rejection_of_a_missing_field_names_it() {
    let missing_field = rejection(r#"{"type":"list"}"#);
    assert!(
        missing_field.starts_with("missing field `page`"),
        "{missing_field}"
    );
}

#[test]
fn ipc_golden_rejection_of_a_mistyped_field_names_what_arrived() {
    let wrong_type = rejection(r#"{"type":"list","page":"0"}"#);
    assert!(
        wrong_type.starts_with("invalid type: string \"0\""),
        "{wrong_type}"
    );
}
