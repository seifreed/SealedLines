use super::*;
use crate::payload::*;
use sealedlines_app::{
    OperationId, Reservation,
    phrase::Phrase,
    ports::{ExchangeFiles, StoreGate},
    test_support::{FakeClock, MemoryGate},
};
use sealedlines_diagnostics::testing::{capture, capture_lines, named};
use sealedlines_diagnostics::{Config, Format};
use sealedlines_protocol::{
    Decision, FrozenLine, Operation, SourceCase,
    codes::{self, Matrix},
    test_support::{Document, FormatVersion as _, SystemTimed as _, issue_v1, read_document},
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
mod format;
mod messages;
mod panic_duress;
mod ports;
mod projection;
mod qr;
mod refusals;
mod stage;

/// Carpeta de los almacenes en disco dentro del directorio temporal.
const VAULTS: &str = "vaults";

/// Diálogos de archivo: devuelven, en orden, lo que la prueba dejó elegido;
/// sin nada pendiente, la persona cancela.
#[derive(Default)]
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
/// Controlador sobre los adaptadores dados; el reloj es el de la prueba.
fn controller_over(
    gate: Box<dyn StoreGate + Send>,
    files: Box<dyn ExchangeFiles + Send>,
) -> Controller {
    Controller::new(Adapters {
        gate,
        files,
        clock: Box::new(clock()),
    })
}
/// Controlador de las pruebas de integración: SQLCipher y disco reales bajo
/// `root`.
fn disk_controller(root: PathBuf) -> Controller {
    controller_over(Box::new(VaultGate::new(root)), Box::new(DiskFiles))
}
/// Accesorio común de una prueba: un controlador, los diálogos que la
/// persona atendería y un directorio temporal para los archivos que elige o
/// guarda.
struct Desk {
    controller: Controller,
    dialogs: Dialog,
    temp: tempfile::TempDir,
    /// Nombre de la carpeta de los almacenes en disco, dentro de `temp`.
    vaults: &'static str,
    /// Turno de las pruebas que abren almacenes en disco.
    _serial: Option<std::sync::MutexGuard<'static, ()>>,
}
impl Desk {
    /// Sobre almacenes en memoria: lo que no necesita SQLCipher. Los
    /// archivos que la persona elige siguen en el directorio temporal.
    fn memory() -> Self {
        Self::over(Box::new(MemoryGate::default()))
    }
    /// Sobre una puerta de almacenes ya preparada por la prueba.
    fn over(gate: Box<dyn StoreGate + Send>) -> Self {
        Self::with(gate, Box::new(DiskFiles))
    }
    /// Sobre la puerta y los archivos que elija la prueba.
    fn with(gate: Box<dyn StoreGate + Send>, files: Box<dyn ExchangeFiles + Send>) -> Self {
        Self {
            controller: controller_over(gate, files),
            dialogs: Dialog::default(),
            temp: tempfile::tempdir().unwrap(),
            vaults: VAULTS,
            _serial: None,
        }
    }
    /// Prueba de integración: SQLCipher y disco reales, en `vaults` dentro
    /// del directorio temporal.
    fn disk() -> Self {
        Self::disk_in(VAULTS)
    }
    /// Como [`Desk::disk`], con otro nombre para la carpeta de los almacenes.
    fn disk_in(vaults: &'static str) -> Self {
        let serial = sealedlines_store::test_support::TEST_LOCK.lock();
        let temp = tempfile::tempdir().unwrap();
        Self {
            controller: disk_controller(temp.path().join(vaults)),
            dialogs: Dialog::default(),
            temp,
            vaults,
            _serial: Some(serial),
        }
    }
    /// Otra instalación en disco, con su propia carpeta, mientras esta
    /// prueba conserva el turno de las que abren almacenes.
    fn another_install(&self) -> Self {
        assert!(
            self._serial.is_some(),
            "la primera instalación guarda el turno"
        );
        let temp = tempfile::tempdir().unwrap();
        Self {
            controller: disk_controller(temp.path().join(VAULTS)),
            dialogs: Dialog::default(),
            temp,
            vaults: VAULTS,
            _serial: None,
        }
    }
    /// En memoria, con el almacén de `mode` ya abierto.
    fn unlocked(mode: DesktopMode) -> Self {
        let mut desk = Self::memory();
        desk.unlock(mode);
        desk
    }
    /// Carpeta de los almacenes de [`Desk::disk`].
    fn vaults(&self) -> PathBuf {
        self.file(self.vaults)
    }
    /// Ruta de un archivo del directorio temporal.
    fn file(&self, name: &str) -> PathBuf {
        self.temp.path().join(name)
    }
    /// Escribe un archivo en el directorio temporal y devuelve su ruta.
    fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.file(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }
    /// El próximo diálogo de abrir devolverá este archivo.
    fn offer(&self, path: PathBuf) {
        self.dialogs.open.borrow_mut().push_back(path);
    }
    /// El próximo diálogo de guardar devolverá esta ruta.
    fn save_to(&self, path: PathBuf) {
        self.dialogs.save.borrow_mut().push_back(path);
    }
    /// Ejecuta una acción y devuelve su proyección, se acepte o no.
    fn attempt(&mut self, action: Action) -> View {
        self.controller.dispatch(action, &self.dialogs)
    }
    /// Ejecuta una acción que debe aceptarse y devuelve su proyección.
    fn run(&mut self, action: Action) -> View {
        let view = self.attempt(action);
        assert_eq!(view.error, None);
        view
    }
    /// Elige el modo y abre su almacén, creándolo si hace falta.
    fn unlock(&mut self, mode: DesktopMode) {
        self.run(Action::SelectMode(SelectMode { mode }));
        self.run(Action::Unlock(Unlock {
            phrase: secret(PHRASE),
            confirmation: Some(secret(PHRASE)),
        }));
    }
    /// Importa una conversación como lo hace la persona: la elige en el
    /// diálogo. `suffix` es la extensión, que decide la fuente.
    fn import(&mut self, suffix: &str, bytes: &[u8]) -> View {
        self.offer(self.write(&format!("conversacion{suffix}"), bytes));
        self.run(Action::Import {})
    }
    /// Deja como borrador un tramo de un solo participante con esos textos,
    /// por el camino de la persona: importar, revisar el tramo y aceptarlo.
    fn draft_of(&mut self, texts: &[&str]) -> View {
        let transcript: String = texts
            .iter()
            .map(|text| format!("21/12/26, 9:15 - Persona ficticia: {text}\n"))
            .collect();
        self.import(".txt", transcript.as_bytes());
        self.run(Action::PrepareRange(PrepareRange {
            start: 1,
            end: texts.len(),
        }));
        self.run(Action::AcceptRange(AcceptRange {
            boundaries: true,
            participants: true,
            warnings: true,
        }))
    }
}
/// Lo que las pruebas miran del controlador sin pasar por la proyección.
/// Es el único sitio que lee su estado, y no lo escribe.
mod probe {
    use super::Controller;
    use sealedlines_app::{ports::CaseStore, test_support::DemoFiles as _};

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
    fn act(&mut self, desk: &mut Desk, action: Action) -> View {
        let name = action.name();
        let (view, events) = capture(|| desk.attempt(action));
        let completed = named(&events, "operation.completed");
        assert_eq!(completed.len(), 1, "{name}: un único cierre por acción");
        let done = completed[0];
        assert_eq!(done["operation"], name);
        let correlation = done["correlation_id"].as_str().unwrap().to_owned();
        assert_eq!(correlation.len(), 32, "{name}");
        assert!(
            correlation.bytes().all(|byte| byte.is_ascii_hexdigit()),
            "{name}"
        );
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
    fn ok(&mut self, desk: &mut Desk, action: Action) -> View {
        let view = self.act(desk, action);
        assert_eq!(view.error, None);
        view
    }
    fn collect_ids(&mut self, view: &View) {
        match &view.screen {
            Screen::Cases { cases, .. } => {
                self.ids.extend(cases.iter().map(|case| case.id.clone()))
            }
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
/// Posiciones a la vista entre unas líneas, en orden.
fn revealed(lines: &[Line]) -> Vec<u16> {
    lines
        .iter()
        .filter_map(|line| match line {
            Line::Revealed { position, .. } => Some(*position),
            Line::Private { .. } => None,
        })
        .collect()
}
/// Posición que pide «Pedir el anterior» de la primera línea a la vista del
/// expediente del lector que hay en pantalla. El recibo es v2: el lector no
/// sabe en qué posición empieza el tramo, solo cuál precede a lo que ve.
fn previous_of(view: &View) -> u16 {
    let Screen::Case { case } = &view.screen else {
        panic!("Vista de expediente")
    };
    case.previous[0].request.unwrap()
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
        .map(|event| event["level"].as_str().unwrap())
        .collect()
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
/// Los códigos que la interfaz tiene en pantalla, de vuelta a módulos, como
/// los vería la cámara del otro equipo.
fn frames_of(view: View, expected: OperationKind) -> Vec<Matrix> {
    use base64::{Engine, prelude::BASE64_STANDARD};
    let Screen::Codes { kind, frames, .. } = view.screen else {
        panic!("Pantalla de códigos")
    };
    assert_eq!(kind, expected);
    let unpacked = |frame: CodeMatrix| {
        let packed = BASE64_STANDARD.decode(&frame.modules).unwrap();
        let dark = (0..frame.size * frame.size)
            .map(|index| packed[index / 8] & (0x80 >> (index % 8)) != 0)
            .collect();
        Matrix {
            size: frame.size,
            dark,
        }
    };
    frames.into_iter().map(unpacked).collect()
}
/// Enseña todas las tramas al lector, de la última a la primera.
fn scan_all(desk: &mut Desk, frames: &[Matrix]) -> View {
    desk.run(Action::ScanStart {});
    let mut last = None;
    for (seen, matrix) in frames.iter().rev().enumerate() {
        let view = desk.run(frame_action(matrix));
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
        .filter(|entry| {
            entry
                .path()
                .extension()
                .is_some_and(|extension| extension == "slines")
        })
        .count()
}
