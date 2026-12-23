use super::*;
use crate::payload::*;
use sealedlines_app::{
    OperationId, Reservation,
    phrase::Phrase,
    test_support::{FakeClock, MemoryGate},
};
use sealedlines_diagnostics::testing::{capture, capture_lines, named};
use sealedlines_diagnostics::{Config, Format};
use sealedlines_protocol::{
    Decision, FrozenLine, Operation, SourceCase,
    codes::{self, CodeError, Matrix},
    test_support::{Document, SystemTimed as _, read_document},
    transcript::ImportError,
};
use sealedlines_store::{DiskFiles, VaultGate};
use serde_json::Value;
use std::collections::BTreeSet;
use std::{cell::RefCell, collections::VecDeque};
use std::{path::PathBuf, time::Duration};
use tracing::level_filters::LevelFilter;
use zeroize::Zeroizing;

/// Una frase tal como la lleva una acción.
fn secret(text: &str) -> Zeroizing<String> {
    Zeroizing::new(text.to_owned())
}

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

thread_local! {
    /// Reloj de la prueba en curso: cada prueba corre en su hilo y lo mueve
    /// con [`elapse`] en lugar de tocar el estado del controlador.
    static CLOCK: FakeClock = FakeClock::new();
}
/// Copia del reloj de la prueba; todas comparten la hora.
fn clock() -> FakeClock {
    CLOCK.with(Clone::clone)
}
/// Pasa el tiempo para el controlador de esta prueba.
fn elapse(time: Duration) {
    clock().advance(time);
}
/// Controlador sobre almacenes en memoria: lo que no necesita SQLCipher. Los
/// archivos que la persona elige siguen en el directorio temporal.
fn controller() -> Controller {
    Controller::new(Adapters {
        gate: Box::new(MemoryGate::default()),
        files: Box::new(DiskFiles),
        clock: Box::new(clock()),
    })
}
/// Controlador de las pruebas de integración: SQLCipher y disco reales bajo
/// `root`. El reloj sigue siendo el de la prueba.
fn disk_controller(root: PathBuf) -> Controller {
    Controller::new(Adapters {
        gate: Box::new(VaultGate::new(root)),
        files: Box::new(DiskFiles),
        clock: Box::new(clock()),
    })
}
fn dialogs() -> Dialog {
    Dialog {
        open: RefCell::new(VecDeque::new()),
        save: RefCell::new(VecDeque::new()),
    }
}
/// Accesorio común de una prueba: un controlador, sus diálogos y un
/// directorio temporal para los archivos que la persona elige o guarda.
struct Desk {
    controller: Controller,
    dialogs: Dialog,
    temp: tempfile::TempDir,
    /// Turno de las pruebas que abren almacenes en disco.
    _serial: Option<std::sync::MutexGuard<'static, ()>>,
}
impl Desk {
    /// Sobre almacenes en memoria.
    fn memory() -> Self {
        Self {
            controller: controller(),
            dialogs: dialogs(),
            temp: tempfile::tempdir().unwrap(),
            _serial: None,
        }
    }
    /// Prueba de integración: SQLCipher y disco reales.
    fn disk() -> Self {
        let serial = sealedlines_store::test_support::TEST_LOCK.lock();
        let temp = tempfile::tempdir().unwrap();
        Self {
            controller: disk_controller(temp.path().join("vaults")),
            dialogs: dialogs(),
            temp,
            _serial: Some(serial),
        }
    }
    /// En memoria, con el almacén de `mode` ya abierto.
    fn unlocked(mode: DesktopMode) -> Self {
        let mut desk = Self::memory();
        unlock(&mut desk.controller, mode, &desk.dialogs);
        desk
    }
    /// El controlador, los diálogos y el directorio de los archivos.
    fn parts(&mut self) -> (&mut Controller, &Dialog, &std::path::Path) {
        (&mut self.controller, &self.dialogs, self.temp.path())
    }
}
/// Importa una conversación como lo hace la persona: la elige en el diálogo.
/// `suffix` es la extensión, que decide la fuente.
fn import_file(controller: &mut Controller, dialogs: &Dialog, suffix: &str, bytes: &[u8]) -> View {
    let file = tempfile::Builder::new().suffix(suffix).tempfile().unwrap();
    std::fs::write(file.path(), bytes).unwrap();
    dialogs.open.borrow_mut().push_back(file.path().to_owned());
    run(controller, Action::Import {}, dialogs)
}
/// Deja como borrador un tramo de un solo participante con esos textos,
/// por el camino de la persona: importar, revisar el tramo y aceptarlo.
fn draft_of(controller: &mut Controller, dialogs: &Dialog, texts: &[&str]) -> View {
    let transcript: String = texts
        .iter()
        .map(|text| format!("21/12/26, 9:15 - Persona ficticia: {text}\n"))
        .collect();
    import_file(controller, dialogs, ".txt", transcript.as_bytes());
    let end = texts.len();
    run(
        controller,
        Action::PrepareRange(PrepareRange { start: 1, end }),
        dialogs,
    );
    run(
        controller,
        Action::AcceptRange(AcceptRange {
            boundaries: true,
            participants: true,
            warnings: true,
        }),
        dialogs,
    )
}
/// Lo que las pruebas miran del controlador sin pasar por la proyección.
/// Es el único sitio que lee su estado, y no lo escribe.
mod probe {
    use super::Controller;
    use sealedlines_app::ports::CaseStore;

