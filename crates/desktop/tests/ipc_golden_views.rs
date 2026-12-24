//! Prueba dorada del contrato IPC, proyecciones: el JSON que la interfaz
//! recibe (`View`), con su envoltura y cada pantalla. Cualquier cambio de
//! etiqueta, campo u orden rompe esta prueba antes de llegar a la interfaz.
//! Cada proyección es además una entrada de `golden/views.json`, que las
//! pruebas de la interfaz comparan con sus tipos (decisión 0030): cambiar un
//! lado sin el otro deja en rojo a uno de los dos.
mod shared;

use sealedlines_desktop::{
    CaseSummary, CaseView, CodeMatrix, Comparison, DateOrder, DemoPhase, DemoScript, DesktopMode,
    Exposure, Help, ImportReason, ImportWarning, Limits, Line, Notice, OperationKind, PreviewView,
    PreviousOption, PreviousStatus, Profile, Purpose, RangeBounds, Refusal, RequestState,
    ReviewRow, Screen, Segment, View,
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

/// JSON de la vista. Si no se pudiera serializar, la cadena vacía hace
/// fallar la comparación con el texto dorado.
fn json(view: &View) -> String {
    serde_json::to_string(view).unwrap_or_default()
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

/// La vista se escribe como `expected`, campo a campo y en ese orden, y es
/// la entrada `name` de la dorada compartida.
fn assert_golden(name: &str, view: &View, expected: impl AsRef<str>) {
    let expected = expected.as_ref();
    assert_eq!(json(view), expected);
    let shared = shared::read(include_str!("golden/views.json"));
    assert_eq!(shared.entry(name), &shared::value(expected), "{name}");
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
            alias: "A".into(),
            text: "Texto sintético".into(),
        },
    ]
}

const LINES: &str = r#"[{"kind":"private","position":1},{"kind":"revealed","position":2,"alias":"A","text":"Texto sintético"}]"#;

fn exposure() -> Exposure {
    Exposure {
        total: 2,
        shared: 1,
        private: 1,
        private_hundredths: 5000,
    }
}

/// Solo cuenta mensajes (decisión 0029): que de la cabecera del archivo
/// original no queda nada compartido lo afirma la interfaz en su texto.
const EXPOSURE: &str = r#"{"total":2,"shared":1,"private":1,"private_hundredths":5000}"#;

/// Límites del núcleo que la interfaz enseña o aplica, con los valores de sus
/// constantes: frase de 15 caracteres a 512 bytes y rótulo de 64 caracteres
/// (decisión 0019); archivo de conversación de 10 MiB, 50 000 registros e
/// imagen del lector de un millón de píxeles (decisión 0021).
const LIMITS: &str = concat!(
    r#"{"phrase_min_chars":15,"phrase_max_bytes":512,"label_max_chars":64,"#,
    r#""import_max_bytes":10485760,"import_max_records":50000,"scan_max_pixels":1000000}"#
);

/// Envoltura de cada proyección. Campos añadidos por la decisión 0019:
/// - `help`: ayuda que acompaña al fallo, o nulo. La decide el núcleo.
/// - `limits`: límites que un formulario enseña o aplica.
fn framed(screen: &str) -> String {
    format!(
        r#"{{"mode":"source","locked":false,"screen":{screen},"notice":{{"key":"vault_open"}},"error":null,"error_code":null,"help":null,"limits":{LIMITS}}}"#
    )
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
    assert_golden(
        "home_refused",
        &locked,
        format!(
            r#"{{"mode":null,"locked":true,"screen":{{"type":"home"}},"notice":null,"error":{{"key":"import_header"}},"error_code":"CODIGO","help":{{"topic":"import","reason":"header"}},"limits":{LIMITS}}}"#
        ),
    );
}

