//! Lo que consta reservado en el almacén y no es lo que debería: dibujarlo
//! como códigos es un fallo de integridad de datos propios, y se dice.
use crate::{
    AppError, Mode, OperationId, Output, Reservation, ReservedOutput, VaultError,
    ports::{AnyStore, CaseEntry, CaseIndex, CodeDrawer, Exchange, SourceStore, ViewerStore},
    retry::{preview_retry, reserved_codes, retry_export},
    test_support::{FakeClock, MemoryFiles, MemoryStore},
};
use sealedlines_diagnostics::testing::{capture, named};
use sealedlines_protocol::{
    Decision, Error, FrozenLine, Operation, SourceCase, ViewerCase,
    codes::{CodeError, Matrix},
    test_support::{SystemTimed as _, TestEntropy},
};

/// Dibuja cada trama como un código de un solo módulo.
struct OneModule;
impl CodeDrawer for OneModule {
    fn draw(&self, _frame: &[u8]) -> Result<Matrix, CodeError> {
        Ok(Matrix {
            size: 1,
            dark: vec![true],
        })
    }
}

/// Almacén de la fuente con un expediente ficticio y, reservados como su
/// entrega inicial, esos bytes.
fn store_reserving(bytes: &[u8]) -> (MemoryStore, String) {
    let line = FrozenLine {
        alias: "A".into(),
        text: "Mensaje ficticio".into(),
    };
    let mut case =
        SourceCase::new_v2(vec![line], "Destino ficticio".into(), &mut TestEntropy).unwrap();
    let preview = case.preview_initial_now(&[case.position_of(1)]).unwrap();
    let approve = Decision::Approve { confirm_all: true };
    case.decide_now(preview, approve).unwrap();
    let mut store = MemoryStore::new(Mode::Source);
    let reservation = Reservation {
        operation_id: &OperationId::initial(),
        kind: Operation::Initial,
        bytes,
    };
    store.save_source(&case, Some(reservation)).unwrap();
    (store, case.receipt_id().to_owned())
}

/// Una salida reservada que no es un sobre no se dibuja como si lo fuera:
/// es un fallo de integridad, con un único error que dice el paso y no dice
/// de qué modo es el almacén, porque aquí no se sabe.
#[test]
fn reserved_output_that_is_not_an_envelope_is_an_integrity_error_when_drawn() {
    let (store, id) = store_reserving(b"{\"no\":\"es un sobre\"}");
    let (result, events) =
        capture(|| reserved_codes(&store, &OneModule, &id, &OperationId::initial()).map(|_| ()));
    assert_eq!(result, Err(AppError::Protocol(Error::Format)));
    let mismatch = named(&events, "delivery.retry_mismatch");
    assert_eq!(mismatch.len(), 1);
    assert_eq!(mismatch[0]["level"], "ERROR");
    assert_eq!(mismatch[0]["step"], "document");
    assert_eq!(mismatch[0]["error_code"], "PROTO_FORMAT");
    assert!(mismatch[0].get("mode").is_none(), "{:?}", mismatch[0]);
    let errors = events.iter().filter(|event| event["level"] == "ERROR");
    assert_eq!(errors.count(), 1);
}

/// Dibujante que no puede dibujar nada.
struct NoDrawer;
impl CodeDrawer for NoDrawer {
    fn draw(&self, _frame: &[u8]) -> Result<Matrix, CodeError> {
        Err(CodeError::TooLarge)
    }
}

/// Si la salida no se puede dibujar, eso es lo que se dice: no se llega a
/// mirar qué es, ni se anota un fallo de integridad que nadie ha comprobado.
#[test]
fn reserved_output_that_cannot_be_drawn_is_said_before_reading_what_it_is() {
    let (store, id) = store_reserving(b"{\"no\":\"es un sobre\"}");
    let (result, events) =
        capture(|| reserved_codes(&store, &NoDrawer, &id, &OperationId::initial()).map(|_| ()));
    assert_eq!(result, Err(AppError::Codes(CodeError::TooLarge)));
    assert!(named(&events, "delivery.retry_mismatch").is_empty());
}

