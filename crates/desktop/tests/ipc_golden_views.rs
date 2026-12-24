//! Prueba dorada del contrato IPC, proyecciones: el JSON que la interfaz
//! recibe (`View`), con su envoltura y cada pantalla. Cualquier cambio de
//! etiqueta, campo u orden rompe esta prueba antes de llegar a la interfaz.
//! Cada proyección es además una entrada de `golden/views.json`, que las
//! pruebas de la interfaz comparan con sus tipos (decisión 0030): cambiar un
//! lado sin el otro deja en rojo a uno de los dos.
mod shared;
mod written;

use sealedlines_desktop::{
    CaseSummary, CaseView, CodeMatrix, Comparison, DateOrder, DemoPhase, DemoScript, DesktopMode,
    Exposure, Help, ImportReason, ImportWarning, Limits, Line, Notice, OperationKind,
    OperationView, PreviewView, PreviousOption, PreviousStatus, Profile, Purpose, RangeBounds,
    Refusal, RequestState, RequestView, ReviewRow, Screen, Segment, View,
};

fn view(screen: Screen) -> View {
    View {
        mode: Some(DesktopMode::Source),
        locked: false,
        screen,
        notice: Some(Notice::VaultOpen),
        error: None,
        error_code: None,
        help: None,
        limits: Limits::CORE,
    }
}

/// Entradas de `golden/views.json`, en orden alfabético.
const SHARED: [&str; 12] = [
    "case",
    "cases",
    "codes",
    "demo",
    "draft",
    "home_refused",
    "import",
    "import_telegram",
    "preview",
    "range",
    "scan",
    "unlock_viewer",
];

/// La vista se escribe como la entrada `name` de la dorada compartida, que
/// es la única copia del JSON esperado.
fn assert_golden(name: &str, view: &View) {
    assert!(golden_entries(&view.screen).contains(&name), "{name}");
    let shared = shared::read(include_str!("golden/views.json"));
    assert_eq!(&written::written(view), shared.entry(name), "{name}");
}

/// Casos dorados que enseñan cada pantalla. Sin comodín: una pantalla nueva
/// no compila hasta nombrar aquí el suyo, que debe estar en [`SHARED`] y, por
/// tanto, en la dorada.
fn golden_entries(screen: &Screen) -> &'static [&'static str] {
    match screen {
        Screen::Home {} => &["home_refused"],
        Screen::Unlock { .. } => &["unlock_viewer"],
        Screen::Cases { .. } => &["cases"],
        Screen::Import { .. } => &["import", "import_telegram"],
        Screen::Range { .. } => &["range"],
        Screen::Draft { .. } => &["draft"],
        Screen::Case { .. } => &["case"],
        Screen::Preview { .. } => &["preview"],
        Screen::Codes { .. } => &["codes"],
        Screen::Scan { .. } => &["scan"],
        Screen::Demo { .. } => &["demo"],
    }
}

/// La dorada compartida no trae ninguna proyección que el núcleo no escriba.
#[test]
fn ipc_golden_shared_views_are_the_ones_asserted_here() {
    let shared = shared::read(include_str!("golden/views.json"));
    assert_eq!(shared.names(), SHARED);
}

fn lines() -> Vec<Line> {
    vec![
        Line::Private { position: 1 },
        Line::Revealed {
            position: 2,
            alias: vec![Segment::Text("A".into())],
            text: vec![
                Segment::Text("Texto ".into()),
                Segment::Code("U+202E".into()),
                Segment::Text("sintético".into()),
            ],
        },
    ]
}

fn exposure() -> Exposure {
    Exposure {
        total: 2,
        shared: 1,
        private: 1,
        private_hundredths: 5000,
    }
}

