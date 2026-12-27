//! Ejemplo ficticio: usa el verificador real, no crea almacenes y nada de lo
//! que hace sobrevive a salir de él.
use super::*;

/// Avanza el ejemplo una etapa: pedir, y después conceder o denegar.
fn step(desk: &mut Desk, approve: bool) -> View {
    desk.run(Action::DemoStep(DemoStep { approve }))
}
/// Ejemplo recorrido hasta la ampliación concedida. Devuelve su última vista.
fn granted_demo(desk: &mut Desk) -> View {
    desk.run(open_demo());
    step(desk, true);
    step(desk, true)
}

#[test]
fn v18_demo_start_shows_no_private_text() {
    let mut desk = Desk::memory();
    let view = desk.run(open_demo());
    assert!(!serde_json::to_string(&view).unwrap().contains("La cita"));
}
/// La fuente ve su tramo, sin relleno: tres mensajes contiguos del recibo.
#[test]
fn v18_demo_consent_shows_the_source_its_span_without_padding() {
    let mut desk = Desk::memory();
    desk.run(open_demo());
    let preview = desk.run(Action::DemoStep(DemoStep { approve: true }));
    let Screen::Demo { lines, script, .. } = preview.screen else {
        panic!("Falta consentimiento ficticio")
    };
    assert_eq!(lines.len(), 3);
    assert!(matches!(lines[0], Line::Private { position } if script.withheld == [position]));
    assert!(matches!(lines[1], Line::Revealed { position, .. } if position == script.requested));
    assert!(
        matches!(lines[2], Line::Revealed { position, .. } if position == script.delivered),
        "El mensaje entregado ya está autorizado y debe permanecer en el acumulado"
    );
    assert_eq!(
        [script.requested, script.delivered],
        [script.withheld[0] + 1, script.withheld[0] + 2]
    );
}
/// La ampliación pasa por el verificador real: el lector acaba leyendo el texto.
#[test]
fn v18_demo_granted_message_is_read_by_the_real_verifier() {
    let mut desk = Desk::memory();
    let view = granted_demo(&mut desk);
    assert!(
        serde_json::to_string(&view)
            .unwrap()
            .contains("Voy a denunciar")
    );
}
/// Sobre disco real: ni empezar el ejemplo ni recorrerlo crea un almacén.
#[test]
fn v18_demo_creates_no_store() {
    let mut desk = Desk::disk();
    let root = desk.vaults();
    desk.run(open_demo());
    assert!(!root.exists());
    step(&mut desk, true);
    step(&mut desk, true);
    assert!(!root.exists());
}

#[test]
fn demo_denial_delivers_nothing_more() {
    let mut desk = Desk::memory();
    desk.run(open_demo());
    desk.run(Action::DemoStep(DemoStep { approve: true }));
    let denied = desk.run(Action::DemoStep(DemoStep { approve: false }));
    assert!(matches!(denied.notice, Some(Notice::DemoDenied { .. })));
    assert_eq!(probe::demo_deliveries(&desk.controller), 1);
    assert!(
        !serde_json::to_string(&denied)
            .unwrap()
            .contains("Voy a denunciar")
    );
}
/// Una copia alterada o de otro recibo se rechaza y el lector queda como estaba.
#[test]
fn demo_discrepancies_are_named_and_change_nothing() {
    let mut desk = Desk::memory();
    granted_demo(&mut desk);
    let id = probe::demo_receipt(&desk.controller);
    let before = probe::demo_snapshot(&desk.controller);
    for different_receipt in [false, true] {
        let view = desk.run(Action::DemoCheck(DemoCheck { different_receipt }));
        let expected = if different_receipt {
            Notice::DemoOtherReceipt
        } else {
            Notice::DemoTampered
        };
        assert_eq!(view.notice, Some(expected));
        assert_eq!(id, probe::demo_receipt(&desk.controller));
        assert_eq!(before, probe::demo_snapshot(&desk.controller));
        let json = serde_json::to_string(&view).unwrap();
        assert!(json.contains("Voy a denunciar") && json.contains("Si haces eso"));
        assert!(!json.contains("La cita"));
    }
}
#[test]
fn demo_recipient_gets_the_files_that_were_authorised() {
    let mut desk = Desk::memory();
    granted_demo(&mut desk);
    let view = desk.run(Action::DemoRecipient {});
    let Screen::Demo {
        files: Some(files), ..
    } = view.screen
    else {
        panic!("Archivos autorizados")
    };
    assert_eq!(files.len(), 3);
    for file in files {
        read_document(Document::Envelope, file.as_bytes()).unwrap();
    }
}
#[test]
fn demo_restart_issues_another_receipt() {
    let mut desk = Desk::memory();
    desk.run(open_demo());
    let id = probe::demo_receipt(&desk.controller);
    desk.run(open_demo());
    assert_ne!(id, probe::demo_receipt(&desk.controller));
}
/// Sobre disco real: al salir no queda ejemplo en memoria ni almacén, y otra
/// sesión sobre la misma carpeta tampoco lo encuentra.
#[test]
fn demo_left_behind_is_neither_in_memory_nor_on_disk() {
    let mut desk = Desk::disk();
    let root = desk.vaults();
    granted_demo(&mut desk);
    desk.run(Action::DemoRecipient {});
    desk.run(Action::Home {});
    assert!(!probe::has_demo(&desk.controller) && !root.exists());
    // Otra sesión sobre la misma carpeta no encuentra almacén de ningún modo.
    let mut other = disk_controller(root.clone());
    for mode in [DesktopMode::Source, DesktopMode::Viewer] {
        let view = other.dispatch(Action::SelectMode(SelectMode { mode }), &desk.dialogs);
        assert!(matches!(view.screen, Screen::Unlock { exists: false }));
    }
    assert!(!root.exists());
}

