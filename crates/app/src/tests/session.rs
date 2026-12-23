//! Abrir, crear y coacción: la política de frases la aplica el caso de uso
//! antes de llegar a la puerta de los almacenes.
use crate::{
    AppError, Confirmation, DuressError, Mode, VaultError,
    phrase::{PHRASE_MAX_BYTES, PHRASE_MIN_CHARS, Phrase},
    ports::StoreGate as _,
    session::{configure_duress, open_or_create},
    test_support::MemoryGate,
};
use zeroize::Zeroizing;

const REAL: &str = "frase sintética del caso de uso";
const OTHER: &str = "otra frase sintética distinta";

fn secret(text: &str) -> Zeroizing<String> {
    Zeroizing::new(text.to_owned())
}
/// Intenta abrir o crear el almacén de la fuente y dice cómo acabó.
fn attempt(gate: &MemoryGate, phrase: &str, confirmation: Option<&str>) -> Result<(), AppError> {
    open_or_create(gate, Mode::Source, secret(phrase), confirmation.map(secret)).map(|_| ())
}

#[test]
fn phrase_exists_only_within_the_policy() {
    let just_enough = "é".repeat(PHRASE_MIN_CHARS);
    let largest = "a".repeat(PHRASE_MAX_BYTES);
    for accepted in [just_enough.as_str(), largest.as_str()] {
        let phrase = Phrase::new(secret(accepted)).map_err(|_| accepted.len());
        assert_eq!(
            phrase.map(|phrase| phrase.as_str().to_owned()),
            Ok(accepted.to_owned())
        );
    }
    let too_short = "é".repeat(PHRASE_MIN_CHARS - 1);
    let too_large = "a".repeat(PHRASE_MAX_BYTES + 1);
    for refused in ["", too_short.as_str(), too_large.as_str()] {
        assert_eq!(Phrase::new(secret(refused)).err(), Some(VaultError::Phrase));
    }
}

#[test]
fn creating_demands_the_policy_and_the_repeated_phrase_before_reaching_the_gate() {
    let gate = MemoryGate::default();
    assert_eq!(
        attempt(&gate, REAL, None),
        Err(AppError::Unconfirmed(Confirmation::NewPhrase))
    );
    for (phrase, confirmation) in [("corta", "corta"), (REAL, OTHER), (REAL, "corta")] {
        assert_eq!(
            attempt(&gate, phrase, Some(confirmation)),
            Err(AppError::Vault(VaultError::Phrase))
        );
    }
    // Ningún rechazo ha creado nada.
    assert!(!gate.exists(Mode::Source));
    assert_eq!(attempt(&gate, REAL, Some(REAL)), Ok(()));
    assert!(gate.exists(Mode::Source));
}

#[test]
fn opening_demands_the_policy_and_ignores_the_confirmation() {
    let gate = MemoryGate::default();
    attempt(&gate, REAL, Some(REAL)).unwrap();
    // Una frase que la política rechaza no llega a probarse como clave.
    assert_eq!(
        attempt(&gate, "corta", None),
        Err(AppError::Vault(VaultError::Phrase))
    );
    assert_eq!(
        attempt(&gate, OTHER, None),
        Err(AppError::Vault(VaultError::Open))
    );
    assert_eq!(attempt(&gate, REAL, None), Ok(()));
    assert_eq!(attempt(&gate, REAL, Some(OTHER)), Ok(()));
}

#[test]
fn duress_phrase_demands_the_policy_its_repetition_and_a_different_phrase() {
    let gate = MemoryGate::default();
    let configure = |current: &str, phrase: &str, confirmation: &str| {
        configure_duress(
            &gate,
            Mode::Source,
            secret(current),
            secret(phrase),
            &secret(confirmation),
        )
    };
    assert_eq!(configure(REAL, "corta", "corta"), Err(DuressError::Phrase));
    assert_eq!(configure(REAL, OTHER, REAL), Err(DuressError::Phrase));
    assert_eq!(configure(REAL, REAL, REAL), Err(DuressError::Same));
    assert_eq!(configure("corta", OTHER, OTHER), Err(DuressError::Current));
    // Con las tres reglas cumplidas decide la puerta; la de memoria no la guarda.
    assert_eq!(configure(REAL, OTHER, OTHER), Err(DuressError::Write));
}
