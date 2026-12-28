use std::collections::{HashMap, VecDeque};
use std::fmt::{self, Write as _};
use std::io;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Map, Value};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use tracing::callsite::Identifier;
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::layer::{Context, Layer};
use tracing_subscriber::registry::LookupSpan;

use crate::sanitize::{safe_value, sanitize_text};
use crate::{Config, Format, LOG_TARGET, Monitor, SERVICE, WriteFn};

/// Un destino de escritura con su formato.
#[derive(Clone)]
pub struct Sink {
    format: Format,
    write: WriteFn,
}

impl Sink {
    /// Destino que recibe cada línea ya formateada por `write`.
    pub fn new(
        format: Format,
        write: impl Fn(&[u8]) -> io::Result<()> + Send + Sync + 'static,
    ) -> Self {
        Self {
            format,
            write: Arc::new(write),
        }
    }
}

/// Lo que el límite de ráfaga recuerda de un punto de emisión.
#[derive(Default)]
struct Window {
    /// Instante de cada evento admitido en el último segundo, en orden.
    admitted: VecDeque<Instant>,
    /// Eventos descartados que aún no se han anunciado.
    dropped: u32,
}

impl Window {
    /// Olvida los eventos admitidos hace un segundo o más: ya no cuentan.
    fn expire(&mut self, now: Instant) {
        let expired = self
            .admitted
            .iter()
            .take_while(|admitted| now.duration_since(**admitted) >= BURST_WINDOW)
            .count();
        self.admitted.drain(..expired);
    }
    /// Caben más eventos en el segundo que acaba en `now`.
    fn has_room(&self, burst: u32) -> bool {
        u32::try_from(self.admitted.len()).is_ok_and(|admitted| admitted < burst)
    }
}

struct Limiter {
    windows: HashMap<Identifier, Window>,
    swept: Instant,
}

/// Solo se aceptan eventos del propio producto. Las bibliotecas de terceros
/// también usan `tracing` y sus mensajes pueden llevar rutas o identificadores.
const OWN_TARGET: &str = "sealedlines";

/// Un objetivo es propio si su primer componente es el del producto
/// (`sealedlines`, el ejecutable) o el de uno de sus crates
/// (`sealedlines_protocol::…`). Un nombre que solo empieza igual
/// (`sealedlinesx`) o que lo lleva más adentro (`otra::sealedlines`) es ajeno.
fn is_own(target: &str) -> bool {
    target
        .strip_prefix(OWN_TARGET)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with("::") || rest.starts_with('_'))
}

/// Ventana en la que se cuenta la ráfaga de cada punto de emisión. Es
/// deslizante: en ningún intervalo de esta duración, empiece cuando empiece,
/// se admiten más eventos de un punto que su límite.
const BURST_WINDOW: Duration = Duration::from_secs(1);

/// Convierte eventos y operaciones `tracing` en líneas normalizadas y seguras.
pub struct DiagnosticsLayer {
    sinks: Vec<Sink>,
    environment: &'static str,
    burst: u32,
    limiter: Mutex<Limiter>,
    /// Reloj monótono con el que se miden ventanas y duraciones.
    clock: Clock,
    /// Cuenta de lo que este registro pierde: es suya y de nadie más.
    monitor: Monitor,
}

/// Lectura del reloj monótono, con el que se miden ventanas y duraciones. La
/// capa no lo lee por su cuenta: quien la crea decide de dónde sale, y las
/// pruebas lo mueven sin esperar. La marca de tiempo de cada línea no sale de
/// aquí: es la hora de pared del sistema en el momento de escribirla.
pub type Clock = Arc<dyn Fn() -> Instant + Send + Sync>;

struct SpanData {
    fields: Map<String, Value>,
    started: Instant,
}

struct Collector<'a>(&'a mut Map<String, Value>);

impl Collector<'_> {
    fn put(&mut self, field: &Field, value: Value) {
        let name = field.name();
        let value = if name == "message" {
            match value {
                Value::String(text) => Value::String(sanitize_text(&text)),
                other => other,
            }
        } else {
            safe_value(name, value)
        };
        self.0.insert(name.to_owned(), value);
    }
}

impl Visit for Collector<'_> {
    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        self.put(field, Value::String(format!("{value:?}")));
    }
    fn record_str(&mut self, field: &Field, value: &str) {
        self.put(field, Value::String(value.to_owned()));
    }
    fn record_i64(&mut self, field: &Field, value: i64) {
        self.put(field, value.into());
    }
    fn record_u64(&mut self, field: &Field, value: u64) {
        self.put(field, value.into());
    }
    fn record_bool(&mut self, field: &Field, value: bool) {
        self.put(field, value.into());
    }
    fn record_f64(&mut self, field: &Field, value: f64) {
        self.put(field, value.into());
    }
}

fn component(target: &str) -> &str {
    target
        .rsplit_once("::")
        .map_or(target, |(_, component)| component)
}

