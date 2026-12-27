//! La etiqueta de un expediente es solo lo que la persona escribió.
use super::*;

fn cases_of(view: View) -> Vec<CaseSummary> {
    let Screen::Cases { cases, .. } = view.screen else {
        panic!("Lista de expedientes")
    };
    cases
}

/// Un expediente sin etiqueta llega sin ella y con el principio de su recibo.
#[test]
fn label_of_an_unlabelled_case_is_absent_and_its_receipt_is_shortened() {
    let (mut desk, staged) = Desk::with_grant();
    desk.unlock(DesktopMode::Viewer);
    let listed = cases_of(desk.run(Action::List(List { page: 0 })));
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].label, None);
    assert_eq!(listed[0].id, staged.receipt_id);
    assert!(listed[0].id.starts_with(&listed[0].short_id));
    assert!(listed[0].short_id.len() < listed[0].id.len());
    assert_eq!(listed[0].short_id.chars().count(), 8);
}

/// La etiqueta que escribió la persona llega intacta, aunque se parezca al
/// nombre que la interfaz compone.
#[test]
fn label_of_a_case_is_only_what_the_person_wrote() {
    let mut desk = Desk::unlocked(DesktopMode::Source);
    desk.draft_of(&["Texto ficticio"]);
    let written = "Recibo de marzo…";
    let preview_id = preview_id(desk.run(Action::PreviewInitial(PreviewInitial {
        label: written.into(),
        slots: vec![1],
    })));
    desk.save_to(desk.file("etiquetada.slines"));
    desk.run(Action::Commit(Commit {
        preview_id,
        confirm_all: true,
        codes: false,
        file: None,
    }));
    let listed = cases_of(desk.run(Action::List(List { page: 0 })));
    assert_eq!(listed[0].label.as_deref(), Some(written));
}
