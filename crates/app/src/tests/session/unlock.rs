//! Política de la frase, creación y apertura corriente de un almacén.
use super::{OTHER, REAL, attempt, secret, with_source_store};
use crate::{
    AppError, Confirmation, Mode, VaultError,
    phrase::{PHRASE_MAX_BYTES, PHRASE_MIN_CHARS, Phrase},
    session::store_exists,
    test_support::{GateCall, MemoryGate},
};
use sealedlines_diagnostics::testing::{capture, named};

/// La política de la frase es la que se le dice a la persona: de quince
/// caracteres a quinientos doce bytes.
#[test]
fn phrase_policy_is_the_published_one() {
    assert_eq!((PHRASE_MIN_CHARS, PHRASE_MAX_BYTES), (15, 512));
}

#[test]
fn phrase_at_the_limits_of_the_policy_is_kept_as_written() {
    let just_enough = "é".repeat(PHRASE_MIN_CHARS);
    let largest = "a".repeat(PHRASE_MAX_BYTES);
    let largest_in_bytes = "é".repeat(PHRASE_MAX_BYTES / 2);
    for accepted in [
        just_enough.as_str(),
        largest.as_str(),
        largest_in_bytes.as_str(),
    ] {
        let phrase = Phrase::new(secret(accepted)).map_err(|_| accepted.len());
        assert_eq!(
            phrase.map(|phrase| phrase.as_str().to_owned()),
            Ok(accepted.to_owned())
        );
    }
}

#[test]
fn phrase_outside_the_policy_does_not_exist() {
    let too_short = "é".repeat(PHRASE_MIN_CHARS - 1);
    let too_large = "a".repeat(PHRASE_MAX_BYTES + 1);
    // El máximo cuenta bytes: 257 letras de dos bytes lo pasan, aunque sean
    // muchos menos de 512 caracteres.
    let too_large_in_bytes = "é".repeat(PHRASE_MAX_BYTES / 2 + 1);
    for refused in [
        "",
        too_short.as_str(),
        too_large.as_str(),
        too_large_in_bytes.as_str(),
    ] {
        assert_eq!(Phrase::new(secret(refused)).err(), Some(VaultError::Phrase));
    }
}

/// Cada apertura pedida deja un evento de detalle que dice si el almacén se
/// va a crear o a abrir; una frase que no sirve para crearlo, un aviso sin
/// la frase.
#[test]
fn log_opening_says_whether_the_store_is_created_or_unlocked() {
    let gate = MemoryGate::default();
    let requested = |events: &Vec<_>| {
        let found = named(events, "vault.unlock_requested");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0]["level"], "DEBUG");
        assert_eq!(found[0]["mode"], "source");
        found[0]["step"].clone()
    };
    let (refused, events) = capture(|| attempt(&gate, REAL, Some(OTHER)));
    assert_eq!(refused, Err(AppError::Vault(VaultError::Phrase)));
    assert_eq!(requested(&events), "create");
    let rejected = named(&events, "vault.create_rejected");
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0]["level"], "WARN");
    assert_eq!(rejected[0]["mode"], "source");
    assert_eq!(rejected[0]["error_code"], VaultError::Phrase.code());
    // Bien repetida, pero fuera de la política: el mismo aviso.
    let (refused, events) = capture(|| attempt(&gate, "corta", Some("corta")));
    assert_eq!(refused, Err(AppError::Vault(VaultError::Phrase)));
    let rejected = named(&events, "vault.create_rejected");
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0]["error_code"], VaultError::Phrase.code());
    let (created, events) = capture(|| attempt(&gate, REAL, Some(REAL)));
    assert_eq!(created, Ok(()));
    assert_eq!(requested(&events), "create");
    assert!(named(&events, "vault.create_rejected").is_empty());
    let (opened, events) = capture(|| attempt(&gate, REAL, None));
    assert_eq!(opened, Ok(()));
    assert_eq!(requested(&events), "unlock");
}

#[test]
fn creating_without_repeating_the_phrase_asks_for_the_confirmation() {
    let gate = MemoryGate::default();
    assert_eq!(
        attempt(&gate, REAL, None),
        Err(AppError::Unconfirmed(Confirmation::NewPhrase))
    );
    assert!(gate.store(Mode::Source).is_none());
}

/// Lo primero que falta al crear es la repetición: una frase que además no
/// cumple la política pide la confirmación, no se rechaza como frase, y no
/// deja el aviso de un almacén que no se ha creado.
#[test]
fn creating_with_a_weak_phrase_and_no_repetition_asks_for_the_confirmation_first() {
    let gate = MemoryGate::default();
    let (result, events) = capture(|| attempt(&gate, "corta", None));
    assert_eq!(result, Err(AppError::Unconfirmed(Confirmation::NewPhrase)));
    assert!(named(&events, "vault.create_rejected").is_empty());
    assert!(gate.store(Mode::Source).is_none());
}

#[test]
fn creating_with_a_weak_or_mismatched_phrase_is_refused_before_reaching_the_gate() {
    let gate = MemoryGate::default();
    for (phrase, confirmation) in [("corta", "corta"), (REAL, OTHER), (REAL, "corta")] {
        assert_eq!(
            attempt(&gate, phrase, Some(confirmation)),
            Err(AppError::Vault(VaultError::Phrase))
        );
    }
    // Ningún rechazo ha creado nada.
    assert!(gate.store(Mode::Source).is_none());
}

