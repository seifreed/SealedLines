//! Entrada: leer archivos elegidos por la persona, interpretar un sobre de
//! intercambio y aceptar una entrega en el almacén del lector.
use super::{
    LOG_TARGET,
    error::{AppError, Malformed},
    grant::{accept_grant, check_grant, delivery_payload, granted_positions},
    initial::accept_initial,
    ports::{CaseStore, ExchangeFiles, Mode, ReadStep},
};
use sealedlines_protocol::{
    DELIVERY_LIMIT, Document, Error, ImportResult, Operation, read_document,
    transcript::{INPUT_LIMIT, ImportError, ImportSession},
    verify_initial,
};
use serde_json::Value;
use std::path::Path;

/// Sobre de intercambio ya leído, venga de un archivo o de la cámara.
pub struct Incoming {
    kind: Option<Operation>,
    envelope: Value,
    bytes: Vec<u8>,
}
impl Incoming {
    /// Tipo que declara el sobre; `None` si este lector no lo conoce.
    pub fn kind(&self) -> Option<Operation> {
        self.kind
    }
    /// Tamaño del sobre, en bytes.
    pub fn size(&self) -> usize {
        self.bytes.len()
    }
    /// El sobre es de un tipo que el modo dado abre: la fuente, peticiones;
    /// el lector, entregas y ampliaciones.
    pub fn belongs_to(&self, mode: Mode) -> bool {
        match (mode, self.kind) {
            (_, None) => false,
            (Mode::Source, Some(kind)) => kind == Operation::Request,
            (Mode::Viewer, Some(kind)) => kind != Operation::Request,
        }
    }
    pub(super) fn envelope(&self) -> &Value {
        &self.envelope
    }
    pub(super) fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

/// Entrega o ampliación comprobada, a la espera de que el lector la acepte.
pub struct IncomingDelivery {
    pub receipt_id: String,
    /// Posiciones que revela.
    pub positions: Vec<u16>,
    pub initial: bool,
    pub bytes: Vec<u8>,
}

/// Entrega aceptada e incorporada al almacén del lector.
pub struct Accepted {
    pub result: ImportResult,
    /// Posiciones que añade una ampliación recién aplicada.
    pub added: Vec<u16>,
}

/// Lee un archivo de intercambio elegido por la persona, acotado al tamaño
/// máximo de una entrega.
pub fn read_exchange(files: &dyn ExchangeFiles, path: &Path) -> Result<Vec<u8>, AppError> {
    read_bounded(files, path, DELIVERY_LIMIT)
}
/// Lee una conversación exportada. La extensión decide la fuente: `.txt`
/// para WhatsApp y `.json` para un chat de Telegram Desktop.
pub fn read_transcript(files: &dyn ExchangeFiles, path: &Path) -> Result<ImportSession, AppError> {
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
pub fn read_bounded(
    files: &dyn ExchangeFiles,
    path: &Path,
    limit: usize,
) -> Result<Vec<u8>, AppError> {
    let bytes = files.read(path, limit).map_err(|failure| {
        let error = if failure.step == ReadStep::Limit {
            Error::Limit.into()
        } else {
            AppError::Input
        };
        tracing::warn!(
            target: LOG_TARGET,
            event_name = "file.read_rejected",
            reason = failure.step.name(),
            limit,
            error_code = error.code(),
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
    let envelope = read_document(Document::Envelope, &bytes)?;
    let kind = envelope["kind"].as_str().ok_or(Malformed::Format)?;
    Ok(Incoming {
        kind: Operation::parse(kind),
        envelope,
        bytes,
    })
}

/// Archivo de intercambio abierto en modo lector: una entrega inicial o una
/// ampliación de un expediente guardado. Lo comprueba sin incorporarlo.
pub fn open_delivery(
    store: &dyn CaseStore,
    incoming: Incoming,
) -> Result<IncomingDelivery, AppError> {
    let (receipt_id, positions, initial) = match incoming.kind {
        Some(Operation::Initial) => {
            let verified = verify_initial(&incoming.bytes)?;
            (verified.receipt_id().to_owned(), verified.positions(), true)
        }
        Some(Operation::Grant) => {
            let (id, positions) = check_grant(store, &incoming.envelope, &incoming.bytes)?;
            (id, positions, false)
        }
        Some(Operation::Request) | None => return Err(AppError::ExchangeKind(Mode::Viewer)),
    };
    Ok(IncomingDelivery {
        receipt_id,
        positions,
        initial,
        bytes: incoming.bytes,
    })
}

/// Incorpora al almacén del lector una entrega ya revisada.
pub fn accept_delivery(
    store: &mut dyn CaseStore,
    delivery: &IncomingDelivery,
) -> Result<Accepted, AppError> {
    if delivery.initial {
        accept_initial(store, &delivery.bytes)?;
        return Ok(Accepted {
            result: ImportResult::Applied,
            added: Vec::new(),
        });
    }
    let result = accept_grant(store, &delivery.receipt_id, &delivery.bytes)?;
    let added = if result == ImportResult::Applied {
        let envelope = read_document(Document::Envelope, &delivery.bytes)?;
        granted_positions(&delivery_payload(&envelope)?)?
    } else {
        Vec::new()
    };
    Ok(Accepted { result, added })
}
