//! Abrir, crear, coacción y borrado de pánico: las reglas las aplica el caso
//! de uso y la puerta de los almacenes solo ejecuta lo que se le pide.
use crate::{
    AppError, Confirmation, DuressError, Mode, VaultError,
    phrase::{PHRASE_MAX_BYTES, PHRASE_MIN_CHARS, Phrase},
    ports::{OpenStore, StoreGate as _},
    session::{Wipe, WipeScope, clear_duress, configure_duress, open_or_create},
    test_support::{GateCall, MemoryGate},
};
use sealedlines_protocol::{Decision, FrozenLine, SourceCase, test_support::SystemTimed as _};
use zeroize::Zeroizing;

const REAL: &str = "frase sintética del caso de uso";
const OTHER: &str = "otra frase sintética distinta";
const DURESS: &str = "frase de coacción sintética";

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
    attempt(&gate, REAL, Some(REAL)).unwrap();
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
    assert_eq!(configure(REAL, DURESS, REAL), Err(DuressError::Phrase));
    assert_eq!(configure(REAL, REAL, REAL), Err(DuressError::Same));
    assert_eq!(
        configure("corta", DURESS, DURESS),
        Err(DuressError::Current)
    );
    // La frase real se prueba contra el almacén: otra, aunque cumpla la
    // política, no deja guardar nada.
    assert_eq!(configure(OTHER, DURESS, DURESS), Err(DuressError::Current));
    assert!(!gate.guard_matches(Mode::Source, &phrase(DURESS)));
    assert_eq!(configure(REAL, DURESS, DURESS), Ok(()));
    assert!(gate.guard_matches(Mode::Source, &phrase(DURESS)));
    // Es de ese modo y de ningún otro, y se puede retirar.
    assert!(!gate.guard_matches(Mode::Viewer, &phrase(DURESS)));
    assert_eq!(clear_duress(&gate, Mode::Source), Ok(()));
    assert!(!gate.guard_matches(Mode::Source, &phrase(DURESS)));
}

fn phrase(text: &str) -> Phrase {
    Phrase::new(secret(text)).unwrap()
}
/// Abre el almacén de un modo, que ya existe.
fn open(gate: &MemoryGate, mode: Mode, text: &str) -> Result<OpenStore, AppError> {
    open_or_create(gate, mode, secret(text), None)
}
/// Expediente ficticio de la fuente, con su entrega inicial emitida.
fn synthetic_case() -> SourceCase {
    let line = FrozenLine {
        alias: "A".into(),
        text: "Mensaje ficticio".into(),
    };
    let mut case = SourceCase::new_v2(vec![line], "Destino ficticio".into()).unwrap();
    let preview = case.preview_initial_now(&[case.position_of(1)]).unwrap();
    let approve = Decision::Approve { confirm_all: true };
    case.decide_now(preview, approve).unwrap();
    case
}
/// Los dos almacenes creados con la frase real, la fuente con un expediente
/// y con frase de coacción. Devuelve la puerta con el diario vacío.
fn coercible() -> MemoryGate {
    let gate = MemoryGate::default();
    for mode in Mode::ALL {
        open_or_create(&gate, mode, secret(REAL), Some(secret(REAL))).unwrap();
    }
    let mut source = open(&gate, Mode::Source, REAL).unwrap();
    source.save_source(&synthetic_case(), None).unwrap();
    configure_duress(
        &gate,
        Mode::Source,
        secret(REAL),
        secret(DURESS),
        &secret(DURESS),
    )
    .unwrap();
    gate.take_journal();
    gate
}

#[test]
fn new_store_starts_without_a_duress_phrase_and_an_ordinary_unlock_destroys_nothing() {
    let gate = MemoryGate::default();
    attempt(&gate, REAL, Some(REAL)).unwrap();
    assert_eq!(
        gate.take_journal(),
        [
            GateCall::Create(Mode::Source),
            GateCall::ClearGuard(Mode::Source)
        ]
    );
    attempt(&gate, REAL, None).unwrap();
    // Abrir repone el registro de guarda y no toca nada más.
    assert_eq!(
        gate.take_journal(),
        [
            GateCall::Unlock(Mode::Source),
            GateCall::RefreshGuard(Mode::Source)
        ]
    );
}

