//! Entrada: leer archivos elegidos por la persona, interpretar un sobre de
//! intercambio y aceptar una entrega en el almacén del lector.
use super::{
    LOG_TARGET,
    error::{AppError, INPUT_CODE},
    grant::{RequestPreview, accept_grant, check_grant, preview_request},
    initial::accept_initial,
    ports::{CaseStore, Clock, ExchangeFiles, Mode, ReadStep},
};
pub use sealedlines_protocol::DeliveryKind;
use sealedlines_protocol::{
    DELIVERY_LIMIT, Envelope, Error, ImportResult, Operation,
    transcript::{INPUT_LIMIT, ImportError, ImportSession},
    verify_initial,
};
use std::path::Path;

/// Sobre de intercambio ya leído, venga de un archivo o de la cámara.
pub struct Incoming {
    envelope: Envelope,
    bytes: Vec<u8>,
}
impl Incoming {
    /// Operación que declara el sobre.
    pub fn kind(&self) -> Operation {
        self.envelope.kind()
    }
    /// Tamaño del sobre, en bytes.
    pub fn size(&self) -> usize {
        self.bytes.len()
    }
    /// El sobre ya leído.
    pub(super) fn envelope(&self) -> &Envelope {
        &self.envelope
    }
    /// Los bytes tal como llegaron.
    pub(super) fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

/// Entrega o ampliación comprobada, a la espera de que el lector la acepte.
pub struct IncomingDelivery {
    /// Recibo al que pertenece.
    pub receipt_id: String,
    /// Posiciones que revela.
    pub positions: Vec<u16>,
    /// Entrega inicial o ampliación.
    pub kind: DeliveryKind,
    /// Bytes exactos del sobre.
    pub bytes: Vec<u8>,
}

/// Entrega aceptada e incorporada al almacén del lector.
pub struct Accepted {
    /// Si la entrega cambió el expediente o ya estaba incorporada.
    pub result: ImportResult,
    /// Posiciones que añade la entrega si se acaba de aplicar.
    pub added: Vec<u16>,
}

/// Lee un archivo de intercambio elegido por la persona, acotado al tamaño
/// máximo de una entrega.
pub fn read_exchange(files: &dyn ExchangeFiles, path: &Path) -> Result<Vec<u8>, AppError> {
    read_bounded(files, path, DELIVERY_LIMIT)
}
/// Lee una conversación exportada. La extensión decide la fuente: `.txt`
/// para WhatsApp y `.json` para un chat de Telegram Desktop.
pub(crate) fn read_transcript(
    files: &dyn ExchangeFiles,
    path: &Path,
) -> Result<ImportSession, AppError> {
    let extension = path.extension().and_then(|e| e.to_str());
    let telegram = extension.is_some_and(|e| e.eq_ignore_ascii_case("json"));
    if !telegram && !extension.is_some_and(|e| e.eq_ignore_ascii_case("txt")) {
        tracing::warn!(
            target: LOG_TARGET,
            event_name = "file.read_rejected",
            reason = "extension",
            error_code = ImportError::Input.code(),
            "Archivo de conversación rechazado por su extensión"
        );
        return Err(ImportError::Input.into());
    }
    let bytes = read_bounded(files, path, INPUT_LIMIT).map_err(|error| match error {
        AppError::Protocol(Error::Limit) => AppError::Import(ImportError::Size),
        AppError::Input => AppError::Import(ImportError::Input),
        other => other,
    })?;
    Ok(if telegram {
        ImportSession::parse_telegram(&bytes)?
    } else {
        ImportSession::parse(&bytes)?
    })
}
/// Lee un archivo de entrada acotado y deja el único registro del resultado:
/// solo el motivo, el tipo de error de E/S y el límite.
pub(crate) fn read_bounded(
    files: &dyn ExchangeFiles,
    path: &Path,
    limit: usize,
) -> Result<Vec<u8>, AppError> {
    let bytes = files.read(path, limit).map_err(|failure| {
        let (error, code) = if failure.step == ReadStep::Limit {
            (Error::Limit.into(), Error::Limit.code())
        } else {
            (AppError::Input, INPUT_CODE)
        };
        tracing::warn!(
            target: LOG_TARGET,
            event_name = "file.read_rejected",
            reason = failure.step.name(),
            limit,
            error_code = code,
            error_type = failure.kind.map(tracing::field::debug),
            "Archivo de entrada rechazado"
        );
        error
    })?;
    tracing::debug!(
        target: LOG_TARGET,
        event_name = "file.read",
        bytes = bytes.len(),
        "Archivo de entrada leído"
    );
    Ok(bytes)
}

/// Interpreta los bytes de un archivo de intercambio como sobre.
pub fn classify(bytes: Vec<u8>) -> Result<Incoming, AppError> {
    let envelope = Envelope::read(&bytes)?;
    Ok(Incoming { envelope, bytes })
}

/// Archivo de intercambio abierto y comprobado, a la espera de la decisión.
pub enum OpenedExchange {
    /// La fuente abrió una petición de uno de sus expedientes.
    Request(Box<RequestPreview>),
    /// El lector abrió una entrega inicial o una ampliación.
    Delivery(IncomingDelivery),
}

/// Abre un archivo de intercambio con el almacén abierto. Es la única regla
/// de qué abre cada modo: la fuente, peticiones; el lector, entregas y
/// ampliaciones. Lo comprueba sin incorporar ni decidir nada.
pub fn open_exchange(
    store: &dyn CaseStore,
    clock: &dyn Clock,
    incoming: Incoming,
) -> Result<OpenedExchange, AppError> {
    match (store.mode(), DeliveryKind::of(incoming.kind())) {
        (Mode::Source, None) => {
            let request = preview_request(store, clock, &incoming)?;
            Ok(OpenedExchange::Request(Box::new(request)))
        }
        (Mode::Viewer, Some(kind)) => {
            open_delivery(store, incoming, kind).map(OpenedExchange::Delivery)
        }
        (mode, _) => {
            tracing::warn!(
                target: LOG_TARGET,
                event_name = "exchange.kind_rejected",
                mode = mode.name(),
                kind = incoming.kind().as_str(),
                bytes = incoming.size(),
                "El tipo de archivo no corresponde a este modo"
            );
            Err(AppError::ExchangeKind(mode))
        }
    }
}

/// Entrega inicial o ampliación de un expediente guardado: la comprueba sin
/// incorporarla.
fn open_delivery(
    store: &dyn CaseStore,
    incoming: Incoming,
    kind: DeliveryKind,
) -> Result<IncomingDelivery, AppError> {
    let (receipt_id, positions) = match kind {
        DeliveryKind::Initial => {
            let verified = verify_initial(&incoming.bytes)?;
            (verified.receipt_id().to_owned(), verified.positions())
        }
        DeliveryKind::Grant => check_grant(store, &incoming.envelope, &incoming.bytes)?,
    };
    Ok(IncomingDelivery {
        receipt_id,
        positions,
        kind,
        bytes: incoming.bytes,
    })
}

/// Incorpora al almacén del lector una entrega ya revisada. Lo que añade
/// son las posiciones que revela, si de verdad cambió el expediente: una
/// entrega ya incorporada, inicial o ampliación, no añade nada.
pub fn accept_delivery(
    store: &mut dyn CaseStore,
    delivery: &IncomingDelivery,
) -> Result<Accepted, AppError> {
    let result = match delivery.kind {
        DeliveryKind::Initial => accept_initial(store, &delivery.bytes)?,
        DeliveryKind::Grant => accept_grant(store, &delivery.receipt_id, &delivery.bytes)?,
    };
    let added = match result {
        ImportResult::Applied => delivery.positions.clone(),
        ImportResult::AlreadyApplied => Vec::new(),
    };
    Ok(Accepted { result, added })
}