impl DiagnosticsLayer {
    /// Capa que escribe en `sinks` con el nivel y los límites de `config`.
    pub fn new(sinks: Vec<Sink>, config: &Config) -> Self {
        Self::with_clock(sinks, config, Arc::new(Instant::now))
    }

    /// Como [`Self::new`], con el reloj que se le dé.
    pub fn with_clock(sinks: Vec<Sink>, config: &Config, clock: Clock) -> Self {
        Self::monitored(sinks, config, clock, Monitor::default())
    }

    /// Lo que esta capa lleva perdido, para consultarlo cuando ya esté
    /// instalada y no se tenga a mano.
    pub fn monitor(&self) -> Monitor {
        self.monitor.clone()
    }

    /// Capa que anota lo que pierde en `monitor`, que ya cuenta lo que
    /// pierden sus destinos.
    pub(crate) fn monitored(
        sinks: Vec<Sink>,
        config: &Config,
        clock: Clock,
        monitor: Monitor,
    ) -> Self {
        Self {
            sinks,
            environment: config.environment,
            burst: config.burst.max(1),
            limiter: Mutex::new(Limiter {
                windows: HashMap::new(),
                swept: clock(),
            }),
            clock,
            monitor,
        }
    }

    /// Límite de ráfaga por punto de emisión, sea un evento o el cierre de
    /// una operación. Anuncia antes los descartes que estuvieran pendientes,
    /// de cualquier punto, y dice si este se admite.
    fn admit(&self, callsite: Identifier) -> bool {
        let (admitted, dropped) = self.count(callsite);
        if dropped > 0 {
            self.notify_suppressed(dropped);
        }
        admitted
    }

    /// Cuenta un evento de `callsite`. Devuelve si se admite y cuántos
    /// eventos descartados quedan por notificar, de cualquier punto.
    fn count(&self, callsite: Identifier) -> (bool, u32) {
        let now = (self.clock)();
        // Un candado envenenado no debe detener la aplicación: se sigue usando.
        let mut limiter = self.limiter.lock().unwrap_or_else(|e| e.into_inner());
        let mut dropped = 0;
        // Una vez por ventana se recogen las ráfagas que ya pasaron, para que
        // un descarte se notifique aunque ese punto no vuelva a emitir.
        if now.duration_since(limiter.swept) >= BURST_WINDOW {
            limiter.swept = now;
            dropped = self.sweep(&mut limiter, Some(now));
        }
        let window = limiter.windows.entry(callsite).or_default();
        window.expire(now);
        let admitted = window.has_room(self.burst);
        if admitted {
            window.admitted.push_back(now);
        } else {
            window.dropped = window.dropped.saturating_add(1);
            self.monitor.count_suppressed();
        }
        (admitted, dropped)
    }

    /// Recoge los descartes de los puntos cuya ráfaga ya pasó en `now` (de
    /// todos si es `None`) y devuelve cuántos eventos son. Los puntos de
    /// emisión no se olvidan: son los del código, un número fijo.
    fn sweep(&self, limiter: &mut Limiter, now: Option<Instant>) -> u32 {
        let mut dropped = 0_u32;
        for window in limiter.windows.values_mut() {
            if let Some(now) = now {
                window.expire(now);
            }
            if now.is_none() || window.has_room(self.burst) {
                dropped = dropped.saturating_add(std::mem::take(&mut window.dropped));
            }
        }
        dropped
    }

    fn notify_suppressed(&self, dropped: u32) {
        let mut notice = Map::new();
        notice.insert("event_name".into(), "log.suppressed".into());
        notice.insert("suppressed".into(), dropped.into());
        notice.insert(
            "message".into(),
            "Eventos repetidos descartados por el límite de ráfaga".into(),
        );
        self.emit(Level::WARN, LOG_TARGET, notice);
    }

    fn emit(&self, level: Level, target: &str, mut fields: Map<String, Value>) {
        let timestamp = OffsetDateTime::now_utc()
            .format(&Rfc3339)
            .unwrap_or_default();
        fields.insert("timestamp".into(), timestamp.into());
        fields.insert("level".into(), level.as_str().into());
        fields.insert("service".into(), SERVICE.into());
        fields.insert("environment".into(), self.environment.into());
        fields.insert("component".into(), component(target).into());
        let mut json = None;
        let mut text = None;
        for sink in &self.sinks {
            let line = match sink.format {
                Format::Json => json.get_or_insert_with(|| render_json(&fields)),
                Format::Text => text.get_or_insert_with(|| render_text(&fields)),
            };
            // Un destino que falla no puede afectar a la operación en curso.
            if (sink.write)(line.as_bytes()).is_err() {
                self.monitor.count_write_failure();
            }
        }
    }
}

fn render_json(fields: &Map<String, Value>) -> String {
    let mut line = serde_json::to_string(fields).unwrap_or_default();
    line.push('\n');
    line
}