#[test]
fn duress_phrase_destroys_both_stores_current_first_and_opens_an_empty_one() {
    let gate = coercible();
    let store = open(&gate, Mode::Source, DURESS).unwrap();
    assert_eq!(store.mode(), Mode::Source);
    assert!(store.list_cases(0).unwrap().is_empty());
    // Todo ocurre dentro de la constancia de un desbloqueo corriente: primero
    // el almacén elegido, después el otro, y al final uno nuevo sin guarda.
    assert_eq!(
        gate.take_journal(),
        [
            GateCall::PlainUnlock(Mode::Source),
            GateCall::Destroy(Mode::Source),
            GateCall::Destroy(Mode::Viewer),
            GateCall::Create(Mode::Source),
            GateCall::ClearGuard(Mode::Source),
        ]
    );
    assert!(!gate.exists(Mode::Viewer));
    // La frase real ya no abre nada; la de coacción es la frase corriente
    // del almacén nuevo y no vuelve a destruir.
    assert_eq!(
        open(&gate, Mode::Source, REAL).err(),
        Some(AppError::Vault(VaultError::Open))
    );
    gate.take_journal();
    assert!(open(&gate, Mode::Source, DURESS).is_ok());
    assert_eq!(
        gate.take_journal(),
        [
            GateCall::Unlock(Mode::Source),
            GateCall::RefreshGuard(Mode::Source)
        ]
    );
}

#[test]
fn duress_from_the_other_mode_destroys_that_one_first() {
    let gate = coercible();
    configure_duress(
        &gate,
        Mode::Viewer,
        secret(REAL),
        secret(DURESS),
        &secret(DURESS),
    )
    .unwrap();
    let store = open(&gate, Mode::Viewer, DURESS).unwrap();
    assert_eq!(store.mode(), Mode::Viewer);
    let destroyed: Vec<_> = gate
        .take_journal()
        .into_iter()
        .filter(|call| matches!(call, GateCall::Destroy(_)))
        .collect();
    assert_eq!(
        destroyed,
        [
            GateCall::Destroy(Mode::Viewer),
            GateCall::Destroy(Mode::Source)
        ]
    );
    assert!(!gate.exists(Mode::Source));
}

#[test]
fn duress_that_cannot_finish_is_a_phrase_that_does_not_open() {
    let gate = coercible();
    // Otra sesión tiene abierto el lector: su destrucción no puede completarse.
    gate.hold(Mode::Viewer, true);
    assert_eq!(
        open(&gate, Mode::Source, DURESS).err(),
        Some(AppError::Vault(VaultError::Open))
    );
    // El almacén elegido se destruyó aunque el otro siguiera ocupado, y no
    // se creó ninguno nuevo.
    assert_eq!(
        gate.take_journal(),
        [
            GateCall::PlainUnlock(Mode::Source),
            GateCall::Destroy(Mode::Source),
            GateCall::Destroy(Mode::Viewer),
        ]
    );
    assert!(!gate.exists(Mode::Source));
    assert!(gate.exists(Mode::Viewer));
}

#[test]
fn panic_wipe_goes_on_after_a_failure_and_reports_it() {
    let gate = coercible();
    assert_eq!(
        Wipe::confirm(WipeScope::All, None, false).err(),
        Some(AppError::Unconfirmed(Confirmation::Wipe))
    );
    assert_eq!(
        Wipe::confirm(WipeScope::Current, None, true).err(),
        Some(AppError::ModeRequired)
    );
    gate.hold(Mode::Source, true);
    let wipe = Wipe::confirm(WipeScope::All, None, true).unwrap();
    assert_eq!(wipe.run(&gate), Err(AppError::Vault(VaultError::Locked)));
    // El fallo del primero no impidió destruir el segundo.
    assert!(gate.exists(Mode::Source));
    assert!(!gate.exists(Mode::Viewer));
    gate.hold(Mode::Source, false);
    let wipe = Wipe::confirm(WipeScope::Current, Some(Mode::Source), true).unwrap();
    assert_eq!(wipe.run(&gate), Ok(()));
    assert!(!gate.exists(Mode::Source));
}