#[test]
fn ipc_golden_envelope_of_an_open_view_carries_mode_and_notice() {
    let viewer = View {
        mode: Some(DesktopMode::Viewer),
        ..view(Screen::Unlock { exists: true })
    };
    assert_golden(
        "unlock_viewer",
        &viewer,
        format!(
            r#"{{"mode":"viewer","locked":false,"screen":{{"type":"unlock","exists":true}},"notice":{{"key":"vault_open"}},"error":null,"error_code":null,"help":null,"limits":{LIMITS}}}"#
        ),
    );
}

/// `has_next`: hay otra página de expedientes detrás de esta.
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
    };
    assert_golden(
        "cases",
        &view(cases),
        framed(
            r#"{"type":"cases","page":1,"cases":[{"id":"id","label":"rótulo","short_id":"id"}],"has_next":true}"#,
        ),
    );
}

#[test]
fn ipc_golden_range_screen() {
    let range = Screen::Range {
        lines: lines(),
        warnings: vec![ImportWarning::Edited],
    };
    assert_golden(
        "range",
        &view(range),
        framed(&format!(
            r#"{{"type":"range","lines":{LINES},"warnings":["edited"]}}"#
        )),
    );
}

#[test]
fn ipc_golden_draft_screen() {
    assert_golden(
        "draft",
        &view(Screen::Draft { lines: lines() }),
        framed(&format!(r#"{{"type":"draft","lines":{LINES}}}"#)),
    );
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
    assert_golden(
        "codes",
        &view(codes),
        framed(
            r#"{"type":"codes","kind":"initial","bytes":10,"frames":[{"size":2,"modules":"gA=="}]}"#,
        ),
    );
}

#[test]
fn ipc_golden_scan_screen() {
    let scan = Screen::Scan {
        received: 1,
        total: 4,
    };
    assert_golden(
        "scan",
        &view(scan),
        framed(r#"{"type":"scan","received":1,"total":4}"#),
    );
}

/// Campos añadidos por la decisión 0019 a la revisión de una importación:
/// - `rows[].lines`: primera y última línea del archivo, o nulo si la fuente
///   no tiene líneas que citar (Telegram).
/// - `rows[].invisible`: el texto lleva caracteres invisibles.
/// - `has_next`: hay otra página de registros detrás de esta.
///
/// Y por la decisión 0021:
/// - `rows[].marked`: el texto con cada carácter invisible sustituido por su
///   código, o nulo si el registro no lleva el aviso.
/// - `bounds`: primer y último registro entre los que cabe un tramo.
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
            header: "cabecera".into(),
            label: Some("A".into()),
            text: "texto".into(),
            barrier: true,
            warnings: vec![ImportWarning::Invisible],
            truncated: false,
            lines: Some((1, 2)),
            marked: Some(vec![
                Segment::Text("te".into()),
                Segment::Code("U+200B".into()),
                Segment::Text("xto".into()),
            ]),
        }],
        has_next: true,
        bounds: Some(RangeBounds { first: 1, last: 1 }),
    };
    assert_golden(
        "import",
        &view(import),
        framed(concat!(
            r#"{"type":"import","page":0,"query":"busca","total":1,"profile":"android","#,
            r#""date_order":"day_month","#,
            r#""date_by_person":false,"date_question":[3,4],"rows":[{"record":1,"#,
            r#""header":"cabecera","label":"A","text":"texto","barrier":true,"#,
            r#""warnings":["invisible"],"truncated":false,"lines":[1,2],"#,
            r#""marked":[{"text":"te"},{"code":"U+200B"},{"text":"xto"}]}],"#,
            r#""has_next":true,"bounds":{"first":1,"last":1}}"#
        )),
    );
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
            header: String::new(),
            label: None,
            text: "texto".into(),
            barrier: false,
            warnings: Vec::new(),
            truncated: true,
            lines: None,
            marked: None,
        }],
        has_next: false,
        bounds: None,
    };
    assert_golden(
        "import_telegram",
        &view(telegram),
        framed(concat!(
            r#"{"type":"import","page":0,"query":"","total":1,"profile":"telegram","#,
            r#""date_order":null,"#,
            r#""date_by_person":true,"date_question":null,"rows":[{"record":1,"#,
            r#""header":"","label":null,"text":"texto","barrier":false,"#,
            r#""warnings":[],"truncated":true,"lines":null,"marked":null}],"#,
            r#""has_next":false,"bounds":null}"#
        )),
    );
}

