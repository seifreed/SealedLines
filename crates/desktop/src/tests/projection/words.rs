//! Las palabras con las que la interfaz recibe lo que el núcleo decide: una
//! por variante, escritas aquí a mano.
use super::*;
use sealedlines_protocol::transcript::{
    DateOrder as CoreDateOrder, Profile as CoreProfile, Warning,
};
use sealedlines_protocol::{
    Comparison as CoreComparison, PreviousStatus as CorePreviousStatus,
    RequestState as CoreRequestState,
};

/// La palabra con la que `value` llega a la interfaz.
fn word(value: impl serde::Serialize) -> String {
    serde_json::to_value(value)
        .unwrap()
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn import_profiles_and_date_orders_keep_their_own_word() {
    let profile = |profile: CoreProfile| word(Profile::from(profile));
    assert_eq!(profile(CoreProfile::Android), "android");
    assert_eq!(profile(CoreProfile::Ios), "ios");
    assert_eq!(profile(CoreProfile::Telegram), "telegram");
    let order = |order: CoreDateOrder| word(DateOrder::from(order));
    assert_eq!(order(CoreDateOrder::DayMonth), "day_month");
    assert_eq!(order(CoreDateOrder::MonthDay), "month_day");
    assert_eq!(order(CoreDateOrder::YearFirst), "year_first");
}

#[test]
fn case_states_keep_their_own_word() {
    let comparison = |comparison: CoreComparison| word(Comparison::from(comparison));
    assert_eq!(comparison(CoreComparison::Pending), "pendiente");
    assert_eq!(comparison(CoreComparison::Matched), "cotejado");
    assert_eq!(comparison(CoreComparison::Mismatch), "discrepancia");
    let request = |state: CoreRequestState| word(RequestState::from(state));
    assert_eq!(request(CoreRequestState::Satisfied), "satisfecha");
    assert_eq!(request(CoreRequestState::Pending), "pendiente");
    assert_eq!(request(CoreRequestState::Cancelled), "cancelada");
    let previous = |status: CorePreviousStatus| word(PreviousStatus::from(status));
    assert_eq!(previous(CorePreviousStatus::Eligible), "eligible");
    assert_eq!(previous(CorePreviousStatus::Start), "start");
    assert_eq!(previous(CorePreviousStatus::Visible), "visible");
}

#[test]
fn import_warnings_keep_their_own_word() {
    let warning = |warning: Warning| word(ImportWarning::from(&warning));
    assert_eq!(warning(Warning::Continuation), "continuation");
    assert_eq!(warning(Warning::AmbiguousDate), "ambiguous_date");
    assert_eq!(warning(Warning::ClockBackwards), "clock_backwards");
    assert_eq!(warning(Warning::MultipleDelimiters), "delimiters");
    assert_eq!(warning(Warning::Invisible), "invisible");
    assert_eq!(warning(Warning::SimilarLabels), "similar_labels");
    assert_eq!(warning(Warning::Edited), "edited");
    assert_eq!(warning(Warning::Forwarded), "forwarded");
}

/// La palabra del diagnóstico de cada vista de consentimiento es la misma
/// que recibe la interfaz.
#[test]
fn consent_purposes_are_logged_with_the_word_the_interface_gets() {
    for (purpose, expected) in [
        (Purpose::Initial, "initial"),
        (Purpose::Grant, "grant"),
        (Purpose::Delivery, "delivery"),
        (Purpose::Retry, "retry"),
    ] {
        assert_eq!(purpose.token(), expected);
        assert_eq!(word(purpose), expected);
    }
}
