//! Borrado de pánico y frase de coacción.
use super::*;

mod duress;
mod other_phrases;
mod settings;
mod unfinished;
mod wipe;

/// Aprobar una vista que no deja todo el tramo a la vista.
const APPROVE: Decision = Decision::Approve { confirm_all: false };
const REAL: &str = "frase real sintética del escritorio";
const DURESS: &str = "frase de coacción sintética escritorio";

/// El borrado de pánico de `scope`, ya confirmado.
fn wipe(scope: WipeScope) -> Action {
    Action::Panic(Panic {
        scope,
        confirmed: true,
    })
}
fn enter(desk: &mut Desk, mode: DesktopMode, phrase: &str, create: bool) -> View {
    desk.run(Action::SelectMode(SelectMode { mode }));
    desk.attempt(Action::Unlock(Unlock {
        phrase: secret(phrase),
        confirmation: create.then(|| secret(phrase)),
    }))
}
fn stored_case() -> SourceCase {
    let mut case = issue_v1(
        (1..=3)
            .map(|number| FrozenLine {
                alias: "A".into(),
                text: format!("MARCADOR_PRIVADO_COACCION {number}"),
            })
            .collect(),
        "Destino ficticio".into(),
    )
    .unwrap();
    case.decide_now(case.preview_initial_now(&[3]).unwrap(), APPROVE)
        .unwrap();
    case
}
/// Otra sesión, ajena al controlador, con el almacén de `mode` abierto.
fn other_session(
    root: &std::path::Path,
    mode: sealedlines_app::Mode,
) -> sealedlines_app::ports::OpenStore {
    use sealedlines_app::ports::StoreGate as _;
    VaultGate::new(root.to_path_buf())
        .unlock(mode, Phrase::new(secret(REAL)).unwrap())
        .unwrap()
}
/// Fuente con un expediente y frase de coacción, lector creado, todo bloqueado.
fn coercible(desk: &mut Desk) {
    assert!(enter(desk, DesktopMode::Viewer, REAL, true).error.is_none());
    assert!(enter(desk, DesktopMode::Source, REAL, true).error.is_none());
    probe::source_store(&mut desk.controller)
        .save_source(&stored_case(), None)
        .unwrap();
    desk.run(Action::SetDuress(SetDuress {
        current: secret(REAL),
        phrase: secret(DURESS),
        confirmation: secret(DURESS),
    }));
    desk.run(Action::Lock {});
}
/// Evento sin lo que cambia de una ejecución a otra.
fn stable(events: &[Value]) -> Vec<Value> {
    events
        .iter()
        .cloned()
        .map(|mut event| {
            let fields = event.as_object_mut().unwrap();
            for volatile in ["timestamp", "correlation_id", "duration_ms"] {
                assert!(fields.remove(volatile).is_some() || volatile == "duration_ms");
            }
            event
        })
        .collect()
}
fn listing(root: &std::path::Path) -> Vec<(String, u64)> {
    let mut files: Vec<(String, u64)> = std::fs::read_dir(root)
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            (
                entry.file_name().to_string_lossy().into_owned(),
                entry.metadata().unwrap().len(),
            )
        })
        .collect();
    files.sort();
    files
}

/// Otra instalación con un almacén de fuente creado con la frase real y
/// bloqueado, sin frase de coacción: la referencia de una frase que no abre.
fn plain_install(desk: &Desk) -> Desk {
    let mut plain = desk.another_install();
    assert!(
        enter(&mut plain, DesktopMode::Source, REAL, true)
            .error
            .is_none()
    );
    plain.run(Action::Lock {});
    plain.run(Action::SelectMode(SelectMode {
        mode: DesktopMode::Source,
    }));
    plain
}
