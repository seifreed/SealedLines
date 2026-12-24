//! Lo que un almacén ofrece por ser el de la fuente o el del lector es lo
//! que el núcleo acepta en él: la interfaz no lo deduce del modo.
use super::*;

const ROLES: [(DesktopMode, bool); 2] = [(DesktopMode::Source, true), (DesktopMode::Viewer, false)];

/// Importar una conversación se ofrece en la lista de expedientes justo
/// donde el núcleo lo acepta.
#[test]
fn projection_cases_can_import_is_what_import_accepts() {
    for (mode, expected) in ROLES {
        let mut desk = Desk::unlocked(mode);
        let Screen::Cases { can_import, .. } = desk.run(Action::List(List { page: 0 })).screen
        else {
            panic!("Lista de expedientes")
        };
        assert_eq!(can_import, expected);
        // Sin archivo elegido: lo que se comprueba es si llega a abrir el diálogo.
        assert_eq!(accepted(&mut desk, pick_transcript()), can_import);
    }
}

/// Compartir de nuevo se ofrece en el expediente justo donde el núcleo lo
/// acepta.
#[test]
fn projection_case_can_share_again_is_what_share_again_accepts() {
    for (mode, expected) in ROLES {
        let (mut desk, staged) = Desk::with_request();
        let case = desk.open(mode, &staged);
        assert_eq!(case.can_share_again, expected);
        assert_eq!(
            accepted(&mut desk, Action::ShareAgain {}),
            case.can_share_again
        );
    }
}
