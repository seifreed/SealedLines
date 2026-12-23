//! Prueba dorada del contrato IPC: el JSON que la interfaz envía (`Action`) y
//! el que recibe (`View`). Cualquier cambio de etiqueta, campo, valor por
//! omisión u orden rompe esta prueba antes de llegar a la interfaz.
use sealedlines_app::demo::Stage;
use sealedlines_desktop::{
    Action, CaseSummary, CaseView, Comparison, DateOrder, DemoPhase, DemoScript, DesktopMode,
    Exposure, Help, ImportReason, ImportWarning, Limits, Line, Notice, OperationKind, PreviewView,
    PreviousOption, PreviousStatus, Profile, Purpose, RangeBounds, Refusal, RequestState,
    ReviewRow, Screen, Segment, UiErrorKind, UiEvent, View, WipeScope, payload,
};
use sealedlines_protocol::codes::Matrix;

type Check = fn(&Action) -> bool;

/// JSON completo de cada variante, con todos sus campos, y la comprobación de
/// que cada valor llega al campo que le corresponde.
const ACTIONS: [(&str, Check); 38] = [
    (r#"{"type":"status"}"#, |a| matches!(a, Action::Status {})),
    (r#"{"type":"interact"}"#, |a| {
        matches!(a, Action::Interact {})
    }),
    (r#"{"type":"home"}"#, |a| matches!(a, Action::Home {})),
    (r#"{"type":"lock"}"#, |a| matches!(a, Action::Lock {})),
    (
        r#"{"type":"select_mode","mode":"viewer"}"#,
        |a| matches!(a, Action::SelectMode(payload::SelectMode { mode }) if *mode == DesktopMode::Viewer),
    ),
    (
        r#"{"type":"unlock","phrase":"frase","confirmation":"otra"}"#,
        |a| {
            matches!(a, Action::Unlock(payload::Unlock { phrase, confirmation })
                if phrase.as_str() == "frase"
                    && confirmation.as_ref().map(|text| text.as_str()) == Some("otra"))
        },
    ),
    (r#"{"type":"list","page":3}"#, |a| {
        matches!(a, Action::List(payload::List { page: 3 }))
    }),
    (
        r#"{"type":"open_case","id":"caso"}"#,
        |a| matches!(a, Action::OpenCase(payload::OpenCase { id }) if id == "caso"),
    ),
    (r#"{"type":"import"}"#, |a| matches!(a, Action::Import {})),
    (
        r#"{"type":"review_page","page":2,"query":"busca"}"#,
        |a| matches!(a, Action::ReviewPage(payload::ReviewPage { page: 2, query }) if query == "busca"),
    ),
    (r#"{"type":"mark_barrier","record":7}"#, |a| {
        matches!(a, Action::MarkBarrier(payload::MarkBarrier { record: 7 }))
    }),
    (r#"{"type":"set_date_order","day_first":true}"#, |a| {
        matches!(
            a,
            Action::SetDateOrder(payload::SetDateOrder { day_first: true })
        )
    }),
    (r#"{"type":"prepare_range","start":4,"end":9}"#, |a| {
        matches!(
            a,
            Action::PrepareRange(payload::PrepareRange { start: 4, end: 9 })
        )
    }),
    (
        r#"{"type":"accept_range","boundaries":true,"participants":false,"warnings":true}"#,
        |a| {
            matches!(
                a,
                Action::AcceptRange(payload::AcceptRange {
                    boundaries: true,
                    participants: false,
                    warnings: true
                })
            )
        },
    ),
    (
        r#"{"type":"preview_initial","label":"rótulo","slots":[1,5]}"#,
        |a| {
            matches!(a, Action::PreviewInitial(payload::PreviewInitial { label, slots })
                if label == "rótulo" && slots == &[1, 5])
        },
    ),
    (
        r#"{"type":"commit","preview_id":"vista","confirm_all":true,"codes":true}"#,
        |a| {
            matches!(a, Action::Commit(payload::Commit { preview_id, confirm_all: true, codes: true })
                if preview_id == "vista")
        },
    ),
    (r#"{"type":"choose_exchange"}"#, |a| {
        matches!(a, Action::ChooseExchange {})
    }),
    (r#"{"type":"codes_done"}"#, |a| {
        matches!(a, Action::CodesDone {})
    }),
    (r#"{"type":"scan_start"}"#, |a| {
        matches!(a, Action::ScanStart {})
    }),
    (
        r#"{"type":"scan_frame","width":64,"height":48,"luma":"AAEC"}"#,
        |a| matches!(a, Action::ScanFrame(payload::ScanFrame { width: 64, height: 48, luma }) if luma == "AAEC"),
    ),
    (r#"{"type":"scan_cancel"}"#, |a| {
        matches!(a, Action::ScanCancel {})
    }),
    (
        r#"{"type":"accept_delivery","preview_id":"vista"}"#,
        |a| matches!(a, Action::AcceptDelivery(payload::AcceptDelivery { preview_id }) if preview_id == "vista"),
    ),
    (
        r#"{"type":"decide","preview_id":"vista","approve":true,"confirm_all":false,"codes":true}"#,
        |a| {
            matches!(a, Action::Decide(payload::Decide { preview_id, approve: true, confirm_all: false, codes: true })
                if preview_id == "vista")
        },
    ),
    (r#"{"type":"request","position":12,"codes":true}"#, |a| {
        matches!(
            a,
            Action::Request(payload::Request {
                position: 12,
                codes: true
            })
        )
    }),
    (
        r#"{"type":"compare","id":"abc"}"#,
        |a| matches!(a, Action::Compare(payload::Compare { id }) if id == "abc"),
    ),
    (r#"{"type":"cancel_request","position":3}"#, |a| {
        matches!(
            a,
            Action::CancelRequest(payload::CancelRequest { position: 3 })
        )
    }),
    (r#"{"type":"reactivate_request","position":4}"#, |a| {
        matches!(
            a,
            Action::ReactivateRequest(payload::ReactivateRequest { position: 4 })
        )
    }),
    (
        r#"{"type":"retry","operation":"op"}"#,
        |a| matches!(a, Action::Retry(payload::Retry { operation }) if operation == "op"),
    ),
    (r#"{"type":"delete","confirmed":true}"#, |a| {
        matches!(a, Action::Delete(payload::Delete { confirmed: true }))
    }),
    (r#"{"type":"share_again"}"#, |a| {
        matches!(a, Action::ShareAgain {})
    }),
    (r#"{"type":"discard"}"#, |a| matches!(a, Action::Discard {})),
    (r#"{"type":"demo"}"#, |a| matches!(a, Action::Demo {})),
    (r#"{"type":"demo_step","approve":false}"#, |a| {
        matches!(a, Action::DemoStep(payload::DemoStep { approve: false }))
    }),
    (r#"{"type":"demo_check","different_receipt":true}"#, |a| {
        matches!(
            a,
            Action::DemoCheck(payload::DemoCheck {
                different_receipt: true
            })
        )
    }),
    (r#"{"type":"demo_recipient"}"#, |a| {
        matches!(a, Action::DemoRecipient {})
    }),
    (
        r#"{"type":"panic","scope":"current","confirmed":true}"#,
        |a| matches!(a, Action::Panic(payload::Panic { scope, confirmed: true }) if *scope == WipeScope::Current),
    ),
    (
        r#"{"type":"set_duress","current":"a","phrase":"b","confirmation":"c"}"#,
        |a| {
            matches!(a, Action::SetDuress(payload::SetDuress { current, phrase, confirmation })
                if current.as_str() == "a" && phrase.as_str() == "b" && confirmation.as_str() == "c")
        },
    ),
    (r#"{"type":"clear_duress"}"#, |a| {
        matches!(a, Action::ClearDuress {})
    }),
];

