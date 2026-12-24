//! Recorrido completo: una operación por acción, transiciones y nada privado.
use super::*;

mod recording;

// Centinelas del flujo completo: nada de esto puede salir en el diagnóstico.
const PHRASE: &str = "FRASE_CENTINELA_secreta_0001";

const LABEL: &str = "ETIQUETA_CENTINELA_destinatario";

const QUERY: &str = "CONSULTA_CENTINELA";

const ROOT: &str = "RAIZ_CENTINELA_almacenes";

const CHAT: &str = "CHAT_CENTINELA.txt";

const OTHER_RECEIPT: &str = "RECIBO_CENTINELA_ajeno";

/// (a) Todas las acciones han pasado por el contrato de operación, salvo las dos de la frase de coacción, que no dejan constancia a propósito.
fn assert_every_action_was_an_operation(recorder: &Recorder) {
    let expected: BTreeSet<String> = ACTIONS
        .iter()
        .map(|(tag, json)| (serde_json::from_str::<Action>(json).unwrap(), *tag))
        .filter(|(action, _)| !action.is_unlogged())
        .map(|(_, tag)| tag.to_owned())
        .collect();
    assert_eq!(expected.len(), ACTIONS.len() - 2);
    assert_eq!(recorder.operations, expected);
}

/// Transiciones presentes en el flujo, cada una anunciada por quien la decide.
fn assert_controller_transitions(recorder: &Recorder) {
    for name in [
        "session.select_mode",
        "session.guard_denied",
        "vault.unlock_requested",
        "vault.lock",
        "import.started",
        "import.review_page",
        "import.accepted",
        "consent.ticket_issued",
        "consent.ticket_rejected",
        "consent.decided",
        "exchange.opened",
        "delivery.accepted",
        "delivery.export_cancelled",
        "request.prepared",
        "request.cancelled",
        "request.reactivated",
        "receipt.compared",
        "case.delete",
        "codes.scan_started",
        "codes.scan_cancelled",
        "demo.started",
        "demo.step",
        "demo.check",
        "demo.recipient",
    ] {
        assert!(!named(&recorder.events, name).is_empty(), "falta {name}");
    }
    let results = |name: &str, field: &str| -> Vec<String> {
        named(&recorder.events, name)
            .iter()
            .map(|event| event[field].to_string())
            .collect()
    };
    assert_eq!(
        results("import.started", "result"),
        ["\"cancelled\"", "\"selected\""]
    );
    assert_eq!(results("import.accepted", "rows"), ["3"]);
    assert_eq!(
        results("exchange.opened", "kind"),
        ["\"initial\"", "\"request\"", "\"grant\""]
    );
    // Una exportación cancelada y tres escritas: de cada una, un evento.
    assert_eq!(
        named(&recorder.events, "delivery.export_cancelled").len(),
        1
    );
    assert_eq!(named(&recorder.events, "delivery.written").len(), 3);
    assert_eq!(
        results("delivery.accepted", "result"),
        ["\"applied\"", "\"applied\""]
    );
    assert_eq!(results("delivery.accepted", "count"), ["1", "1"]);
    // Un hecho, un evento: el borrado lo anuncia el almacén y nadie más.
    assert_eq!(named(&recorder.events, "case.delete").len(), 1);
    assert!(named(&recorder.events, "case.deleted").is_empty());
    assert!(named(&recorder.events, "import.range_accepted").is_empty());
    assert!(named(&recorder.events, "request.created").is_empty());
    assert!(named(&recorder.events, "demo.verifier_accepted_tampered").is_empty());
}

/// (f) Nada privado en ningún evento, propio o de las capas inferiores.
fn assert_nothing_private(flow: &FullFlow) {
    let recorder = &flow.recorder;
    let temp = flow.folder.as_path();
    let all: String = recorder
        .events
        .iter()
        .map(|event| format!("{event}\n"))
        .collect();
    let root = temp.to_string_lossy().into_owned();
    let mut forbidden: Vec<String> = [
        PHRASE,
        LABEL,
        QUERY,
        ROOT,
        CHAT,
        OTHER_RECEIPT,
        "CENTINELA",
        "Aviso del sistema",
        "del martes",
        "del vertido",
        "de mañana",
        "Si haces eso",
        "Voy a denunciar",
        "Ejemplo ficticio",
        "initial.slines",
        "request.slines",
        "grant.slines",
        "source.db",
        "viewer.db",
    ]
    .map(String::from)
    .to_vec();
    forbidden.push(root.clone());
    forbidden.extend(
        temp.components()
            .filter_map(|part| part.as_os_str().to_str())
            .filter(|part| part.len() >= 6)
            .map(String::from),
    );
    let mut ids: BTreeSet<&String> = recorder.ids.iter().collect();
    assert!(ids.len() >= 8, "identificadores recogidos: {}", ids.len());
    // La salida de la entrega inicial se llama siempre "initial": es una
    // palabra fija del formato, no un identificador.
    ids.retain(|id| *id != "initial");
    assert!(ids.iter().all(|id| id.len() >= 16));
    forbidden.extend(ids.into_iter().cloned());
    for secret in &forbidden {
        assert!(!all.contains(secret.as_str()), "fuga en el diagnóstico");
    }
    assert!(!all.contains("[redacted]"), "campo o valor no admitido");
    for event in &recorder.events {
        assert!(event["event_name"].is_string(), "{event}");
        assert!(event["message"].is_string(), "{event}");
    }
}

/// Lo que dejó el recorrido completo: la grabación y la carpeta temporal en
/// la que estuvieron sus archivos y almacenes.
struct FullFlow {
    recorder: Recorder,
    folder: PathBuf,
}

/// El recorrido completo se graba una sola vez; cada prueba comprueba una
/// propiedad distinta de la misma grabación.
fn full_flow() -> &'static FullFlow {
    static FLOW: std::sync::LazyLock<FullFlow> =
        std::sync::LazyLock::new(recording::record_full_flow);
    &FLOW
}

#[test]
fn diag_full_flow_every_action_is_one_operation() {
    assert_every_action_was_an_operation(&full_flow().recorder);
}

#[test]
fn diag_full_flow_records_the_controller_transitions() {
    assert_controller_transitions(&full_flow().recorder);
}

#[test]
fn diag_full_flow_logs_no_private_data() {
    assert_nothing_private(full_flow());
}
