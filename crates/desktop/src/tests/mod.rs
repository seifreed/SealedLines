use super::view::private_lines;
use super::*;
use sealedlines_app::ports::Clock as _;
use sealedlines_app::{OperationId, Reservation};
use sealedlines_diagnostics::testing::{capture, capture_lines, named};
use sealedlines_diagnostics::{Config, Format};
use sealedlines_protocol::{
    Decision, FrozenLine, Operation, SourceCase,
    codes::{self, CodeError, Matrix},
    test_support::{Document, SystemTimed as _, read_document},
    transcript::{ImportError, ImportSession},
};
use sealedlines_store::{DiskFiles, SystemClock, VaultGate};
use serde_json::Value;
use std::collections::BTreeSet;
use std::{cell::RefCell, collections::VecDeque};
use std::{path::PathBuf, time::Duration};
use tracing::level_filters::LevelFilter;
use zeroize::Zeroizing;

mod actions;
mod diagnostics;
mod flows;
mod panic_duress;
mod ports;
mod projection;
mod qr;
mod refusals;

struct Dialog {
    open: RefCell<VecDeque<PathBuf>>,
    save: RefCell<VecDeque<PathBuf>>,
}
impl Dialogs for Dialog {
    fn open(&self, _: FileKind) -> Option<PathBuf> {
        self.open.borrow_mut().pop_front()
    }
    fn save(&self, _: &str) -> Option<PathBuf> {
        self.save.borrow_mut().pop_front()
    }
}
/// Frase de los almacenes que abre `unlock`.
const PHRASE: &str = "frase sintética de pruebas desktop";

/// Controlador sobre los adaptadores reales: SQLCipher, disco y reloj.
fn controller(root: PathBuf) -> Controller {
    Controller::new(Adapters {
        gate: Box::new(VaultGate::new(root)),
        files: Box::new(DiskFiles),
        clock: Box::new(SystemClock),
    })
}
/// Hora de pared del reloj real, como la lee el controlador.
fn wall_now() -> Duration {
    SystemClock.wall()
}
fn dialogs() -> Dialog {
    Dialog {
        open: RefCell::new(VecDeque::new()),
        save: RefCell::new(VecDeque::new()),
    }
}
fn run(c: &mut Controller, a: Action, d: &Dialog) -> View {
    let v = c.dispatch(a, d);
    assert!(v.error.is_none(), "{}", v.error.as_deref().unwrap_or(""));
    v
}
fn unlock(c: &mut Controller, mode: DesktopMode, d: &Dialog) {
    run(c, Action::SelectMode { mode }, d);
    run(
        c,
        Action::Unlock {
            phrase: "frase sintética de pruebas desktop".into(),
            confirmation: Some("frase sintética de pruebas desktop".into()),
        },
        d,
    );
}
fn preview_id(v: View) -> String {
    let Screen::Preview { preview } = v.screen else {
        panic!("Vista de consentimiento")
    };
    preview.id
}