#[test]
fn creating_with_the_phrase_repeated_creates_the_store() {
    let gate = MemoryGate::default();
    assert_eq!(attempt(&gate, REAL, Some(REAL)), Ok(()));
    assert!(gate.store(Mode::Source).is_some());
}

/// Una frase que la política rechaza no llega a probarse como clave.
#[test]
fn opening_with_a_phrase_outside_the_policy_is_refused_as_a_phrase() {
    let gate = with_source_store();
    assert_eq!(
        attempt(&gate, "corta", None),
        Err(AppError::Vault(VaultError::Phrase))
    );
}

#[test]
fn opening_with_another_phrase_does_not_open() {
    let gate = with_source_store();
    assert_eq!(
        attempt(&gate, OTHER, None),
        Err(AppError::Vault(VaultError::Open))
    );
}

#[test]
fn opening_with_the_real_phrase_opens() {
    let gate = with_source_store();
    assert_eq!(attempt(&gate, REAL, None), Ok(()));
}

#[test]
fn opening_ignores_the_confirmation() {
    let gate = with_source_store();
    assert_eq!(attempt(&gate, REAL, Some(OTHER)), Ok(()));
}

/// Hay almacén de un modo desde que se crea, y solo de ese modo.
#[test]
fn store_exists_only_for_the_mode_that_was_created() {
    let gate = MemoryGate::default();
    assert!(!store_exists(&gate, Mode::Source));
    attempt(&gate, REAL, Some(REAL)).unwrap();
    assert!(store_exists(&gate, Mode::Source));
    assert!(!store_exists(&gate, Mode::Viewer));
}

#[test]
fn new_store_starts_without_a_duress_phrase() {
    let gate = MemoryGate::default();
    attempt(&gate, REAL, Some(REAL)).unwrap();
    assert_eq!(
        gate.take_journal(),
        [
            GateCall::Prepare,
            GateCall::Exists(Mode::Source),
            GateCall::Create(Mode::Source),
            GateCall::ClearGuard(Mode::Source)
        ]
    );
}

/// Si el registro de guarda no se deja escribir, el almacén recién creado
/// se entrega igual: el registro se repone en el siguiente desbloqueo.
#[test]
fn new_store_opens_even_if_its_guard_record_cannot_be_written() {
    let gate = MemoryGate::default();
    gate.refuse_guard(true);
    assert_eq!(attempt(&gate, REAL, Some(REAL)), Ok(()));
    // La guarda se intentó dejar limpia y no se pudo: consta el intento.
    assert_eq!(
        gate.take_journal(),
        [
            GateCall::Prepare,
            GateCall::Exists(Mode::Source),
            GateCall::Create(Mode::Source),
            GateCall::ClearGuard(Mode::Source)
        ]
    );
    assert!(gate.store(Mode::Source).is_some());
    assert_eq!(attempt(&gate, REAL, None), Ok(()));
    assert_eq!(
        gate.take_journal(),
        [
            GateCall::Prepare,
            GateCall::Exists(Mode::Source),
            GateCall::GuardMatches(Mode::Source),
            GateCall::Unlock(Mode::Source),
            GateCall::RefreshGuard(Mode::Source)
        ]
    );
}

/// Abrir repone el registro de guarda y no toca nada más.
#[test]
fn ordinary_unlock_refreshes_the_guard_and_destroys_nothing() {
    let gate = with_source_store();
    gate.take_journal();
    attempt(&gate, REAL, None).unwrap();
    assert_eq!(
        gate.take_journal(),
        [
            GateCall::Prepare,
            GateCall::Exists(Mode::Source),
            GateCall::GuardMatches(Mode::Source),
            GateCall::Unlock(Mode::Source),
            GateCall::RefreshGuard(Mode::Source)
        ]
    );
}

/// Una frase fuera de la política no llega al almacén que ya existe: se
/// rechaza antes, con un único aviso que no la cita.
#[test]
fn phrase_outside_the_policy_is_refused_before_reaching_an_existing_store() {
    let gate = with_source_store();
    gate.take_journal();
    let (result, events) = capture(|| attempt(&gate, "corta", None));
    assert_eq!(result, Err(AppError::Vault(VaultError::Phrase)));
    let rejected = named(&events, "vault.open_rejected");
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0]["level"], "WARN");
    assert_eq!(rejected[0]["mode"], "source");
    assert_eq!(rejected[0]["reason"], "phrase");
    assert_eq!(rejected[0]["error_code"], "VAULT_PHRASE");
    // Solo se preguntó si el almacén existe: la frase no llegó a probarse.
    assert_eq!(
        gate.take_journal(),
        [GateCall::Prepare, GateCall::Exists(Mode::Source)]
    );
}

/// Sin carpeta privada no se abre ni se crea nada, y a la puerta no se le
/// pide ninguna otra cosa: ni siquiera se pregunta si el almacén existe.
#[test]
fn store_is_not_opened_when_its_directory_cannot_be_prepared() {
    let gate = with_source_store();
    gate.take_journal();
    gate.refuse_prepare(true);
    assert_eq!(attempt(&gate, REAL, None), Err(AppError::Directory));
    assert_eq!(attempt(&gate, OTHER, Some(OTHER)), Err(AppError::Directory));
    assert_eq!(gate.take_journal(), [GateCall::Prepare; 2]);
    gate.refuse_prepare(false);
    assert_eq!(attempt(&gate, REAL, None), Ok(()));
}
