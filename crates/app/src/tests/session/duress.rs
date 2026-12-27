//! Frase de coacción: qué exige configurarla y qué destruye usarla.
use super::{DURESS, OTHER, REAL, coercible, configurer, open, phrase, secret, with_source_store};
use crate::{
    AppError, DuressError, Mode, VaultError,
    ports::StoreGate as _,
    session::{clear_duress, configure_duress},
    test_support::{GateCall, MemoryGate},
};

#[test]
fn duress_phrase_outside_the_policy_is_refused() {
    let gate = with_source_store();
    let configure = configurer(&gate);
    assert_eq!(configure(REAL, "corta", "corta"), Err(DuressError::Phrase));
}

#[test]
fn duress_phrase_not_repeated_is_refused() {
    let gate = with_source_store();
    let configure = configurer(&gate);
    assert_eq!(configure(REAL, DURESS, REAL), Err(DuressError::Phrase));
}

#[test]
fn duress_phrase_equal_to_the_real_one_is_refused() {
    let gate = with_source_store();
    let configure = configurer(&gate);
    assert_eq!(configure(REAL, REAL, REAL), Err(DuressError::Same));
}

/// Que las dos frases sean la misma se dice antes de probar la actual
/// contra el almacén: una frase repetida que además no abre es, para quien
/// la escribe, la misma frase dos veces, y la puerta no llega a probarla.
#[test]
fn duress_phrase_equal_to_a_current_one_that_does_not_open_is_still_the_same_phrase() {
    let gate = with_source_store();
    gate.take_journal();
    let configure = configurer(&gate);
    assert_eq!(configure(OTHER, OTHER, OTHER), Err(DuressError::Same));
    assert_eq!(gate.take_journal(), []);
}

/// Los rechazos van en su orden: la política y la repetición de la frase
/// nueva, que sea distinta de la actual y, al final, la actual. Con dos
/// motivos a la vez se dice el primero.
#[test]
fn duress_phrase_refusals_come_in_their_order() {
    let gate = with_source_store();
    let configure = configurer(&gate);
    // Fuera de la política y, además, igual a la actual.
    assert_eq!(
        configure("corta", "corta", "corta"),
        Err(DuressError::Phrase)
    );
    // Sin repetir y, además, igual a la actual.
    assert_eq!(configure(REAL, REAL, OTHER), Err(DuressError::Phrase));
    // Sin repetir y, además, con una actual fuera de la política.
    assert_eq!(configure("corta", DURESS, OTHER), Err(DuressError::Phrase));
}

#[test]
fn duress_phrase_needs_a_current_phrase_within_the_policy() {
    let gate = with_source_store();
    let configure = configurer(&gate);
    assert_eq!(
        configure("corta", DURESS, DURESS),
        Err(DuressError::Current)
    );
}

/// La frase real se prueba contra el almacén: otra, aunque cumpla la
/// política, no deja guardar nada.
#[test]
fn duress_phrase_with_a_wrong_current_phrase_stores_nothing() {
    let gate = with_source_store();
    let configure = configurer(&gate);
    assert_eq!(configure(OTHER, DURESS, DURESS), Err(DuressError::Current));
    assert!(!gate.guards(Mode::Source, DURESS));
}

/// Es de ese modo y de ningún otro.
#[test]
fn duress_phrase_configured_guards_only_its_mode() {
    let gate = with_source_store();
    let configure = configurer(&gate);
    assert_eq!(configure(REAL, DURESS, DURESS), Ok(()));
    assert!(gate.guards(Mode::Source, DURESS));
    assert!(!gate.guards(Mode::Viewer, DURESS));
}

#[test]
fn duress_phrase_cleared_no_longer_matches() {
    let gate = with_source_store();
    let configure = configurer(&gate);
    configure(REAL, DURESS, DURESS).unwrap();
    assert_eq!(clear_duress(&gate, Mode::Source), Ok(()));
    assert!(!gate.guards(Mode::Source, DURESS));
}

/// Puerta en la que ya se usó la frase de coacción en la fuente, con el diario vacío.
fn coerced() -> MemoryGate {
    let gate = coercible();
    open(&gate, Mode::Source, DURESS).unwrap();
    gate.take_journal();
    gate
}

/// Todo ocurre dentro de la constancia de un desbloqueo corriente: primero
/// el almacén elegido, después el otro, y al final uno nuevo sin guarda.
#[test]
fn duress_phrase_destroys_both_stores_current_first_and_opens_an_empty_one() {
    let gate = coercible();
    let mut store = open(&gate, Mode::Source, DURESS).unwrap();
    assert_eq!(store.mode(), Mode::Source);
    assert!(store.any().index().list_cases(0).unwrap().is_empty());
    assert_eq!(
        gate.take_journal(),
        [
            GateCall::Prepare,
            GateCall::Exists(Mode::Source),
            GateCall::GuardMatches(Mode::Source),
            GateCall::PlainUnlock(Mode::Source),
            GateCall::Destroy(Mode::Source),
            GateCall::Destroy(Mode::Viewer),
            GateCall::Create(Mode::Source),
            GateCall::ClearGuard(Mode::Source),
        ]
    );
    assert!(gate.store(Mode::Viewer).is_none());
}