/// Auditoría 6, opcional 11: el ejemplo enseña los textos que redacta la
/// interfaz en el idioma de la persona; el núcleo no escribe ninguno.
#[test]
fn demo_shows_the_conversation_the_interface_words() {
    let mut desk = Desk::memory();
    let view = desk.run(Action::Demo(Demo {
        label: "Fictitious example".into(),
        other_label: "Another fictitious recipient".into(),
        texts: ["First line.", "Second line.", "Third synthetic line."]
            .map(String::from)
            .to_vec(),
    }));
    let json = serde_json::to_string(&view).unwrap();
    assert!(json.contains("Third synthetic line."));
    assert!(!json.contains("Si haces eso"));
    assert!(!json.contains("First line."));
}

/// Sin los tres mensajes del guion no hay ejemplo que abrir.
#[test]
fn demo_without_the_three_messages_of_the_script_is_refused() {
    let mut desk = Desk::memory();
    let view = desk.attempt(Action::Demo(Demo {
        label: "Ejemplo ficticio".into(),
        other_label: "Otro destinatario ficticio".into(),
        texts: vec!["Un solo mensaje.".into()],
    }));
    assert_eq!(view.error, Some(Refusal::ReviewDraft));
    assert!(!probe::has_demo(&desk.controller));
}

/// Comprobar una copia alterada antes de que haya nada concedido se
/// rechaza: no se da por rechazada una copia que no se llegó a ensayar.
#[test]
fn demo_check_before_anything_is_granted_is_refused() {
    let mut desk = Desk::memory();
    desk.run(open_demo());
    let refused = desk.attempt(Action::DemoCheck(DemoCheck {
        different_receipt: false,
    }));
    assert_eq!(refused.error, Some(Refusal::DemoNotGranted));
    assert_eq!(refused.error_code, Some("UI_STATE"));
    assert_eq!(refused.notice, Some(Notice::DemoStarted));
}

/// Ensayar una copia retira de la pantalla los archivos del destinatario.
#[test]
fn demo_check_takes_the_recipient_files_off_the_screen() {
    let mut desk = Desk::memory();
    granted_demo(&mut desk);
    desk.run(Action::DemoRecipient {});
    let view = desk.run(Action::DemoCheck(DemoCheck {
        different_receipt: true,
    }));
    assert!(matches!(view.screen, Screen::Demo { files: None, .. }));
}

/// Cada paso del ejemplo consta una vez, con palabras fijas y cuentas.
#[test]
fn diag_demo_steps_are_noted_with_fixed_words() {
    let mut desk = Desk::memory();
    let only = |events: &[Value], name: &str| {
        let found = named(events, name);
        assert_eq!(found.len(), 1, "{name}: {events:?}");
        found[0].clone()
    };
    let (_, events) = capture(|| desk.run(open_demo()));
    assert_eq!(only(&events, "demo.started")["level"], "INFO");
    let (_, events) = capture(|| step(&mut desk, true));
    let asked = only(&events, "demo.step");
    assert_eq!(
        (&asked["stage"], &asked["approve"]),
        (&Value::from("requested"), &Value::from(true))
    );
    let (_, events) = capture(|| step(&mut desk, false));
    let denied = only(&events, "demo.step");
    assert_eq!(denied["approve"], false);
    let mut desk = Desk::memory();
    granted_demo(&mut desk);
    let (_, events) = capture(|| desk.run(Action::DemoRecipient {}));
    assert_eq!(only(&events, "demo.recipient")["count"], 3);
    let (_, events) = capture(|| {
        desk.run(Action::DemoCheck(DemoCheck {
            different_receipt: false,
        }))
    });
    let checked = only(&events, "demo.check");
    assert_eq!(
        (&checked["kind"], &checked["result"]),
        (&Value::from("tampered"), &Value::from("rejected"))
    );
}
