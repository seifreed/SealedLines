//! Banco de los casos de uso de la fuente: almacén, archivos y reloj, todo en memoria.
use crate::{
    ExportResult, Mode, OperationId, Output, ReservedOutput,
    initial::{commit_initial, preview_initial},
    ports::Exchange,
    retry::retry_export,
    test_support::{FakeClock, MemoryFiles, MemoryStore},
};
use sealedlines_protocol::{FrozenLine, SourceCase, SourcePreview};
use std::path::Path;

/// Almacén de la fuente, archivos y reloj, todo en memoria.
pub(super) struct Bench {
    pub(super) store: MemoryStore,
    pub(super) files: MemoryFiles,
    pub(super) clock: FakeClock,
}
/// Borrador ficticio de tres mensajes.
pub(super) fn three_lines() -> Vec<FrozenLine> {
    (1..=3)
        .map(|n| FrozenLine {
            alias: "A".into(),
            text: format!("Mensaje ficticio {n}"),
        })
        .collect()
}
impl Bench {
    pub(super) fn new() -> Self {
        Self {
            store: MemoryStore::new(Mode::Source),
            files: MemoryFiles::default(),
            clock: FakeClock::new(),
        }
    }
    pub(super) fn ports(&mut self) -> Exchange<'_> {
        Exchange {
            store: &mut self.store,
            files: &self.files,
            clock: &self.clock,
        }
    }
    /// Borrador ficticio de tres mensajes con la vista de entregar el tercero.
    pub(super) fn reviewed(&self) -> (SourceCase, SourcePreview) {
        preview_initial(&self.clock, three_lines(), "Destino ficticio".into(), &[3]).unwrap()
    }
    /// Emite la entrega inicial hacia `path`.
    pub(super) fn commit(&mut self, path: &Path) -> ExportResult {
        let (source, preview) = self.reviewed();
        commit_initial(
            &mut self.ports(),
            source,
            preview,
            Some(Output::File(path)),
            false,
        )
        .unwrap()
    }
    pub(super) fn retry(&mut self, id: &str, path: &Path) -> ExportResult {
        retry_export(
            &mut self.ports(),
            id,
            &OperationId::initial(),
            Some(Output::File(path)),
        )
        .unwrap()
    }
}
pub(super) fn pending_id(result: ExportResult) -> String {
    let ExportResult::Pending { receipt_id, .. } = result else {
        panic!("La salida debe quedar pendiente: {result:?}");
    };
    receipt_id
}
/// La salida inicial de un expediente, escrita o no.
pub(super) fn initial_output(written: bool) -> ReservedOutput {
    ReservedOutput {
        operation_id: OperationId::initial(),
        written,
    }
}
pub(super) fn written(id: &str) -> ExportResult {
    ExportResult::Written {
        receipt_id: id.into(),
        operation_id: OperationId::initial(),
    }
}
