//! Abrir, crear, coacción y borrado de pánico: las reglas las aplica el caso
//! de uso y la puerta de los almacenes solo ejecuta lo que se le pide. Aquí
//! vive el apoyo que comparten; cada tema tiene su módulo.
use crate::{
    AppError, DuressError, Mode,
    phrase::Phrase,
    ports::OpenStore,
    session::{Access, configure_duress, open_or_create},
    test_support::{MemoryGate, Watching},
};
use sealedlines_protocol::test_support::TestEntropy;
use sealedlines_protocol::{Decision, FrozenLine, SourceCase, test_support::SystemTimed as _};
use zeroize::Zeroizing;

mod duress;
mod unlock;
mod wipe;

const REAL: &str = "frase sintética del caso de uso";
const OTHER: &str = "otra frase sintética distinta";
const DURESS: &str = "frase de coacción sintética";

fn secret(text: &str) -> Zeroizing<String> {
    Zeroizing::new(text.to_owned())
}
/// Intenta abrir o crear el almacén de la fuente y dice cómo acabó.
fn attempt(gate: &MemoryGate, phrase: &str, confirmation: Option<&str>) -> Result<(), AppError> {
    let access = Access::over(gate, &Watching);
    open_or_create(
        &access,
        Mode::Source,
        secret(phrase),
        confirmation.map(secret),
    )
    .map(|_| ())
}

/// Puerta con el almacén de la fuente ya creado con la frase real.
fn with_source_store() -> MemoryGate {
    let gate = MemoryGate::default();
    attempt(&gate, REAL, Some(REAL)).unwrap();
    gate
}
/// Configura la frase de coacción de la fuente: frase real, frase nueva y su repetición.
fn configurer(gate: &MemoryGate) -> impl Fn(&str, &str, &str) -> Result<(), DuressError> + '_ {
    |current: &str, phrase: &str, confirmation: &str| {
        configure_duress(
            gate,
            gate,
            Mode::Source,
            secret(current),
            secret(phrase),
            &secret(confirmation),
        )
    }
}
fn phrase(text: &str) -> Phrase {
    Phrase::new(secret(text)).unwrap()
}
/// Abre el almacén de un modo, que ya existe.
fn open(gate: &MemoryGate, mode: Mode, text: &str) -> Result<OpenStore, AppError> {
    open_or_create(&Access::over(gate, &Watching), mode, secret(text), None)
}
/// Expediente ficticio de la fuente, con su entrega inicial emitida.
fn synthetic_case() -> SourceCase {
    let line = FrozenLine {
        alias: "A".into(),
        text: "Mensaje ficticio".into(),
    };
    let mut case =
        SourceCase::new_v2(vec![line], "Destino ficticio".into(), &mut TestEntropy).unwrap();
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
        open_or_create(
            &Access::over(&gate, &Watching),
            mode,
            secret(REAL),
            Some(secret(REAL)),
        )
        .unwrap();
    }
    let mut source = open(&gate, Mode::Source, REAL).unwrap();
    let source = source.source().unwrap();
    source.save_source(&synthetic_case(), None).unwrap();
    configure_duress(
        &gate,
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