    /// Hay un borrador en memoria.
    pub(super) fn has_draft(controller: &Controller) -> bool {
        controller.drafting.draft.is_some()
    }
    /// Hay un almacén abierto.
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
    /// El almacén abierto, para sembrarlo o mirar lo guardado.
    pub(super) fn store(controller: &mut Controller) -> &mut dyn CaseStore {
        controller.session.vault.as_deref_mut().unwrap()
    }
}
/// Ejecuta una acción que debe aceptarse y devuelve su proyección.
fn run(controller: &mut Controller, action: Action, dialogs: &Dialog) -> View {
    let view = controller.dispatch(action, dialogs);
    assert!(
        view.error.is_none(),
        "{}",
        view.error.as_deref().unwrap_or("")
    );
    view
}
/// Elige el modo y abre su almacén, creándolo si hace falta.
fn unlock(controller: &mut Controller, mode: DesktopMode, dialogs: &Dialog) {
    run(controller, Action::SelectMode(SelectMode { mode }), dialogs);
    run(
        controller,
        Action::Unlock(Unlock {
            phrase: secret(PHRASE),
            confirmation: Some(secret(PHRASE)),
        }),
        dialogs,
    );
}
/// Identificador de la vista de consentimiento que hay en pantalla.
fn preview_id(view: View) -> String {
    let Screen::Preview { preview } = view.screen else {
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
        Action::SelectMode(_) => 4,
        Action::Unlock(_) => 5,
        Action::List(_) => 6,
        Action::OpenCase(_) => 7,
        Action::Import {} => 8,
        Action::ReviewPage(_) => 9,
        Action::MarkBarrier(_) => 10,
        Action::SetDateOrder(_) => 11,
        Action::PrepareRange(_) => 12,
        Action::AcceptRange(_) => 13,
        Action::PreviewInitial(_) => 14,
        Action::Commit(_) => 15,
        Action::ChooseExchange {} => 16,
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
        Action::Demo {} => 31,
        Action::DemoStep(_) => 32,
        Action::DemoCheck(_) => 33,
        Action::DemoRecipient {} => 34,
        Action::Panic(_) => 35,
        Action::SetDuress(_) => 36,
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
    import_file(
        c,
        d,
        ".txt",
        include_bytes!("../../../../examples/whatsapp/android.txt"),
    );
    run(
        c,
        Action::PrepareRange(PrepareRange { start: 2, end: 4 }),
        d,
    );
    run(
        c,
        Action::AcceptRange(AcceptRange {
            boundaries: true,
            participants: true,
            warnings: true,
        }),
        d,
    );
    let ticket = preview_id(run(
        c,
        Action::PreviewInitial(PreviewInitial {
            label: "Redacción ficticia".into(),
            slots: vec![3],
        }),
        d,
    ));
    let initial = temp.join("initial.slines");
    d.save.borrow_mut().push_back(initial.clone());
    let id = case_of(run(
        c,
        Action::Commit(Commit {
            preview_id: ticket,
            confirm_all: false,
            codes: false,
        }),
        d,
    ))
    .receipt_id;
    unlock(c, DesktopMode::Viewer, d);
    d.open.borrow_mut().push_back(initial);
    let ticket = preview_id(run(c, Action::ChooseExchange {}, d));
    run(
        c,
        Action::AcceptDelivery(AcceptDelivery { preview_id: ticket }),
        d,
    );
    let request = temp.join("request.slines");
    d.save.borrow_mut().push_back(request.clone());
    run(
        c,
        Action::Request(Request {
            position: 2,
            codes: false,
        }),
        d,
    );
    (id, request)
}

/// Imagen de cámara sintética con el código de una trama.
fn frame_action(matrix: &Matrix) -> Action {
    use base64::{Engine, prelude::BASE64_STANDARD};
    let (width, height, luma) = sealedlines_protocol::test_support::render(matrix, 4, 24).unwrap();
    Action::ScanFrame(ScanFrame {
        width,
        height,
        luma: BASE64_STANDARD.encode(luma),
    })
}
fn blank_frame() -> Action {
    use base64::{Engine, prelude::BASE64_STANDARD};
    Action::ScanFrame(ScanFrame {
        width: 64,
        height: 64,
        luma: BASE64_STANDARD.encode([200u8; 64 * 64]),
    })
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