/// La frase real ya no abre nada.
#[test]
fn real_phrase_opens_nothing_after_the_duress_phrase_was_used() {
    let gate = coerced();
    assert_eq!(
        open(&gate, Mode::Source, REAL).err(),
        Some(AppError::Vault(VaultError::Open))
    );
}

/// La de coacción es la frase corriente del almacén nuevo y no vuelve a destruir.
#[test]
fn duress_phrase_used_again_is_an_ordinary_unlock_of_the_new_store() {
    let gate = coerced();
    assert!(open(&gate, Mode::Source, DURESS).is_ok());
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

#[test]
fn duress_from_the_other_mode_destroys_that_one_first() {
    let gate = coercible();
    configure_duress(
        &gate,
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
    assert!(gate.store(Mode::Source).is_none());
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
            GateCall::Prepare,
            GateCall::Exists(Mode::Source),
            GateCall::GuardMatches(Mode::Source),
            GateCall::PlainUnlock(Mode::Source),
            GateCall::Destroy(Mode::Source),
            GateCall::Destroy(Mode::Viewer),
        ]
    );
    assert!(gate.store(Mode::Source).is_none());
    assert!(gate.store(Mode::Viewer).is_some());
}

/// Decisión 0034: unos restos ya sobrescritos del otro almacén no impiden
/// terminar. El contenido está destruido y quien coacciona ve el
/// desbloqueo corriente de un almacén vacío, no una frase que no abre.
#[test]
fn duress_over_overwritten_leftovers_still_opens_an_empty_store() {
    let gate = coercible();
    gate.fail_destroy(Mode::Viewer, VaultError::WipeResidue);
    let mut store = open(&gate, Mode::Source, DURESS).unwrap();
    assert!(store.index().list_cases(0).unwrap().is_empty());
    assert!(store.source().is_some());
    // La frase de coacción ya es la corriente del almacén nuevo, y su
    // guarda se limpió: no vuelve a destruir.
    assert_eq!(
        gate.take_journal().last(),
        Some(&GateCall::ClearGuard(Mode::Source))
    );
    assert!(gate.opens(Mode::Source, &phrase(DURESS)));
}

/// Material que aún puede abrirse sí lo impide, quede donde quede: no se
/// entrega un almacén vacío como si todo se hubiera destruido.
#[test]
fn duress_with_material_that_may_still_open_is_a_phrase_that_does_not_open() {
    for stuck in Mode::ALL {
        let gate = coercible();
        gate.fail_destroy(stuck, VaultError::Wipe);
        assert_eq!(
            open(&gate, Mode::Source, DURESS).err(),
            Some(AppError::Vault(VaultError::Open)),
            "{stuck:?}"
        );
    }
}

/// Si los restos ocupan el sitio del almacén elegido, crearlo falla y consta
/// como una frase que no abre, igual que antes.
#[test]
fn duress_over_leftovers_in_the_place_of_the_new_store_does_not_open() {
    let gate = coercible();
    gate.fail_destroy(Mode::Source, VaultError::WipeResidue);
    assert_eq!(
        open(&gate, Mode::Source, DURESS).err(),
        Some(AppError::Vault(VaultError::Open))
    );
    // Lo último que se pidió, y lo que falló, fue crear el almacén nuevo.
    assert_eq!(
        gate.take_journal().last(),
        Some(&GateCall::Create(Mode::Source))
    );
}

/// Si el registro de guarda no se puede limpiar, la frase de coacción
/// seguiría destruyendo en cada desbloqueo: no se entrega el almacén nuevo y
/// quien coacciona ve una frase que no abre. Lo destruido, destruido queda.
#[test]
fn duress_whose_guard_cannot_be_cleared_hands_over_no_store() {
    let gate = coercible();
    gate.refuse_guard(true);
    assert_eq!(
        open(&gate, Mode::Source, DURESS).err(),
        Some(AppError::Vault(VaultError::Open))
    );
    // Se llegó a crear el almacén vacío; lo último que se intentó, y lo
    // que falló, fue dejar la guarda limpia.
    assert_eq!(
        gate.take_journal(),
        [
            GateCall::Prepare,
            GateCall::Exists(Mode::Source),
            GateCall::GuardMatches(Mode::Source),
            GateCall::PlainUnlock(Mode::Source),
            GateCall::Destroy(Mode::Source),
            GateCall::Destroy(Mode::Viewer),
            GateCall::Create(Mode::Source),
            GateCall::ClearGuard(Mode::Source),
        ]
    );
    assert!(gate.store(Mode::Viewer).is_none());
}