fn parse(json: &str) -> Result<Action, serde_json::Error> {
    serde_json::from_str(json)
}

#[test]
fn ipc_golden_every_action_reads_its_tag_and_fields() {
    let mut names = std::collections::BTreeSet::new();
    for (json, check) in ACTIONS {
        let action = parse(json).unwrap_or_else(|_| panic!("{json}"));
        assert!(check(&action), "{json}");
        let tag = format!(r#"{{"type":"{}""#, action.name());
        assert!(json.starts_with(&tag), "{json}");
        assert!(names.insert(action.name()), "{json}");
    }
    assert_eq!(names.len(), ACTIONS.len());
}

#[test]
fn ipc_golden_action_defaults_and_rejections() {
    // `codes` es el único campo con valor por omisión.
    assert!(matches!(
        parse(r#"{"type":"commit","preview_id":"x","confirm_all":false}"#).unwrap(),
        Action::Commit(payload::Commit { codes: false, .. })
    ));
    assert!(matches!(
        parse(r#"{"type":"decide","preview_id":"x","approve":false,"confirm_all":false}"#).unwrap(),
        Action::Decide(payload::Decide { codes: false, .. })
    ));
    assert!(matches!(
        parse(r#"{"type":"request","position":1}"#).unwrap(),
        Action::Request(payload::Request { codes: false, .. })
    ));
    // La confirmación de la frase admite `null` y también su ausencia.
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
    assert!(matches!(
        parse(r#"{"type":"select_mode","mode":"source"}"#).unwrap(),
        Action::SelectMode(payload::SelectMode { mode }) if mode == DesktopMode::Source
    ));
    assert!(matches!(
        parse(r#"{"type":"panic","scope":"all","confirmed":false}"#).unwrap(),
        Action::Panic(payload::Panic { scope, confirmed: false }) if scope == WipeScope::All
    ));
    for json in [
        // Etiqueta desconocida, ausente o con otra grafía.
        r#"{"type":"desconocida"}"#,
        r#"{}"#,
        r#"{"type":"Status"}"#,
        r#"{"type":"selectMode","mode":"source"}"#,
        // Campo desconocido, también en variantes sin campos.
        r#"{"type":"status","extra":1}"#,
        r#"{"type":"list","page":0,"extra":1}"#,
        // Campo obligatorio ausente o de otro tipo.
        r#"{"type":"list"}"#,
        r#"{"type":"list","page":"0"}"#,
        r#"{"type":"list","page":-1}"#,
        r#"{"type":"request","position":65536}"#,
        r#"{"type":"commit","preview_id":"x"}"#,
        // Valores cerrados con otra grafía.
        r#"{"type":"select_mode","mode":"Source"}"#,
        r#"{"type":"panic","scope":"ALL","confirmed":true}"#,
    ] {
        assert!(parse(json).is_err(), "{json}");
    }
}

/// Ninguna acción admite un campo que no sea suyo, lleve o no datos.
#[test]
fn ipc_golden_every_action_rejects_an_unknown_field() {
    for (json, _) in ACTIONS {
        let body = json.strip_suffix('}').unwrap_or(json);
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

/// El rechazo dice qué sobra, qué falta o qué etiqueta no existe: quien
/// depura la frontera no tiene que adivinarlo.
#[test]
fn ipc_golden_rejections_name_what_is_wrong() {
    let unknown_tag = rejection(r#"{"type":"desconocida"}"#);
    assert!(
        unknown_tag.starts_with("unknown variant `desconocida`"),
        "{unknown_tag}"
    );
    let missing_tag = rejection(r#"{"page":0}"#);
    assert!(
        missing_tag.starts_with("missing field `type`"),
        "{missing_tag}"
    );
    let unknown_field = rejection(r#"{"type":"list","page":0,"extra":1}"#);
    assert!(
        unknown_field.starts_with("unknown field `extra`"),
        "{unknown_field}"
    );
    let bare_unknown_field = rejection(r#"{"type":"status","extra":1}"#);
    assert!(
        bare_unknown_field.starts_with("unknown field `extra`"),
        "{bare_unknown_field}"
    );
    let missing_field = rejection(r#"{"type":"list"}"#);
    assert!(
        missing_field.starts_with("missing field `page`"),
        "{missing_field}"
    );
    let wrong_type = rejection(r#"{"type":"list","page":"0"}"#);
    assert!(
        wrong_type.starts_with("invalid type: string \"0\""),
        "{wrong_type}"
    );
}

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
        dates_shared: 0,
        names_shared: 0,
    }
}

/// `dates_shared` y `names_shared` (decisión 0021): fechas y nombres de
/// cabecera del archivo original que quedan compartidos.
const EXPOSURE: &str = r#"{"total":2,"shared":1,"private":1,"private_hundredths":5000,"dates_shared":0,"names_shared":0}"#;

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

#[test]
fn ipc_golden_view_envelope() {
    // Un fallo de lectura del importador lleva la ayuda de exportación con
    // su motivo; el código sigue saliendo para el diagnóstico.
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
    assert_eq!(
        json(&locked),
        format!(
            r#"{{"mode":null,"locked":true,"screen":{{"type":"home"}},"notice":null,"error":{{"key":"import_header"}},"error_code":"CODIGO","help":{{"topic":"import","reason":"header"}},"limits":{LIMITS}}}"#
        )
    );
    let viewer = View {
        mode: Some(DesktopMode::Viewer),
        ..view(Screen::Unlock { exists: true })
    };
    assert_eq!(
        json(&viewer),
        format!(
            r#"{{"mode":"viewer","locked":false,"screen":{{"type":"unlock","exists":true}},"notice":{{"key":"vault_open"}},"error":null,"error_code":null,"help":null,"limits":{LIMITS}}}"#
        )
    );
}

#[test]
fn ipc_golden_simple_screens() {
    // `has_next`: hay otra página de expedientes detrás de esta.
    let cases = Screen::Cases {
        page: 1,
        cases: vec![CaseSummary {
            id: "id".into(),
            label: Some("rótulo".into()),
            short_id: "id".into(),
        }],
        has_next: true,
    };
    assert_eq!(
        json(&view(cases)),
        framed(
            r#"{"type":"cases","page":1,"cases":[{"id":"id","label":"rótulo","short_id":"id"}],"has_next":true}"#
        )
    );
    let range = Screen::Range {
        lines: lines(),
        warnings: vec![ImportWarning::Edited],
    };
    assert_eq!(
        json(&view(range)),
        framed(&format!(
            r#"{{"type":"range","lines":{LINES},"warnings":["edited"]}}"#
        ))
    );
    assert_eq!(
        json(&view(Screen::Draft { lines: lines() })),
        framed(&format!(r#"{{"type":"draft","lines":{LINES}}}"#))
    );
    let codes = Screen::Codes {
        kind: OperationKind::Initial,
        bytes: 10,
        frames: vec![Matrix {
            size: 2,
            modules: "gA==".into(),
        }],
    };
    assert_eq!(
        json(&view(codes)),
        framed(
            r#"{"type":"codes","kind":"initial","bytes":10,"frames":[{"size":2,"modules":"gA=="}]}"#
        )
    );
    let scan = Screen::Scan {
        received: 1,
        total: 4,
    };
    assert_eq!(
        json(&view(scan)),
        framed(r#"{"type":"scan","received":1,"total":4}"#)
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
        total: 1,
        profile: Profile::Android,
        date_order: Some(DateOrder::DayMonth),
        date_by_person: false,
        date_question: Some((3, 4)),
        rows: vec![ReviewRow {
            record: 1,
            first_line: 1,
            last_line: 2,
            header: "cabecera".into(),
            label: Some("A".into()),
            text: "texto".into(),
            barrier: true,
            warnings: vec![ImportWarning::Invisible],
            truncated: false,
            lines: Some((1, 2)),
            invisible: true,
            marked: Some(vec![
                Segment::Text("te".into()),
                Segment::Code("U+200B".into()),
                Segment::Text("xto".into()),
            ]),
        }],
        has_next: true,
        bounds: Some(RangeBounds { first: 1, last: 1 }),
    };
    assert_eq!(
        json(&view(import)),
        framed(concat!(
            r#"{"type":"import","page":0,"total":1,"profile":"android","date_order":"day_month","#,
            r#""date_by_person":false,"date_question":[3,4],"rows":[{"record":1,"first_line":1,"#,
            r#""last_line":2,"header":"cabecera","label":"A","text":"texto","barrier":true,"#,
            r#""warnings":["invisible"],"truncated":false,"lines":[1,2],"invisible":true,"#,
            r#""marked":[{"text":"te"},{"code":"U+200B"},{"text":"xto"}]}],"#,
            r#""has_next":true,"bounds":{"first":1,"last":1}}"#
        ))
    );
}

/// Un chat de Telegram no cita líneas de archivo: `rows[].lines` es nulo.
#[test]
fn ipc_golden_import_screen_without_file_lines() {
    let telegram = Screen::Import {
        page: 0,
        total: 1,
        profile: Profile::Telegram,
        date_order: None,
        date_by_person: true,
        date_question: None,
        rows: vec![ReviewRow {
            record: 1,
            first_line: 1,
            last_line: 1,
            header: String::new(),
            label: None,
            text: "texto".into(),
            barrier: false,
            warnings: Vec::new(),
            truncated: true,
            lines: None,
            invisible: false,
            marked: None,
        }],
        has_next: false,
        bounds: None,
    };
    assert_eq!(
        json(&view(telegram)),
        framed(concat!(
            r#"{"type":"import","page":0,"total":1,"profile":"telegram","date_order":null,"#,
            r#""date_by_person":true,"date_question":null,"rows":[{"record":1,"first_line":1,"#,
            r#""last_line":1,"header":"","label":null,"text":"texto","barrier":false,"#,
            r#""warnings":[],"truncated":true,"lines":null,"invisible":false,"marked":null}],"#,
            r#""has_next":false,"bounds":null}"#
        ))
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
fn assert_case_screen_is_golden() {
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
    assert_eq!(
        json(&view(case)),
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
        ))
    );
}

fn assert_preview_screen_is_golden() {
    let preview = Screen::Preview {
        preview: PreviewView {
            exposure: Some(exposure()),
            id: "vista".into(),
            purpose: Purpose::Initial,
            receipt_id: "recibo".into(),
            label: Some("rótulo".into()),
            lines: lines(),
            cumulative: Vec::new(),
            positions: vec![2],
            all_visible: false,
            previously_denied: true,
        },
    };
    assert_eq!(
        json(&view(preview)),
        framed(&format!(
            concat!(
                r#"{{"type":"preview","preview":{{"exposure":{},"id":"vista","purpose":"initial","#,
                r#""receipt_id":"recibo","label":"rótulo","lines":{},"cumulative":[],"#,
                r#""positions":[2],"all_visible":false,"previously_denied":true}}}}"#
            ),
            EXPOSURE, LINES
        ))
    );
}

/// Campos añadidos por la decisión 0019 al ejemplo ficticio: `authorized`,
/// las posiciones ya entregadas que la fuente ve al decidir, y `proposed`, la
/// posición pedida desde que se pide. Por la decisión 0021: `phase`, la etapa
/// por su nombre, y `script`, las posiciones que nombran los textos del
/// ejemplo.
fn assert_demo_screen_is_golden() {
    let demo = Screen::Demo {
        stage: 2,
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
    assert_eq!(
        json(&view(demo)),
        framed(&format!(
            concat!(
                r#"{{"type":"demo","stage":2,"lines":{},"receipt_id":"recibo","#,
                r#""files":["a.slines"],"exposure":{},"authorized":[3],"proposed":[2],"#,
                r#""phase":"granted","script":{{"delivered":3,"requested":2,"withheld":[1]}}}}"#
            ),
            LINES, EXPOSURE
        ))
    );
}

#[test]
fn ipc_golden_case_preview_and_demo_screens() {
    assert_case_screen_is_golden();
    assert_preview_screen_is_golden();
    assert_demo_screen_is_golden();
}

fn token<T: serde::Serialize>(value: T) -> String {
    serde_json::to_string(&value).unwrap_or_default()
}

/// Cada conjunto cerrado de una proyección, con todos sus valores: la
/// interfaz los declara como uniones literales con estas mismas grafías.
#[test]
fn ipc_golden_closed_sets() {
    assert_eq!(
        token([
            Comparison::Pending,
            Comparison::Matched,
            Comparison::Mismatch
        ]),
        r#"["pendiente","cotejado","discrepancia"]"#
    );
    assert_eq!(
        token([
            RequestState::Satisfied,
            RequestState::Pending,
            RequestState::Cancelled
        ]),
        r#"["satisfecha","pendiente","cancelada"]"#
    );
    assert_eq!(
        token([
            Purpose::Initial,
            Purpose::Grant,
            Purpose::Delivery,
            Purpose::Retry
        ]),
        r#"["initial","grant","delivery","retry"]"#
    );
    assert_eq!(
        token([
            OperationKind::Initial,
            OperationKind::Request,
            OperationKind::Grant
        ]),
        r#"["initial","request","grant"]"#
    );
    assert_eq!(
        token([
            PreviousStatus::Eligible,
            PreviousStatus::Start,
            PreviousStatus::Visible
        ]),
        r#"["eligible","start","visible"]"#
    );
}

/// Los conjuntos cerrados de la importación y de la ayuda de un fallo.
#[test]
fn ipc_golden_closed_sets_of_import_and_help() {
    assert_eq!(
        token([Profile::Android, Profile::Ios, Profile::Telegram]),
        r#"["android","ios","telegram"]"#
    );
    assert_eq!(
        token([
            DateOrder::DayMonth,
            DateOrder::MonthDay,
            DateOrder::YearFirst
        ]),
        r#"["day_month","month_day","year_first"]"#
    );
    assert_eq!(
        token([
            ImportReason::Input,
            ImportReason::Encoding,
            ImportReason::Header,
            ImportReason::Json,
            ImportReason::Size,
            ImportReason::Count
        ]),
        r#"["input","encoding","header","json","size","count"]"#
    );
}

/// Lee un conjunto cerrado que solo viaja hacia el núcleo.
fn read<T: serde::de::DeserializeOwned>(json: &str) -> Vec<T> {
    serde_json::from_str(json).unwrap_or_default()
}

/// Los conjuntos cerrados que la interfaz envía: modo, alcance del pánico y
/// clase de un fallo propio. Cada `match` sin comodín deja de compilar si el
/// núcleo gana un valor que esta prueba no enumera.
#[test]
fn ipc_golden_closed_sets_the_interface_sends() {
    let modes = [DesktopMode::Source, DesktopMode::Viewer];
    assert_eq!(token(modes), r#"["source","viewer"]"#);
    assert!(read::<DesktopMode>(r#"["source","viewer"]"#) == modes);
    for mode in modes {
        match mode {
            DesktopMode::Source | DesktopMode::Viewer => {}
        }
    }
    let scopes = [WipeScope::Current, WipeScope::All];
    assert!(read::<WipeScope>(r#"["current","all"]"#) == scopes);
    for scope in scopes {
        match scope {
            WipeScope::Current | WipeScope::All => {}
        }
    }
    let kinds = [
        UiErrorKind::Render,
        UiErrorKind::UnhandledError,
        UiErrorKind::UnhandledRejection,
        UiErrorKind::IpcRejected,
    ];
    assert_eq!(
        read::<UiErrorKind>(r#"["render","unhandled_error","unhandled_rejection","ipc_rejected"]"#),
        kinds
    );
    for kind in kinds {
        match kind {
            UiErrorKind::Render
            | UiErrorKind::UnhandledError
            | UiErrorKind::UnhandledRejection
            | UiErrorKind::IpcRejected => {}
        }
    }
}

/// Los avisos que el adaptador emite por su cuenta y las etapas del ejemplo,
/// por número y por nombre, en el mismo orden.
#[test]
fn ipc_golden_closed_sets_of_events_and_demo_stages() {
    let events = [
        UiEvent::PrivacyLock,
        UiEvent::PrivacyCover,
        UiEvent::PrivacyFocus,
        UiEvent::VaultStatus,
    ];
    assert_eq!(
        token(events.map(UiEvent::name)),
        r#"["privacy-lock","privacy-cover","privacy-focus","vault-status"]"#
    );
    for event in events {
        match event {
            UiEvent::PrivacyLock
            | UiEvent::PrivacyCover
            | UiEvent::PrivacyFocus
            | UiEvent::VaultStatus => {}
        }
    }
    let stages = [Stage::Delivered, Stage::Requested, Stage::Granted];
    assert_eq!(token(stages.map(Stage::number)), r#"[0,1,2]"#);
    assert_eq!(
        token(stages.map(DemoPhase::from)),
        r#"["delivered","requested","granted"]"#
    );
    for stage in stages {
        match stage {
            Stage::Delivered | Stage::Requested | Stage::Granted => {}
        }
    }
}