/// Un fallo de lectura del importador lleva la ayuda de exportación con su
/// motivo; el código sigue saliendo para el diagnóstico.
#[test]
fn ipc_golden_envelope_of_a_locked_view_carries_refusal_code_and_help() {
    let locked = View {
        mode: None,
        locked: true,
        screen: Screen::Home {},
        notice: None,
        error: Some(Refusal::ImportHeader),
        error_code: Some("CODIGO"),
        help: Some(Help::Import {
            reason: ImportReason::Header,
        }),
        limits: Limits::CORE,
    };
    assert_golden("home_refused", &locked);
}

#[test]
fn ipc_golden_envelope_of_an_open_view_carries_mode_and_notice() {
    let viewer = View {
        mode: Some(DesktopMode::Viewer),
        ..view(Screen::Unlock { exists: true })
    };
    assert_golden("unlock_viewer", &viewer);
}

/// `has_next`: hay otra página de expedientes detrás de esta.
/// `can_import`: el almacén abierto admite importar una conversación.
#[test]
fn ipc_golden_cases_screen() {
    let cases = Screen::Cases {
        page: 1,
        cases: vec![CaseSummary {
            id: "id".into(),
            label: Some("rótulo".into()),
            short_id: "id".into(),
        }],
        has_next: true,
        can_import: true,
    };
    assert_golden("cases", &view(cases));
}

#[test]
fn ipc_golden_range_screen() {
    let range = Screen::Range {
        lines: lines(),
        warnings: vec![ImportWarning::Edited],
    };
    assert_golden("range", &view(range));
}

#[test]
fn ipc_golden_draft_screen() {
    assert_golden("draft", &view(Screen::Draft { lines: lines() }));
}

#[test]
fn ipc_golden_codes_screen() {
    let codes = Screen::Codes {
        kind: OperationKind::Initial,
        bytes: 10,
        frames: vec![CodeMatrix {
            size: 2,
            modules: "gA==".into(),
        }],
    };
    assert_golden("codes", &view(codes));
}

#[test]
fn ipc_golden_scan_screen() {
    let scan = Screen::Scan {
        received: 1,
        total: 4,
    };
    assert_golden("scan", &view(scan));
}

/// Campos añadidos por la decisión 0019 a la revisión de una importación:
/// - `rows[].lines`: primera y última línea del archivo, o nulo si la fuente
///   no tiene líneas que citar (Telegram).
/// - `has_next`: hay otra página de registros detrás de esta.
///
/// La 0019 añadió también `rows[].invisible`, que ya no existe: se retiró
/// por no tener quien lo leyera. Que el texto lleva caracteres invisibles lo
/// dice el aviso `invisible` de `rows[].warnings`.
///
/// Y por la decisión 0021:
/// - `bounds`: primer y último registro entre los que cabe un tramo.
///
/// Y por la decisión 0035:
/// - `rows[].header`, `rows[].label` y `rows[].text`: listas de trozos, con
///   cada carácter invisible sustituido por su código. Desaparece
///   `rows[].marked`, que repetía el texto ya señalado.
#[test]
fn ipc_golden_import_screen() {
    let import = Screen::Import {
        page: 0,
        query: "busca".into(),
        total: 1,
        profile: Profile::Android,
        date_order: Some(DateOrder::DayMonth),
        date_by_person: false,
        date_question: Some((3, 4)),
        rows: vec![ReviewRow {
            record: 1,
            header: vec![
                Segment::Text("cabe".into()),
                Segment::Code("U+202E".into()),
                Segment::Text("cera".into()),
            ],
            label: Some(vec![
                Segment::Text("A".into()),
                Segment::Code("U+200B".into()),
            ]),
            text: vec![
                Segment::Text("te".into()),
                Segment::Code("U+200B".into()),
                Segment::Text("xto".into()),
            ],
            barrier: true,
            warnings: vec![ImportWarning::Invisible],
            truncated: false,
            lines: Some((1, 2)),
        }],
        has_next: true,
        bounds: Some(RangeBounds { first: 1, last: 1 }),
    };
    assert_golden("import", &view(import));
}

