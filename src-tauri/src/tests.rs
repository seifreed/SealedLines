use super::*;
use sealedlines_diagnostics::testing::{capture, named};
use serde::Deserialize;
use serde::de::IntoDeserializer;
use serde::de::value::{Error, MapDeserializer};

const SENTINEL: &str = "texto de una conversación";

fn kind_from(text: &str) -> Result<UiErrorKind, Error> {
    UiErrorKind::deserialize(text.into_deserializer())
}

#[test]
fn ui_error_kind_solo_admite_la_lista_cerrada() {
    assert_eq!(kind_from("render").unwrap(), UiErrorKind::Render);
    assert_eq!(
        kind_from("unhandled_error").unwrap(),
        UiErrorKind::UnhandledError
    );
    assert_eq!(
        kind_from("unhandled_rejection").unwrap(),
        UiErrorKind::UnhandledRejection
    );
    assert_eq!(kind_from("ipc_rejected").unwrap(), UiErrorKind::IpcRejected);
    for rejected in ["Render", "otro", "", SENTINEL, "render "] {
        assert!(kind_from(rejected).is_err(), "{rejected:?}");
    }
}

#[test]
fn ui_error_kind_rechaza_campos_y_texto_libre() {
    let with_text = MapDeserializer::<_, Error>::new([("render", SENTINEL)].into_iter());
    assert!(UiErrorKind::deserialize(with_text).is_err());
    let with_fields =
        MapDeserializer::<_, Error>::new([("kind", "render"), ("message", SENTINEL)].into_iter());
    assert!(UiErrorKind::deserialize(with_fields).is_err());
}