/// Campos añadidos por la decisión 0019 a un expediente:
/// - `can_exchange`: admite abrir un intercambio, leer códigos y pedir.
/// - `requestable`: posiciones cuya petición el núcleo aceptaría ahora.
/// - `previous`: «pedir el anterior» de cada línea visible: su estado y la
///   posición que se pediría, o nulo si el núcleo no aceptaría la petición.
/// - `cancellable` y `reactivable`: posiciones de `requests` cuya petición se
///   puede cancelar o reactivar ahora.
/// - `operation_kinds`: qué es cada salida de `operations`, por su nombre.
///
/// Y por la decisión 0021:
/// - `recipient`: el tramo tal como lo tiene a la vista quien recibe; vacío en
///   el expediente del lector.
#[test]
fn ipc_golden_case_screen() {
    let case = Screen::Case {
        case: CaseView {
            receipt_id: "recibo".into(),
            label: None,
            lines: lines(),
            authorized: vec![2],
            comparison: Some(Comparison::Pending),
            requests: vec![(3, RequestState::Pending)],
            operations: vec![("op".into(), true)],
            new_positions: vec![2],
            can_exchange: true,
            requestable: vec![1],
            previous: vec![PreviousOption {
                position: 2,
                status: PreviousStatus::Eligible,
                request: Some(1),
            }],
            cancellable: vec![3],
            reactivable: vec![4],
            operation_kinds: [("op".into(), OperationKind::Grant)].into(),
            recipient: vec![Line::Private { position: 1 }],
        },
    };
    assert_golden(
        "case",
        &view(case),
        framed(&format!(
            concat!(
                r#"{{"type":"case","case":{{"receipt_id":"recibo","label":null,"lines":{},"#,
                r#""authorized":[2],"comparison":"pendiente","requests":[[3,"pendiente"]],"#,
                r#""operations":[["op",true]],"new_positions":[2],"can_exchange":true,"#,
                r#""requestable":[1],"previous":[{{"position":2,"status":"eligible","request":1}}],"#,
                r#""cancellable":[3],"reactivable":[4],"operation_kinds":{{"op":"grant"}},"#,
                r#""recipient":[{{"kind":"private","position":1}}]}}}}"#
            ),
            LINES
        )),
    );
}

#[test]
fn ipc_golden_preview_screen() {
    let preview = Screen::Preview {
        preview: PreviewView {
            exposure: Some(exposure()),
            id: "vista".into(),
            purpose: Purpose::Initial,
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
    assert_golden(
        "preview",
        &view(preview),
        framed(&format!(
            concat!(
                r#"{{"type":"preview","preview":{{"exposure":{},"id":"vista","purpose":"initial","#,
                r#""receipt_id":"recibo","label":"rótulo","lines":{},"cumulative":[],"#,
                r#""authorized":[2],"positions":[2],"all_visible":false,"#,
                r#""previously_denied":true}}}}"#
            ),
            EXPOSURE, LINES
        )),
    );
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
    assert_golden(
        "demo",
        &view(demo),
        framed(&format!(
            concat!(
                r#"{{"type":"demo","lines":{},"receipt_id":"recibo","#,
                r#""files":["a.slines"],"exposure":{},"authorized":[3],"proposed":[2],"#,
                r#""phase":"granted","script":{{"delivered":3,"requested":2,"withheld":[1]}}}}"#
            ),
            LINES, EXPOSURE
        )),
    );
}