/// Un chat de Telegram no cita líneas de archivo: `rows[].lines` es nulo.
#[test]
fn ipc_golden_import_screen_without_file_lines() {
    let telegram = Screen::Import {
        page: 0,
        query: String::new(),
        total: 1,
        profile: Profile::Telegram,
        date_order: None,
        date_by_person: true,
        date_question: None,
        rows: vec![ReviewRow {
            record: 1,
            header: Vec::new(),
            label: None,
            text: vec![Segment::Text("texto".into())],
            barrier: false,
            warnings: Vec::new(),
            truncated: true,
            lines: None,
        }],
        has_next: false,
        bounds: None,
    };
    assert_golden("import_telegram", &view(telegram));
}

/// Campos añadidos por la decisión 0019 a un expediente:
/// - `can_exchange`: admite abrir un intercambio, leer códigos y pedir.
/// - `requestable`: posiciones cuya petición el núcleo aceptaría ahora.
/// - `previous`: «pedir el anterior» de cada línea visible: su estado y la
///   posición que se pediría, o nulo si el núcleo no aceptaría la petición.
/// - en cada petición de `requests`, si se puede cancelar o reactivar ahora.
/// - en cada salida de `operations`, qué es.
///
/// Y por la decisión 0021:
/// - `recipient`: el tramo tal como lo tiene a la vista quien recibe; vacío en
///   el expediente del lector.
///
/// Y después, con el mismo criterio:
/// - `can_share_again`: admite compartir de nuevo desde su tramo.
/// - en cada salida de `operations`, si se puede exportar otra vez ahora
///   (decisión 0034).
///
/// Desde la decisión 0037 cada petición y cada salida es un objeto con lo
/// suyo, en lugar de listas paralelas que había que casar por posición o por
/// nombre.
#[test]
fn ipc_golden_case_screen() {
    let case = Screen::Case {
        case: CaseView {
            receipt_id: "recibo".into(),
            label: None,
            lines: lines(),
            authorized: vec![2],
            comparison: Some(Comparison::Pending),
            requests: vec![RequestView {
                position: 3,
                state: RequestState::Pending,
                cancellable: true,
                reactivable: false,
            }],
            operations: vec![OperationView {
                name: "op".into(),
                kind: OperationKind::Grant,
                written: true,
                retryable: true,
            }],
            new_positions: vec![2],
            can_exchange: true,
            can_share_again: false,
            requestable: vec![1],
            previous: vec![PreviousOption {
                position: 2,
                status: PreviousStatus::Eligible,
                request: Some(1),
            }],
            recipient: vec![Line::Private { position: 1 }],
        },
    };
    assert_golden("case", &view(case));
}

#[test]
fn ipc_golden_preview_screen() {
    let preview = Screen::Preview {
        preview: PreviewView {
            exposure: Some(exposure()),
            id: "vista".into(),
            purpose: Purpose::Initial,
            output: Some(OperationKind::Initial),
            receipt_id: "recibo".into(),
            label: Some("rótulo".into()),
            lines: lines(),
            cumulative: Vec::new(),
            authorized: vec![2],
            positions: vec![2],
            all_visible: false,
            previously_denied: true,
        },
    };
    assert_golden("preview", &view(preview));
}

/// Campos añadidos por la decisión 0019 al ejemplo ficticio: `authorized`,
/// las posiciones ya entregadas que la fuente ve al decidir, y `proposed`, la
/// posición pedida desde que se pide. Por la decisión 0021: `phase`, la etapa
/// por su nombre, y `script`, las posiciones que nombran los textos del
/// ejemplo.
#[test]
fn ipc_golden_demo_screen() {
    let demo = Screen::Demo {
        lines: lines(),
        receipt_id: "recibo".into(),
        files: Some(vec!["a.slines".into()]),
        exposure: exposure(),
        authorized: vec![3],
        proposed: vec![2],
        phase: DemoPhase::Granted,
        script: DemoScript {
            delivered: 3,
            requested: 2,
            withheld: vec![1],
        },
    };
    assert_golden("demo", &view(demo));
}