#[test]
fn ui_error_registra_solo_el_tipo() {
    let ((), events) = capture(|| {
        log_ui_error(UiErrorKind::Render);
        log_ui_error(UiErrorKind::UnhandledError);
        log_ui_error(UiErrorKind::UnhandledRejection);
        log_ui_error(UiErrorKind::IpcRejected);
    });
    let reported = named(&events, "ui.error");
    let seen: Vec<_> = reported
        .iter()
        .map(|event| {
            (
                event["kind"].as_str().unwrap(),
                event["level"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        seen,
        [
            ("render", "ERROR"),
            ("unhandled_error", "ERROR"),
            ("unhandled_rejection", "ERROR"),
            ("ipc_rejected", "WARN"),
        ]
    );
    assert_eq!(events.len(), 4);
}

#[test]
fn revocar_cierra_con_el_candado_libre() {
    let vault = Mutex::new(true);
    let (outcome, events) = capture(|| {
        let outcome = lock_on_revoke(&vault, |open| *open = false);
        log_revoke(reason::SUSPEND, outcome);
        outcome
    });
    assert_eq!(outcome, RevokeLock::Locked);
    assert!(!*vault.lock().unwrap());
    assert_eq!(named(&events, "session.revoked")[0]["reason"], "suspend");
    assert!(named(&events, "session.revoke_after_poison").is_empty());
}

#[test]
fn revocar_cierra_aunque_el_candado_este_envenenado() {
    let vault = Arc::new(Mutex::new(true));
    let poisoner = vault.clone();
    let _ = std::thread::spawn(move || {
        let _guard = poisoner.lock().unwrap();
        // Sin mensaje: el fallo solo sirve para envenenar el candado.
        std::panic::resume_unwind(Box::new(()));
    })
    .join();
    assert!(vault.is_poisoned());
    let (outcome, events) = capture(|| {
        let outcome = lock_on_revoke(&vault, |open| *open = false);
        log_revoke(reason::WINDOW_CLOSED, outcome);
        outcome
    });
    assert_eq!(outcome, RevokeLock::Recovered);
    assert!(!*vault.lock().unwrap_or_else(|e| e.into_inner()));
    // El candado sigue envenenado: `dispatch` continúa pidiendo reiniciar.
    assert!(vault.is_poisoned());
    assert_eq!(named(&events, "session.revoked").len(), 1);
    let recovered = named(&events, "session.revoke_after_poison");
    assert_eq!(recovered.len(), 1);
    assert_eq!(recovered[0]["level"], "ERROR");
    assert_eq!(recovered[0]["reason"], "window_closed");
}

#[test]
fn revocar_no_espera_a_una_operacion_en_curso() {
    let vault = Mutex::new(true);
    let held = vault.lock().unwrap();
    let (outcome, events) = capture(|| {
        let outcome = lock_on_revoke(&vault, |open| *open = false);
        log_revoke(reason::SESSION_LOCK, outcome);
        outcome
    });
    assert_eq!(outcome, RevokeLock::Busy);
    assert!(*held);
    assert_eq!(named(&events, "session.revoked").len(), 1);
    assert!(named(&events, "session.revoke_after_poison").is_empty());
}

#[test]
fn revocar_cierra_un_controlador_real_envenenado() {
    let shared = Arc::new(Shared {
        controller: Mutex::new(Controller::new(std::env::temp_dir().join(format!(
            "sealedlines-prueba-{}",
            sealedlines_diagnostics::new_correlation_id()
        )))),
        revoked: AtomicBool::new(false),
        monitor_ready: AtomicBool::new(true),
        poison_logged: AtomicBool::new(false),
        reader_open: AtomicBool::new(false),
    });
    let poisoner = shared.clone();
    let _ = std::thread::spawn(move || {
        let _guard = poisoner.controller.lock().unwrap();
        std::panic::resume_unwind(Box::new(()));
    })
    .join();
    assert_eq!(shared.enforce_lock(), RevokeLock::Recovered);
    assert!(shared.revoked.load(Ordering::SeqCst));
    let mut controller = shared.controller.lock().unwrap_or_else(|e| e.into_inner());
    assert!(controller.view().locked);
}

#[test]
fn la_camara_sigue_al_lector_del_nucleo_y_se_retira_al_revocar() {
    struct NoDialogs;
    impl Dialogs for NoDialogs {
        fn open(&self, _: bool) -> Option<PathBuf> {
            None
        }
        fn save(&self, _: &str) -> Option<PathBuf> {
            None
        }
    }
    let root = std::env::temp_dir().join(format!(
        "sealedlines-prueba-{}",
        sealedlines_diagnostics::new_correlation_id()
    ));
    let shared = Shared {
        controller: Mutex::new(Controller::new(root.clone())),
        revoked: AtomicBool::new(false),
        monitor_ready: AtomicBool::new(true),
        poison_logged: AtomicBool::new(false),
        reader_open: AtomicBool::new(false),
    };
    let mut controller = shared.controller.lock().unwrap();
    // Bloqueado, el lector no se abre y la cámara no se concede.
    let view = controller.dispatch(Action::ScanStart {}, &NoDialogs);
    assert!(view.error.is_some());
    assert!(!reader_open(&view));
    // Pantallas que no son el lector: sin cámara.
    assert!(!reader_open(
        &controller.dispatch(Action::Home {}, &NoDialogs)
    ));
    assert!(!reader_open(
        &controller.dispatch(Action::Demo {}, &NoDialogs)
    ));
    drop(controller);
    // La revocación retira el permiso aunque quedara concedido.
    shared.reader_open.store(true, Ordering::SeqCst);
    shared.enforce_lock();
    assert!(!shared.reader_open.load(Ordering::SeqCst));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn el_controlador_envenenado_se_anota_una_sola_vez() {
    let shared = Shared {
        controller: Mutex::new(Controller::new(std::env::temp_dir().join(format!(
            "sealedlines-prueba-{}",
            sealedlines_diagnostics::new_correlation_id()
        )))),
        revoked: AtomicBool::new(false),
        monitor_ready: AtomicBool::new(true),
        poison_logged: AtomicBool::new(false),
        reader_open: AtomicBool::new(false),
    };
    // El sondeo de la interfaz repite la llamada cada segundo.
    let ((), events) = capture(|| {
        for _ in 0..120 {
            log_controller_poisoned(&shared.poison_logged);
        }
    });
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["event_name"], "ipc.controller_poisoned");
    assert_eq!(events[0]["level"], "ERROR");
    // Otro proceso (otro estado compartido) vuelve a anotarlo.
    let ((), events) = capture(|| log_controller_poisoned(&AtomicBool::new(false)));
    assert_eq!(named(&events, "ipc.controller_poisoned").len(), 1);
}

#[test]
fn el_fallo_de_arranque_solo_deja_una_palabra_fija() {
    let private = "/Users/CENTINELA/secreto";
    let cases = [
        (
            tauri::Error::Io(std::io::Error::other(private.to_owned())),
            "io",
        ),
        (
            tauri::Error::CurrentDir(std::io::Error::other(private.to_owned())),
            "io",
        ),
        (tauri::Error::AssetNotFound(private.into()), "asset"),
        (
            tauri::Error::WindowLabelAlreadyExists(private.into()),
            "window",
        ),
        (
            tauri::Error::WebviewLabelAlreadyExists(private.into()),
            "webview",
        ),
        (
            tauri::Error::PluginInitialization(private.into(), private.into()),
            "plugin",
        ),
        (tauri::Error::NonUtf8Path(private.into()), "path"),
        (tauri::Error::FailedToReceiveMessage, "other"),
    ];
    for (error, token) in cases {
        assert_eq!(start_error_token(&error), token);
        let ((), events) = capture(|| {
            tracing::error!(
                event_name = "app.start_failed",
                error_type = start_error_token(&error),
                "No se pudo iniciar SealedLines"
            );
        });
        assert_eq!(events[0]["error_type"], token);
        let text = serde_json_text(&events);
        assert!(!text.contains("CENTINELA") && !text.contains("[redacted]"));
    }
}

#[test]
fn los_motivos_y_avisos_salen_sin_redactar() {
    let reasons = [
        reason::WINDOW_CLOSED,
        reason::SUSPEND,
        reason::SESSION_LOCK,
        reason::SESSION_INACTIVE,
        reason::MONITOR_LOST,
        reason::POWER_MONITOR,
    ];
    assert_eq!(
        reasons,
        [
            "window_closed",
            "suspend",
            "session_lock",
            "session_inactive",
            "monitor_lost",
            "power_monitor",
        ]
    );
    let ((), events) = capture(|| {
        for reason in reasons {
            log_revoke(reason, RevokeLock::Locked);
        }
        emit_failed("privacy-lock");
        emit_failed("vault-status");
        assert!(!authorized("otra", "dispatch"));
        assert!(!authorized("otra", "report_ui_error"));
        assert!(authorized("main", "dispatch"));
    });
    let logged: Vec<_> = named(&events, "session.revoked")
        .iter()
        .map(|event| event["reason"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(logged, reasons);
    let kinds: Vec<_> = named(&events, "ipc.emit_failed")
        .iter()
        .map(|event| event["kind"].clone())
        .collect();
    assert_eq!(kinds, ["privacy-lock", "vault-status"]);
    let refused = named(&events, "ipc.unauthorized_window");
    assert_eq!(refused.len(), 2);
    assert_eq!(refused[0]["level"], "WARN");
    assert_eq!(refused[1]["command"], "report_ui_error");
    let text = serde_json_text(&events);
    assert!(!text.contains("[redacted]"), "{text}");
    assert!(!text.contains("otra"));
    let ((), events) = capture(|| {
        tracing::info!(
            event_name = "app.started",
            version = env!("CARGO_PKG_VERSION"),
            platform = platform().as_str(),
            "Aplicación iniciada"
        );
    });
    assert_eq!(events[0]["platform"], platform().as_str());
    assert_eq!(events[0]["version"], env!("CARGO_PKG_VERSION"));
}

fn serde_json_text<T: std::fmt::Debug>(events: &[T]) -> String {
    format!("{events:?}")
}
