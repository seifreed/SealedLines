//! Banco de los casos de uso de la fuente: almacén, archivos y reloj, todo en memoria.
use crate::{
    AppError, ExportResult, Mode, OperationId, Output, ReservedOutput,
    cases::Outcome,
    drafting::Drafting,
    initial::{commit_initial, preview_initial},
    ports::{AnyStore, Exchange, SourceStore},
    retry::retry_export,
    test_support::{FakeClock, MemoryFiles, MemoryStore},
};
use sealedlines_protocol::{
    FrozenLine, SourceCase, SourcePreview, VisibleLine, test_support::TestEntropy,
};
use std::path::Path;

/// Almacén de la fuente, archivos y reloj, todo en memoria.
pub(super) struct Bench {
    pub(super) store: MemoryStore,
    pub(super) files: MemoryFiles,
    pub(super) clock: FakeClock,
    pub(super) entropy: TestEntropy,
}
/// Posiciones a la vista de un tramo.
pub(super) fn revealed(lines: &[VisibleLine]) -> Vec<u16> {
    lines
        .iter()
        .filter_map(|line| match line {
            VisibleLine::Revealed { position, .. } => Some(*position),
            VisibleLine::Private { .. } => None,
        })
        .collect()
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
            entropy: TestEntropy,
        }
    }
    pub(super) fn ports(&mut self) -> Exchange<'_, dyn SourceStore> {
        Exchange {
            store: &mut self.store,
            files: &self.files,
            clock: &self.clock,
            entropy: &mut self.entropy,
        }
    }
    /// Borrador ficticio de tres mensajes con la vista de entregar el tercero.
    pub(super) fn reviewed(&mut self) -> (SourceCase, SourcePreview) {
        self.try_reviewed().unwrap()
    }
    /// Pide la vista de entregar el tercer mensaje del borrador ficticio.
    pub(super) fn try_reviewed(&mut self) -> Result<(SourceCase, SourcePreview), AppError> {
        let label = "Destino ficticio".into();
        preview_initial(&mut self.ports(), three_lines(), label, &[3])
    }
    /// Borrador ficticio de cuarenta mensajes con el texto más largo que se
    /// admite, con la vista de entregarlos todos: una entrega que no cabe en
    /// un envío por códigos.
    pub(super) fn reviewed_beyond_codes(&mut self) -> (SourceCase, SourcePreview) {
        let draft = (0..40)
            .map(|_| FrozenLine {
                alias: "A".into(),
                text: "x".repeat(sealedlines_protocol::TEXT_LIMIT),
            })
            .collect();
        let chosen: Vec<u16> = (1..=40).collect();
        let label = "Destino ficticio".into();
        preview_initial(&mut self.ports(), draft, label, &chosen).unwrap()
    }
    /// Emite la entrega inicial hacia `path`.
    pub(super) fn commit(&mut self, path: &Path) -> ExportResult {
        let (source, preview) = self.reviewed();
        self.issue(source, preview, Output::File(path), false)
            .unwrap()
    }
    /// [`commit_initial`] sobre el banco, con un trabajo previo cualquiera.
    pub(super) fn issue(
        &mut self,
        source: SourceCase,
        preview: SourcePreview,
        output: Output<'_>,
        confirm_all: bool,
    ) -> Result<ExportResult, AppError> {
        let mut drafting = Drafting::default();
        let mut ports = self.ports();
        commit_initial(
            &mut ports,
            &mut drafting,
            source,
            preview,
            output,
            confirm_all,
        )
        .resolved()
    }
    pub(super) fn retry(&mut self, id: &str, path: &Path) -> ExportResult {
        let mut ports = Exchange {
            store: &mut AnyStore::Source(&mut self.store),
            files: &self.files,
            clock: &self.clock,
            entropy: &mut self.entropy,
        };
        retry_export(&mut ports, id, &OperationId::initial(), Output::File(path))
            .resolved()
            .unwrap()
    }
}
/// Lo que resuelve un caso de uso, sin el expediente que devuelve con ello:
/// la mayoría de las pruebas solo miran el resultado.
pub(super) trait Resolved<R> {
    /// El resultado, o el rechazo.
    fn resolved(self) -> Result<R, AppError>;
}
impl<C, R> Resolved<R> for Result<Outcome<C, R>, AppError> {
    fn resolved(self) -> Result<R, AppError> {
        self.map(|outcome| outcome.result)
    }
}
/// Recibo de la entrega inicial que quedó pendiente: lo es de esa salida y
/// de ninguna otra.
pub(super) fn pending_id(result: ExportResult) -> String {
    let ExportResult::Pending {
        receipt_id,
        operation_id,
    } = result
    else {
        panic!("La salida debe quedar pendiente: {result:?}");
    };
    assert_eq!(operation_id, OperationId::initial());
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
