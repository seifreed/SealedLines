//! Lo que el expediente de lectura no hace sin azar, y las comprobaciones
//! que repite aunque el esquema de la entrega ya las garantice: si el esquema
//! se relajara, una ampliación sin petición o sin líneas seguiría sin entrar.
use super::*;
use crate::{Entropy, EntropyUnavailable, test_support::TestEntropy};

/// Fuente de la que el sistema no entrega nada.
struct Unavailable;
impl Entropy for Unavailable {
    fn fill(&mut self, _bytes: &mut [u8]) -> Result<(), EntropyUnavailable> {
        Err(EntropyUnavailable)
    }
}

/// Sin azar no hay identificador y sin identificador no hay petición: el
/// expediente queda como estaba y la posición se puede pedir después.
#[test]
fn request_without_entropy_fails_and_leaves_the_case_as_it_was() {
    let mut case = case();
    let before = case.snapshot().unwrap();
    let (result, events) = capture(|| case.make_request(2, &mut Unavailable));
    assert_eq!(result, Err(Error::Internal));
    let failed = named(&events, "request.failed");
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0]["level"], "ERROR");
    assert_eq!(failed[0]["step"], "request_id");
    assert_eq!(failed[0]["error_code"], "PROTO_INTERNAL");
    assert!(named(&events, "request.prepared").is_empty());
    assert_eq!(*case.snapshot().unwrap(), *before);
    assert!(case.make_request(2, &mut TestEntropy).is_ok());
}

/// El expediente que espera la ampliación del ejemplo y esa ampliación ya
/// verificada.
fn awaited_grant() -> (ViewerCase, VerifiedDelivery) {
    let case = case_awaiting_grant();
    let envelope = Envelope::read(GRANT).unwrap();
    let grant = verify(&envelope, DeliveryKind::Grant, &case.key, Origin::External).unwrap();
    (case, grant)
}

/// La ampliación no entra: un único aviso con ese motivo y nada cambia.
fn assert_not_incorporated(
    mut case: ViewerCase,
    grant: VerifiedDelivery,
    reason: &str,
    error: Error,
) {
    let (result, events) = capture(|| case.extend_with(grant, GRANT, Origin::External));
    assert_eq!(result, Err(error));
    let rejected = named(&events, "delivery.rejected");
    assert_eq!(rejected.len(), 1, "{reason}");
    assert_eq!(rejected[0]["level"], "WARN");
    assert_eq!(rejected[0]["reason"], reason);
    assert_eq!(rejected[0]["error_code"], error.code());
    assert_eq!(
        rejected[0]["message"],
        "Entrega no incorporada al expediente"
    );
    assert_eq!(revealed(&case), [3]);
    assert_eq!(case.revision(), 0);
}

#[test]
fn verified_example_grant_is_incorporated_as_it_is() {
    let (mut case, grant) = awaited_grant();
    assert_eq!(case.extend_with(grant, GRANT, Origin::External), Ok(()));
    assert_eq!(revealed(&case), [2, 3]);
}

#[test]
fn grant_that_answers_no_request_is_not_incorporated() {
    let (case, mut grant) = awaited_grant();
    grant.request_id = None;
    assert_not_incorporated(case, grant, "request_id", Error::RequestMismatch);
}

#[test]
fn grant_that_reveals_nothing_is_not_incorporated() {
    let (case, mut grant) = awaited_grant();
    grant.lines.clear();
    assert_not_incorporated(case, grant, "positions", Error::Profile);
}

/// Una petición satisfecha deja de esperar: otra ampliación que responda a
/// la misma, aunque sea auténtica, no vuelve a entrar.
#[test]
fn second_grant_for_a_satisfied_request_is_not_incorporated() {
    let (mut case, grant) = awaited_grant();
    let (_, again) = awaited_grant();
    assert_eq!(case.extend_with(grant, GRANT, Origin::External), Ok(()));
    let (result, events) = capture(|| case.extend_with(again, GRANT, Origin::External));
    assert_eq!(result, Err(Error::RequestMismatch));
    assert_eq!(named(&events, "delivery.rejected")[0]["reason"], "request");
    assert_eq!(case.revision(), 1);
}

/// Solo se vuelve a exportar una petición que este expediente hizo y que
/// sigue activa: ni un identificador desconocido, ni una posición sin pedir,
/// ni una petición cancelada, ni una que ya se satisfizo.
#[test]
fn only_an_active_request_of_this_case_is_exported_again() {
    let mut case = case();
    let unknown = "00000000-0000-4000-8000-000000000009";
    assert_eq!(case.retry_request(unknown), Err(Error::RequestMismatch));
    assert_eq!(case.request_id(2), Err(Error::RequestMismatch));
    let request = case.make_request(2, &mut TestEntropy).unwrap();
    let id = case.request_id(2).unwrap().to_owned();
    assert_eq!(case.retry_request(&id), Ok(request.as_slice()));
    case.cancel_request(2).unwrap();
    assert_eq!(case.retry_request(&id), Err(Error::RequestMismatch));
    assert_eq!(case.request_id(2), Err(Error::RequestMismatch));
}

/// Una petición satisfecha sigue activa: lo único que impide exportarla de
/// nuevo es que su posición ya está a la vista.
#[test]
fn satisfied_request_is_not_exported_again() {
    let mut case = case();
    case.requests.insert(
        2,
        ContextRequest {
            id: example_request_id(),
            envelope: REQUEST.to_vec(),
            active: true,
        },
    );
    case.pending.insert(example_request_id(), 2);
    assert_eq!(case.retry_request(&example_request_id()), Ok(REQUEST));
    assert_eq!(
        case.apply(GRANT, Origin::External),
        Ok(ImportResult::Applied)
    );
    assert_eq!(case.request_states(), [(2, RequestState::Satisfied)]);
    assert_eq!(
        case.retry_request(&example_request_id()),
        Err(Error::AlreadyExposed)
    );
    assert_eq!(case.request_id(2), Err(Error::AlreadyExposed));
}

/// Mientras el cotejo discrepe, la petición hecha antes tampoco se exporta
/// de nuevo; cotejado bien, vuelve a poder exportarse.
#[test]
fn request_of_a_case_whose_comparison_differs_is_not_exported_again() {
    let mut case = case();
    let request = case.make_request(2, &mut TestEntropy).unwrap();
    let id = case.request_id(2).unwrap().to_owned();
    let receipt = case.receipt_id().to_owned();
    assert_eq!(
        case.compare_receipt("otra referencia"),
        Comparison::Mismatch
    );
    assert_eq!(case.retry_request(&id), Err(Error::CompareMismatch));
    assert_eq!(case.request_id(2), Err(Error::CompareMismatch));
    assert_eq!(case.compare_receipt(&receipt), Comparison::Matched);
    assert_eq!(case.retry_request(&id), Ok(request.as_slice()));
}
