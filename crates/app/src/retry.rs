//! Salidas ya reservadas: volver a enseñarlas, exportarlas otra vez o
//! mostrarlas como códigos. Nunca se firma de nuevo. Qué salidas se pueden
//! exportar otra vez lo dice una sola regla, [`reissued`].
use super::{
    LOG_TARGET,
    cases::{AnyCase, Outcome},
    codes,
    error::AppError,
    export::{ExportResult, Output, Reserved, fits, publish},
    operation::OperationId,
    ports::{AnyStore, CaseIndex, CodeDrawer, Exchange, Mode},
};
use sealedlines_protocol::{
    Envelope, Error, Operation, SourceCase, ViewerCase, VisibleLine, codes::Matrix,
};

/// Lo que una salida reservada dejaría a la vista si se exporta otra vez.
pub enum RetryPreview {
    /// Petición del lector.
    Request {
        /// Posición que pide.
        position: u16,
    },
    /// Entrega de la fuente.
    Delivery {
        /// Tramo del expediente con solo esas posiciones a la vista.
        lines: Vec<VisibleLine>,
        /// Posiciones que la entrega revela.
        positions: Vec<u16>,
    },
}

/// Salida reservada lista para mostrarse como códigos.
pub struct ReservedCodes {
    /// Qué es la salida.
    pub kind: Operation,
    /// Tamaño de la salida, en bytes.
    pub size: usize,
    /// Un código por trama, en orden.
    pub frames: Vec<Matrix>,
}

/// Una salida reservada por este mismo almacén no supera sus comprobaciones:
/// fallo de integridad de datos propios, anotado una sola vez con el paso.
/// `mode` es el del almacén, cuando quien lo anota lo sabe.
fn outbox_mismatch(mode: impl Into<Option<Mode>>, step: &'static str, error: Error) -> Error {
    tracing::error!(
        target: LOG_TARGET,
        event_name = "delivery.retry_mismatch",
        mode = mode.into().map(Mode::name),
        step,
        error_code = error.code(),
        "La salida reservada no supera la comprobación con el estado del caso"
    );
    error
}

/// Expediente ya cargado, del modo que sea, prestado para preguntarle por
/// sus salidas.
#[derive(Clone, Copy)]
pub(crate) enum Loaded<'a> {
    /// El de la fuente.
    Source(&'a SourceCase),
    /// El del lector.
    Viewer(&'a ViewerCase),
}

/// Bytes que el expediente volvería a emitir ahora para esa salida, sin
/// firmar nada. Es la única regla de «exportar otra vez»: la proyección la
/// usa para ofrecerlo, la vista de consentimiento para enseñarse y la
/// exportación para escribir.
///
/// La fuente repite lo que firmó. El lector solo repite una petición que
/// sigue activa: ni cancelada, ni ya satisfecha, ni de un expediente cuyo
/// cotejo discrepa. Un rechazo es el estado del expediente, no un fallo: no
/// deja constancia.
pub(crate) fn reissued<'a>(
    case: Loaded<'a>,
    operation_id: &OperationId,
) -> Result<&'a [u8], Error> {
    match case {
        Loaded::Source(source) => source.retry_export(operation_id.answered_request()),
        Loaded::Viewer(viewer) => viewer.retry_request(operation_id.as_str()),
    }
}

/// La salida reservada es exactamente la que el expediente volvería a emitir
/// ahora. Que no lo sea, cuando el expediente sí la emitiría, es un fallo de
/// integridad de datos propios.
///
/// Que el expediente no la emita es, en el lector, su estado: la petición
/// se canceló o ya se satisfizo, y no consta. La fuente no deja de emitir lo
/// que firmó: una salida reservada que su expediente no reconoce solo puede
/// ser daño propio, y consta igual que la que no coincide.
fn check_reissue(
    case: Loaded<'_>,
    operation_id: &OperationId,
    bytes: &[u8],
) -> Result<(), AppError> {
    let (mode, differs) = match case {
        Loaded::Source(_) => (Mode::Source, Error::Profile),
        Loaded::Viewer(_) => (Mode::Viewer, Error::RequestMismatch),
    };
    let expected = reissued(case, operation_id).map_err(|error| match mode {
        Mode::Source => outbox_mismatch(mode, "state", error),
        Mode::Viewer => error,
    })?;
    if expected == bytes {
        return Ok(());
    }
    Err(outbox_mismatch(mode, "state", differs).into())
}

