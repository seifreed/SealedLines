//! Lo que consta reservado en el almacén y no es lo que debería: dibujarlo
//! como códigos es un fallo de integridad de datos propios, y se dice.
use crate::{
    AppError, Mode, OperationId, Reservation,
    ports::{CodeDrawer, SourceStore as _},
    retry::reserved_codes,
    test_support::MemoryStore,
};
use sealedlines_diagnostics::testing::{capture, named};
use sealedlines_protocol::{
    Decision, Error, FrozenLine, Operation, SourceCase,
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
