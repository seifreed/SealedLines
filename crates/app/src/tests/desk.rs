//! Mesa de los casos de uso de intercambio: una fuente que ya emitió la
//! entrega inicial de un tramo de tres mensajes y el lector que la aceptó,
//! cada uno con su almacén en memoria, sobre los mismos archivos y reloj.
use super::bench::Bench;
use crate::{
    ExportResult, Mode, OperationId, Output,
    grant::{RequestPreview, grant_request},
    import::{
        Accepted, IncomingDelivery, OpenedExchange, accept_delivery, classify, open_exchange,
    },
    ports::{CaseIndex as _, Exchange, SourceStore, ViewerStore},
    request::make_request,
    test_support::{FakeClock, MemoryFiles, MemoryStore, internals},
};
use sealedlines_protocol::test_support::TestEntropy;
use std::path::Path;

/// Ruta de la entrega inicial que la mesa ya escribió.
pub(super) const INITIAL: &str = "/intercambio/inicial.slines";

pub(super) struct Desk {
    pub(super) source: MemoryStore,
    pub(super) viewer: MemoryStore,
    pub(super) files: MemoryFiles,
    pub(super) clock: FakeClock,
    pub(super) entropy: TestEntropy,
    /// Recibo del expediente que comparten.
    pub(super) id: String,
}

/// Recibo y salida de una exportación que quedó escrita.
pub(super) fn written(result: ExportResult) -> (String, OperationId) {
    let ExportResult::Written {
        receipt_id,
        operation_id,
    } = result
    else {
        panic!("La salida debe quedar escrita: {result:?}");
    };
    (receipt_id, operation_id)
}

impl Desk {
    /// La fuente entregó el tercer mensaje y el lector lo tiene a la vista.
    pub(super) fn new() -> Self {
        let mut bench = Bench::new();
        let (id, _) = written(bench.commit(Path::new(INITIAL)));
        let initial = bench.files.contents(Path::new(INITIAL)).unwrap();
        let mut viewer = MemoryStore::new(Mode::Viewer);
        assert_eq!(
            internals::accept_initial(&mut viewer, &initial).unwrap(),
            id
        );
        Self {
            source: bench.store,
            viewer,
            files: bench.files,
            clock: bench.clock,
            entropy: TestEntropy,
            id,
        }
    }
    /// Posición del recibo que ocupa el mensaje número `ordinal` del tramo.
    pub(super) fn position(&self, ordinal: u16) -> u16 {
        let source = self.source.load_source(&self.id).unwrap();
        source.position_of(ordinal)
    }
    pub(super) fn viewer_ports(&mut self) -> Exchange<'_, dyn ViewerStore> {
        Exchange {
            store: &mut self.viewer,
            files: &self.files,
            clock: &self.clock,
            entropy: &mut self.entropy,
        }
    }
    pub(super) fn source_ports(&mut self) -> Exchange<'_, dyn SourceStore> {
        Exchange {
            store: &mut self.source,
            files: &self.files,
            clock: &self.clock,
            entropy: &mut self.entropy,
        }
    }
    /// El lector pide el mensaje `ordinal` y guarda la petición en `path`.
    /// Devuelve la salida reservada y sus bytes.
    pub(super) fn ask(&mut self, ordinal: u16, path: &str) -> (OperationId, Vec<u8>) {
        let (id, position) = (self.id.clone(), self.position(ordinal));
        let output = Output::File(Path::new(path));
        let made = make_request(&mut self.viewer_ports(), &id, position, output).unwrap();
        let (_, operation_id) = written(made.result);
        let bytes = self.viewer.reserved(&id, &operation_id).unwrap();
        (operation_id, bytes)
    }
    /// La fuente abre una petición y ve lo que quedaría a la vista.
    pub(super) fn review(&self, request: &[u8]) -> RequestPreview {
        let incoming = classify(request.to_vec()).unwrap();
        match open_exchange(&self.source.open().any(), &self.clock, incoming) {
            Ok(OpenedExchange::Request(preview)) => *preview,
            Ok(OpenedExchange::Delivery(_)) => panic!("La fuente no abre entregas"),
            Err(error) => panic!("La petición debe abrirse: {error:?}"),
        }
    }
    /// La fuente concede una petición y escribe la ampliación en `path`.
    /// Devuelve sus bytes.
    pub(super) fn grant(&mut self, request: &[u8], path: &str, confirm_all: bool) -> Vec<u8> {
        let reviewed = self.review(request);
        let output = Output::File(Path::new(path));
        let id = self.id.clone();
        let result = grant_request(
            &mut self.source_ports(),
            &id,
            reviewed.preview,
            confirm_all,
            output,
        );
        written(result.unwrap().result);
        self.files.contents(Path::new(path)).unwrap()
    }
    /// El lector abre una entrega o una ampliación.
    pub(super) fn open(&self, bytes: &[u8]) -> IncomingDelivery {
        let incoming = classify(bytes.to_vec()).unwrap();
        match open_exchange(&self.viewer.open().any(), &self.clock, incoming) {
            Ok(OpenedExchange::Delivery(delivery)) => delivery,
            Ok(OpenedExchange::Request(_)) => panic!("El lector no abre peticiones"),
            Err(error) => panic!("La entrega debe abrirse: {error:?}"),
        }
    }
    /// El lector abre una entrega o una ampliación y la acepta.
    pub(super) fn accept(&mut self, bytes: &[u8]) -> Accepted {
        let delivery = self.open(bytes);
        accept_delivery(&mut self.viewer, &delivery).unwrap()
    }
}