/// Posición que pide la petición reservada por el lector. Que lo guardado no
/// sea un documento, o no sea una petición, es un fallo de integridad.
fn reserved_position(bytes: &[u8]) -> Result<u16, Error> {
    let mismatch = |step, error| outbox_mismatch(Mode::Viewer, step, error);
    Envelope::read(bytes)
        .map_err(|e| mismatch("document", e))?
        .slot()
        .ok_or_else(|| mismatch("slot", Error::Format))
}

/// Exporta otra vez una salida reservada, solo si es exactamente la que el
/// expediente volvería a emitir. Devuelve el expediente con el que lo
/// comprobó: exportar otra vez no lo cambia.
pub fn retry_export(
    ports: &mut Exchange<'_, AnyStore<'_>>,
    id: &str,
    operation_id: &OperationId,
    output: Output<'_>,
) -> Result<Outcome<AnyCase, ExportResult>, AppError> {
    let bytes = ports.store.index().reserved(id, operation_id)?;
    fits(output, bytes.len())?;
    let case: AnyCase = match &*ports.store {
        AnyStore::Viewer(store) => {
            let case = store.load_viewer(id)?;
            reserved_position(&bytes)?;
            check_reissue(Loaded::Viewer(&case), operation_id, &bytes)?;
            case.into()
        }
        AnyStore::Source(store) => {
            let case = store.load_source(id)?;
            check_reissue(Loaded::Source(&case), operation_id, &bytes)?;
            case.into()
        }
    };
    let reserved = Reserved {
        receipt_id: id,
        operation_id,
        bytes: &bytes,
    };
    let result = publish(ports.store.index_mut(), ports.files, &reserved, output);
    Ok(Outcome { case, result })
}

/// Vuelve a leer una salida reservada antes de exportarla otra vez, con la
/// misma regla que después aplica [`retry_export`]: lo que no se va a poder
/// exportar se rechaza aquí, antes de enseñar la vista de consentimiento y
/// de preguntar dónde guardar. La reservó este almacén: si no supera sus
/// propias comprobaciones es un fallo de integridad, anotado una vez.
pub fn preview_retry(
    store: &AnyStore<'_>,
    id: &str,
    operation_id: &OperationId,
) -> Result<RetryPreview, AppError> {
    let bytes = store.index().reserved(id, operation_id)?;
    let mode = store.mode();
    match store {
        AnyStore::Viewer(store) => {
            let position = reserved_position(&bytes)?;
            let viewer = store.load_viewer(id)?;
            check_reissue(Loaded::Viewer(&viewer), operation_id, &bytes)?;
            Ok(RetryPreview::Request { position })
        }
        // Entrega reservada, comprobada otra vez con la clave del propio
        // expediente. La guardó este almacén: su rechazo no es un aviso.
        AnyStore::Source(store) => {
            let envelope =
                Envelope::read(&bytes).map_err(|e| outbox_mismatch(mode, "document", e))?;
            let source = store.load_source(id)?;
            let verified = source
                .verify_reserved(&envelope)
                .map_err(|e| outbox_mismatch(mode, "verify", e))?;
            check_reissue(Loaded::Source(&source), operation_id, &bytes)?;
            let positions = verified.positions();
            Ok(RetryPreview::Delivery {
                lines: source.span_with(&positions),
                positions,
            })
        }
    }
}

/// Bytes exactos de una salida reservada, como códigos para la cámara del
/// otro equipo. No escribe ningún archivo ni la marca como escrita.
///
/// No aplica [`reissued`]: dibuja lo que consta en el almacén sin mirar el
/// expediente. Vale para una salida recién reservada, que es para lo que se
/// usa; para volver a sacar una antigua, quien llama pasa antes por
/// [`preview_retry`], que sí rechaza una petición cancelada o ya satisfecha.
///
/// Lo que consta lo reservó este almacén: que no sea un sobre es un fallo de
/// integridad de datos propios, y consta como el de las demás salidas
/// reservadas. Aquí no se sabe de qué modo es el almacén, y no se dice.
pub fn reserved_codes(
    store: &dyn CaseIndex,
    drawer: &dyn CodeDrawer,
    id: &str,
    operation_id: &OperationId,
) -> Result<ReservedCodes, AppError> {
    let bytes = store.reserved(id, operation_id)?;
    let frames = codes::draw(drawer, &bytes)?;
    let kind = Envelope::read(&bytes)
        .map_err(|e| outbox_mismatch(None, "document", e))?
        .kind();
    Ok(ReservedCodes {
        kind,
        size: bytes.len(),
        frames,
    })
}