/// Almacén que guarda lo que se le reserva y no deja cargar ningún
/// expediente, como uno cuyo expediente está dañado bajo una salida intacta.
struct Unloadable(MemoryStore);
impl CaseIndex for Unloadable {
    fn list_cases(&self, page: usize) -> Result<Vec<CaseEntry>, VaultError> {
        self.0.list_cases(page)
    }
    fn contains_case(&self, id: &str) -> Result<bool, VaultError> {
        self.0.contains_case(id)
    }
    fn delete_case(&mut self, id: &str) -> Result<(), VaultError> {
        self.0.delete_case(id)
    }
    fn reserved(&self, id: &str, operation_id: &OperationId) -> Result<Vec<u8>, VaultError> {
        self.0.reserved(id, operation_id)
    }
    fn mark_written(&mut self, id: &str, operation_id: &OperationId) -> Result<(), VaultError> {
        self.0.mark_written(id, operation_id)
    }
    fn outputs(&self, id: &str) -> Result<Vec<ReservedOutput>, VaultError> {
        self.0.outputs(id)
    }
}
impl SourceStore for Unloadable {
    fn label_in_use(&self, label: &str) -> Result<bool, VaultError> {
        self.0.label_in_use(label)
    }
    fn load_source(&self, _id: &str) -> Result<SourceCase, VaultError> {
        Err(VaultError::Open)
    }
    fn save_source(
        &mut self,
        case: &SourceCase,
        reservation: Option<Reservation<'_>>,
    ) -> Result<(), VaultError> {
        self.0.save_source(case, reservation)
    }
}
impl ViewerStore for Unloadable {
    fn load_viewer(&self, _id: &str) -> Result<ViewerCase, VaultError> {
        Err(VaultError::Open)
    }
    fn save_viewer(
        &mut self,
        case: &ViewerCase,
        reservation: Option<Reservation<'_>>,
    ) -> Result<(), VaultError> {
        self.0.save_viewer(case, reservation)
    }
}

/// Antes de enseñar una salida reservada se lee lo que consta de ella, y
/// después se carga su expediente: lo que no es un sobre es un fallo de
/// integridad de la salida, se pueda o no cargar el expediente. Al
/// exportarla, el lector carga antes su expediente: si no puede, es el
/// almacén el que falla, y de la salida no se dice nada.
#[test]
fn reserved_output_and_its_case_are_looked_at_in_their_order() {
    let (store, id) = store_reserving(b"{\"no\":\"es un sobre\"}");
    let operation_id = OperationId::initial();
    let mut broken = Unloadable(store);
    // El paso de cada fallo de integridad anotado.
    let mismatch_steps = |events: &[_]| -> Vec<String> {
        named(events, "delivery.retry_mismatch")
            .iter()
            .map(|event| event["step"].as_str().unwrap_or_default().to_owned())
            .collect()
    };
    for viewer in [false, true] {
        let store = if viewer {
            AnyStore::Viewer(&mut broken)
        } else {
            AnyStore::Source(&mut broken)
        };
        let (preview, events) = capture(|| preview_retry(&store, &id, &operation_id).map(|_| ()));
        assert_eq!(preview, Err(AppError::Protocol(Error::Format)), "{viewer}");
        assert_eq!(mismatch_steps(&events), ["document"], "{viewer}");
    }
    let (files, clock) = (MemoryFiles::default(), FakeClock::new());
    let mut store = AnyStore::Viewer(&mut broken);
    let mut ports = Exchange {
        store: &mut store,
        files: &files,
        clock: &clock,
        entropy: &mut TestEntropy,
    };
    let (exported, events) =
        capture(|| retry_export(&mut ports, &id, &operation_id, Output::Codes).map(|_| ()));
    assert_eq!(exported, Err(AppError::Vault(VaultError::Open)));
    assert!(mismatch_steps(&events).is_empty());
}
