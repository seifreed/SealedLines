//! Configurar o quitar la frase de coacción: exige el almacén abierto y no
//! deja constancia en el registro.
use super::*;

fn set(current: &str, phrase: &str, confirmation: &str) -> Action {
    Action::SetDuress(SetDuress {
        current: secret(current),
        phrase: secret(phrase),
        confirmation: secret(confirmation),
    })
}
/// Con la fuente abierta: configurar, cuatro intentos que el núcleo rechaza,
/// quitar y volver a configurar. Devuelve las vistas y lo que quedó en el registro.
fn settings_round(desk: &mut Desk) -> ([View; 7], Vec<Value>) {
    assert!(enter(desk, DesktopMode::Source, REAL, true).error.is_none());
    capture(|| {
        [
            desk.attempt(set(REAL, DURESS, DURESS)),
            desk.attempt(set("otra frase sintética que no abre", DURESS, DURESS)),
            desk.attempt(set(REAL, REAL, REAL)),
            desk.attempt(set(REAL, DURESS, "otra confirmación distinta")),
            desk.attempt(set(REAL, "corta", "corta")),
            desk.attempt(Action::ClearDuress {}),
            desk.attempt(set(REAL, DURESS, DURESS)),
        ]
    })
}

/// Bloqueado solo queda la denegación genérica, sin nombre de operación.
#[test]
fn duress_setting_while_locked_is_refused_and_leaves_only_the_generic_denial() {
    let mut desk = Desk::disk();
    desk.run(Action::SelectMode(SelectMode {
        mode: DesktopMode::Source,
    }));
    let (view, events) = capture(|| desk.attempt(set(REAL, DURESS, DURESS)));
    assert_eq!(view.error, Some(Refusal::UnlockFirst));
    // Solo la denegación genérica por bloqueo, sin nombre de operación.
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["event_name"], "session.guard_denied");
    assert!(events[0].get("operation").is_none());
}

#[test]
fn duress_clearing_while_locked_is_refused() {
    let mut desk = Desk::memory();
    desk.run(Action::SelectMode(SelectMode {
        mode: DesktopMode::Source,
    }));
    assert!(desk.attempt(Action::ClearDuress {}).error.is_some());
}

/// Sobre SQLCipher real: tampoco el almacén deja constancia.
#[test]
fn duress_settings_leave_no_log() {
    let mut desk = Desk::disk();
    let (_, events) = settings_round(&mut desk);
    assert!(events.is_empty(), "{events:?}");
}

#[test]
fn duress_settings_are_refused_for_what_is_wrong_with_each() {
    let mut desk = Desk::memory();
    let (views, _) = settings_round(&mut desk);
    let errors: Vec<Option<Refusal>> = views.iter().map(|view| view.error).collect();
    assert_eq!(
        errors,
        [
            None,
            Some(Refusal::DuressCurrent),
            Some(Refusal::DuressSame),
            Some(Refusal::PHRASE_POLICY),
            Some(Refusal::PHRASE_POLICY),
            None,
            None,
        ]
    );
}

/// Las vistas no devuelven ninguna frase y el almacén sigue abierto.
#[test]
fn duress_settings_views_return_no_phrase() {
    let mut desk = Desk::memory();
    let (views, _) = settings_round(&mut desk);
    let shown = serde_json::to_string(&views.to_vec()).unwrap();
    assert!(!shown.contains(REAL) && !shown.contains(DURESS));
    assert!(!views[0].locked);
}

/// Cada causa lleva su código: una frase que no abre, una frase igual a la
/// real y una que incumple la política no son la misma entrada rechazada.
#[test]
fn duress_settings_carry_one_code_per_cause() {
    let mut desk = Desk::memory();
    let (views, _) = settings_round(&mut desk);
    let codes: Vec<Option<&str>> = views.iter().map(|view| view.error_code).collect();
    assert_eq!(
        codes,
        [
            None,
            Some("DURESS_CURRENT"),
            Some("DURESS_SAME"),
            Some("DURESS_PHRASE"),
            Some("DURESS_PHRASE"),
            None,
            None,
        ]
    );
}

/// Que el registro de guarda no se pueda escribir no es un valor mal escrito
/// por la persona.
#[test]
fn duress_setting_that_cannot_be_saved_is_a_write_failure() {
    let gate = MemoryGate::default();
    let mut desk = Desk::over(Box::new(gate.clone()));
    assert!(
        enter(&mut desk, DesktopMode::Source, REAL, true)
            .error
            .is_none()
    );
    gate.refuse_guard(true);
    let view = desk.attempt(set(REAL, DURESS, DURESS));
    assert_eq!(view.error, Some(Refusal::DuressWrite));
    assert_eq!(view.error_code, Some("DURESS_WRITE"));
}