/// Etiqueta serde y JSON mínimo de cada variante.
const ACTIONS: [(&str, &str); 38] = [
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
    ("import", r#"{"type":"import"}"#),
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
    ("choose_exchange", r#"{"type":"choose_exchange"}"#),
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
    ("demo", r#"{"type":"demo"}"#),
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
fn action_index(action: &Action) -> usize {
    match action {
        Action::Status {} => 0,
        Action::Interact {} => 1,
        Action::Home {} => 2,
        Action::Lock {} => 3,
        Action::SelectMode { .. } => 4,
        Action::Unlock { .. } => 5,
        Action::List { .. } => 6,
        Action::OpenCase { .. } => 7,
        Action::Import {} => 8,
        Action::ReviewPage { .. } => 9,
        Action::MarkBarrier { .. } => 10,
        Action::SetDateOrder { .. } => 11,
        Action::PrepareRange { .. } => 12,
        Action::AcceptRange { .. } => 13,
        Action::PreviewInitial { .. } => 14,
        Action::Commit { .. } => 15,
        Action::ChooseExchange {} => 16,
        Action::CodesDone {} => 17,
        Action::ScanStart {} => 18,
        Action::ScanFrame { .. } => 19,
        Action::ScanCancel {} => 20,
        Action::AcceptDelivery { .. } => 21,
        Action::Decide { .. } => 22,
        Action::Request { .. } => 23,
        Action::Compare { .. } => 24,
        Action::CancelRequest { .. } => 25,
        Action::ReactivateRequest { .. } => 26,
        Action::Retry { .. } => 27,
        Action::Delete { .. } => 28,
        Action::ShareAgain {} => 29,
        Action::Discard {} => 30,
        Action::Demo {} => 31,
        Action::DemoStep { .. } => 32,
        Action::DemoCheck { .. } => 33,
        Action::DemoRecipient {} => 34,
        Action::Panic { .. } => 35,
        Action::SetDuress { .. } => 36,
        Action::ClearDuress {} => 37,
    }
}

/// Ejecuta acciones de una en una, comprueba el contrato de cada operación
/// y acumula todos los eventos y los identificadores que salen en las vistas.
#[derive(Default)]
struct Recorder {
    events: Vec<Value>,
    correlations: Vec<String>,
    operations: BTreeSet<String>,
    ids: Vec<String>,
}
impl Recorder {
    fn act(&mut self, c: &mut Controller, action: Action, d: &Dialog) -> View {
        let name = action.name();
        let (view, events) = capture(|| c.dispatch(action, d));
        let completed = named(&events, "operation.completed");
        assert_eq!(completed.len(), 1, "{name}: un único cierre por acción");
        let done = completed[0];
        assert_eq!(done["operation"], name);
        let correlation = done["correlation_id"].as_str().unwrap().to_owned();
        assert_eq!(correlation.len(), 32, "{name}");
        assert!(correlation.bytes().all(|b| b.is_ascii_hexdigit()), "{name}");
        assert!(done["duration_ms"].is_u64(), "{name}");
        assert_eq!(
            done["outcome"],
            if view.error.is_some() { "error" } else { "ok" },
            "{name}"
        );
        assert_eq!(
            done["error_code"].is_string(),
            view.error.is_some(),
            "{name}"
        );
        for event in &events {
            assert_eq!(event["operation"], name, "{event}");
            assert_eq!(event["correlation_id"], correlation.as_str(), "{event}");
        }
        assert!(
            !self.correlations.contains(&correlation),
            "{name}: identificador repetido"
        );
        self.correlations.push(correlation);
        self.operations.insert(name.into());
        self.events.extend(events);
        self.collect_ids(&view);
        view
    }
    fn ok(&mut self, c: &mut Controller, action: Action, d: &Dialog) -> View {
        let view = self.act(c, action, d);
        assert!(
            view.error.is_none(),
            "{}",
            view.error.as_deref().unwrap_or("")
        );
        view
    }
    fn collect_ids(&mut self, view: &View) {
        match &view.screen {
            Screen::Cases { cases, .. } => self.ids.extend(cases.iter().map(|c| c.id.clone())),
            Screen::Case { case } => {
                self.ids.push(case.receipt_id.clone());
                self.ids
                    .extend(case.operations.iter().map(|(id, _)| id.clone()));
            }
            Screen::Preview { preview } => {
                self.ids.push(preview.id.clone());
                self.ids.push(preview.receipt_id.clone());
            }
            Screen::Demo { receipt_id, .. } => self.ids.push(receipt_id.clone()),
            _ => {}
        }
    }
}
fn case_of(view: View) -> CaseView {
    let Screen::Case { case } = view.screen else {
        panic!("Vista de expediente")
    };
    case
}
fn level<'a>(events: &'a [Value], name: &str) -> Vec<&'a str> {
    named(events, name)
        .iter()
        .map(|e| e["level"].as_str().unwrap())
        .collect()
}
/// Fuente con una entrega inicial y lector con una petición sobre el 02.
/// Devuelve el recibo y deja al lector desbloqueado con el expediente abierto.
fn exchange_until_request(
    c: &mut Controller,
    d: &Dialog,
    temp: &std::path::Path,
) -> (String, PathBuf) {
    unlock(c, DesktopMode::Source, d);
    c.drafting.import = Some(
        ImportSession::parse(include_bytes!("../../../../examples/whatsapp/android.txt")).unwrap(),
    );
    run(c, Action::PrepareRange { start: 2, end: 4 }, d);
    run(
        c,
        Action::AcceptRange {
            boundaries: true,
            participants: true,
            warnings: true,
        },
        d,
    );
    let ticket = preview_id(run(
        c,
        Action::PreviewInitial {
            label: "Redacción ficticia".into(),
            slots: vec![3],
        },
        d,
    ));
    let initial = temp.join("initial.slines");
    d.save.borrow_mut().push_back(initial.clone());
    let id = case_of(run(
        c,
        Action::Commit {
            preview_id: ticket,
            confirm_all: false,
            codes: false,
        },
        d,
    ))
    .receipt_id;
    unlock(c, DesktopMode::Viewer, d);
    d.open.borrow_mut().push_back(initial);
    let ticket = preview_id(run(c, Action::ChooseExchange {}, d));
    run(c, Action::AcceptDelivery { preview_id: ticket }, d);
    let request = temp.join("request.slines");
    d.save.borrow_mut().push_back(request.clone());
    run(
        c,
        Action::Request {
            position: 2,
            codes: false,
        },
        d,
    );
    (id, request)
}

/// Imagen de cámara sintética con el código de una trama.
fn frame_action(matrix: &Matrix) -> Action {
    use base64::{Engine, prelude::BASE64_STANDARD};
    let (width, height, luma) = sealedlines_protocol::test_support::render(matrix, 4, 24).unwrap();
    Action::ScanFrame {
        width,
        height,
        luma: BASE64_STANDARD.encode(luma),
    }
}
fn blank_frame() -> Action {
    use base64::{Engine, prelude::BASE64_STANDARD};
    Action::ScanFrame {
        width: 64,
        height: 64,
        luma: BASE64_STANDARD.encode([200u8; 64 * 64]),
    }
}
fn frames_of(view: View, expected: OperationKind) -> Vec<Matrix> {
    let Screen::Codes { kind, frames, .. } = view.screen else {
        panic!("Pantalla de códigos")
    };
    assert_eq!(kind, expected);
    frames
}
/// Enseña todas las tramas al lector, de la última a la primera.
fn scan_all(c: &mut Controller, d: &Dialog, frames: &[Matrix]) -> View {
    run(c, Action::ScanStart {}, d);
    let mut last = None;
    for (seen, matrix) in frames.iter().rev().enumerate() {
        let view = run(c, frame_action(matrix), d);
        if seen + 1 < frames.len() {
            assert!(matches!(view.screen, Screen::Scan { received, total }
                    if received == seen + 1 && total == frames.len()));
        }
        last = Some(view);
    }
    last.unwrap()
}
fn slines_in(directory: &std::path::Path) -> usize {
    std::fs::read_dir(directory)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|e| e == "slines"))
        .count()
}