fn render_text(fields: &Map<String, Value>) -> String {
    const HEAD: [&str; 6] = [
        "timestamp",
        "level",
        "component",
        "event_name",
        "message",
        "service",
    ];
    let get = |key| fields.get(key).and_then(Value::as_str).unwrap_or("-");
    let mut line = format!(
        "{} {:5} {} {} {}",
        get("timestamp"),
        get("level"),
        get("component"),
        get("event_name"),
        get("message")
    );
    for (key, value) in fields {
        if !HEAD.contains(&key.as_str()) && key != "environment" {
            let _ = match value {
                Value::String(text) => write!(line, " {key}={text}"),
                other => write!(line, " {key}={other}"),
            };
        }
    }
    line.push('\n');
    line
}

/// El cierre de un span que se desenrolla es un fallo, aunque la operación no
/// haya podido registrar su resultado antes del pánico.
fn operation_close_level(fields: &mut Map<String, Value>, panicking: bool) -> Option<Level> {
    if panicking {
        fields.insert("outcome".into(), "error".into());
        Some(Level::ERROR)
    } else if fields.get("outcome").and_then(Value::as_str) == Some("error") {
        Some(Level::WARN)
    } else {
        None
    }
}

impl<S> Layer<S> for DiagnosticsLayer
where
    S: Subscriber + for<'a> LookupSpan<'a>,
{
    fn enabled(&self, metadata: &tracing::Metadata<'_>, _ctx: Context<'_, S>) -> bool {
        is_own(metadata.target())
    }

    fn on_new_span(&self, attrs: &Attributes<'_>, id: &Id, ctx: Context<'_, S>) {
        let Some(span) = ctx.span(id) else { return };
        let mut fields = Map::new();
        attrs.record(&mut Collector(&mut fields));
        span.extensions_mut().replace(SpanData {
            fields,
            started: (self.clock)(),
        });
    }

    fn on_record(&self, id: &Id, values: &Record<'_>, ctx: Context<'_, S>) {
        let Some(span) = ctx.span(id) else { return };
        if let Some(data) = span.extensions_mut().get_mut::<SpanData>() {
            values.record(&mut Collector(&mut data.fields));
        }
    }

    fn on_event(&self, event: &Event<'_>, ctx: Context<'_, S>) {
        let metadata = event.metadata();
        if !self.admit(metadata.callsite()) {
            return;
        }
        let mut fields = Map::new();
        if let Some(scope) = ctx.event_scope(event) {
            for span in scope.from_root() {
                if let Some(data) = span.extensions().get::<SpanData>() {
                    for key in ["operation", "correlation_id"] {
                        if let Some(value) = data.fields.get(key) {
                            fields.insert(key.into(), value.clone());
                        }
                    }
                }
            }
        }
        event.record(&mut Collector(&mut fields));
        self.emit(*metadata.level(), metadata.target(), fields);
    }

    /// Cada operación deja un único evento de cierre con resultado y
    /// duración. El cierre pasa por el límite de ráfaga de su punto de
    /// emisión, como cualquier evento: los de más se descartan y se cuentan.
    fn on_close(&self, id: Id, ctx: Context<'_, S>) {
        let Some(span) = ctx.span(&id) else { return };
        let Some(data) = span.extensions_mut().remove::<SpanData>() else {
            return;
        };
        if !data.fields.contains_key("operation") {
            return;
        }
        if !self.admit(span.metadata().callsite()) {
            return;
        }
        let mut fields = data.fields;
        let close_level = operation_close_level(&mut fields, std::thread::panicking());
        fields.insert("event_name".into(), "operation.completed".into());
        fields.insert("message".into(), "Operación terminada".into());
        let spent = (self.clock)().duration_since(data.started);
        let elapsed = u64::try_from(spent.as_millis()).unwrap_or(u64::MAX);
        fields.insert("duration_ms".into(), elapsed.into());
        fields.entry("outcome").or_insert_with(|| "ok".into());
        let level = close_level.unwrap_or(*span.metadata().level());
        self.emit(level, span.metadata().target(), fields);
    }
}

impl Drop for DiagnosticsLayer {
    /// Al cerrar el registro se notifica lo que aún estuviera descartado.
    fn drop(&mut self) {
        let dropped = {
            let mut limiter = self.limiter.lock().unwrap_or_else(|e| e.into_inner());
            self.sweep(&mut limiter, None)
        };
        if dropped > 0 {
            self.notify_suppressed(dropped);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::operation_close_level;
    use serde_json::{Map, Value};
    use tracing::Level;

    #[test]
    fn unwinding_closes_an_unfinished_operation_as_an_error() {
        let mut fields = Map::new();
        assert_eq!(operation_close_level(&mut fields, true), Some(Level::ERROR));
        assert_eq!(fields.get("outcome"), Some(&Value::String("error".into())));
    }

    #[test]
    fn a_recorded_error_remains_a_warning_and_success_keeps_its_span_level() {
        let mut failed = Map::new();
        failed.insert("outcome".into(), "error".into());
        assert_eq!(operation_close_level(&mut failed, false), Some(Level::WARN));

        let mut succeeded = Map::new();
        assert_eq!(operation_close_level(&mut succeeded, false), None);
        assert!(succeeded.is_empty());
    }
}
