//! Grabación del diagnóstico: cada acción es una operación con su contrato.
use super::*;

/// Ejecuta acciones de una en una, comprueba el contrato de cada operación
/// y acumula todos los eventos y los identificadores que salen en las vistas.
#[derive(Default)]
pub(super) struct Recorder {
    pub(super) events: Vec<Value>,
    correlations: Vec<String>,
    pub(super) operations: BTreeSet<String>,
    pub(super) ids: Vec<String>,
}
impl Recorder {
    pub(super) fn act(&mut self, desk: &mut Desk, action: Action) -> View {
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
    pub(super) fn ok(&mut self, desk: &mut Desk, action: Action) -> View {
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
                    .extend(case.operations.iter().map(|output| output.name.clone()));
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
pub(super) fn level<'a>(events: &'a [Value], name: &str) -> Vec<&'a str> {
    named(events, name)
        .iter()
        .map(|event| event["level"].as_str().unwrap())
        .collect()
}
