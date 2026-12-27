//! Lo que el expediente de lectura no hace sin azar, y qué peticiones vuelve
//! a exportar.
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
    let request = request_as_in(&mut case, REQUEST);
    let id = case.request_id(2).unwrap().to_owned();
    assert_eq!(case.retry_request(&id), Ok(request.as_slice()));
    assert_eq!(case.incorporate(GRANT), Ok(ImportResult::Applied));
    assert_eq!(case.request_states(), [(2, RequestState::Satisfied)]);
    assert_eq!(case.retry_request(&id), Err(Error::AlreadyExposed));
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

/// Con el cotejo en discrepancia el expediente no pide, no reactiva y no
/// vuelve a exportar nada, y eso se dice antes que cualquier otra cosa de la
/// posición: que no exista o que ya esté a la vista.
#[test]
fn case_whose_comparison_mismatches_says_so_before_anything_about_the_position() {
    let mut case = case();
    assert_eq!(revealed(&case), [3]);
    assert_eq!(case.compare_receipt("otro"), Comparison::Mismatch);
    for position in [0, 3, 4] {
        assert_eq!(case.check_request(position), Err(Error::CompareMismatch));
        let asked = case.make_request(position, &mut TestEntropy);
        assert_eq!(asked, Err(Error::CompareMismatch), "{position}");
    }
    assert_eq!(case.reactivate_request(3), Err(Error::CompareMismatch));
    assert_eq!(case.request_id(3), Err(Error::CompareMismatch));
}

/// Repetir una petición devuelve la que ya existe sin pedir azar: no hace
/// falta un identificador nuevo, y que el sistema no lo dé no es un fallo.
#[test]
fn repeated_request_asks_for_no_entropy() {
    let mut case = case();
    let first = case.make_request(2, &mut TestEntropy).unwrap();
    let (again, events) = capture(|| case.make_request(2, &mut Unavailable));
    assert_eq!(again, Ok(first));
    assert!(named(&events, "request.failed").is_empty());
    assert_eq!(named(&events, "request.prepared").len(), 1);
}
