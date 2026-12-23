//! El registro no filtra rutas, frases, texto, etiquetas ni identificadores.
use super::*;

const LEAK_PHRASE: &str = "FRASE_CENTINELA_de_acceso_91";

const LEAK_WRONG: &str = "OTRA_FRASE_CENTINELA_err_92";

const LEAK_FOLDER: &str = "CARPETA_CENTINELA_";

const LEAK_FILE: &str = "ARCHIVO_CENTINELA";

const LEAK_TEXT: &str = "TEXTO_CENTINELA_PRIVADO";

const LEAK_LABEL: &str = "ETIQUETA_CENTINELA";

/// Eventos por los que la prueba de fugas debe pasar: éxitos, avisos y errores.
const LEAK_EVENTS: [&str; 32] = [
    "vault.create",
    "vault.open",
    "vault.close",
    "vault.migrate",
    "vault.save",
    "vault.key_rejected",
    "vault.lock_contention",
    "vault.open_rejected",
    "vault.create_rejected",
    "vault.mode_mismatch",
    "vault.stale_write",
    "vault.write_failed",
    "outbox.reserve",
    "outbox.read",
    "outbox.mark_written",
    "outbox.not_found",
    "outbox.list",
    "case.load",
    "case.list",
    "case.not_found",
    "case.delete",
    "case.delete_refused",
    "file.read",
    "file.read_rejected",
    "file.overwrite_refused",
    "privacy.directory_failed",
    "delivery.pending",
    "delivery.written",
    "delivery.accept_initial",
    "delivery.accept_grant",
    "delivery.rejected",
    "issuance.label_taken",
];

/// Carpeta y nombres de archivo con centinelas que no pueden salir en un registro.
struct LeakBench {
    directory: tempfile::TempDir,
}

impl LeakBench {
    fn new() -> Self {
        let directory = tempfile::Builder::new()
            .prefix(LEAK_FOLDER)
            .tempdir()
            .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(directory.path(), std::fs::Permissions::from_mode(0o700))
                .unwrap();
        }
        Self { directory }
    }
    fn file(&self, name: &str) -> PathBuf {
        self.directory.path().join(format!("{LEAK_FILE}_{name}"))
    }
    fn draft(&self) -> SourceCase {
        issue_v1(
            (1..=3)
                .map(|n| sealedlines_protocol::FrozenLine {
                    // El protocolo solo admite alias de una letra.
                    alias: if n == 2 { "B" } else { "A" }.into(),
                    text: format!("{LEAK_TEXT} número {n}"),
                })
                .collect(),
            LEAK_LABEL.into(),
        )
        .unwrap()
    }
    /// Textos que ningún evento puede contener.
    fn forbidden(&self, identifiers: Vec<String>) -> Vec<String> {
        let folder = self.directory.path().to_string_lossy().into_owned();
        let folder_name = self
            .directory
            .path()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let mut forbidden: Vec<String> = [
            LEAK_PHRASE,
            LEAK_WRONG,
            "corta",
            LEAK_FOLDER,
            LEAK_FILE,
            LEAK_TEXT,
            LEAK_LABEL,
            "CENTINELA",
            ".slines",
            ".db",
            ".txt",
            ".zip",
        ]
        .map(String::from)
        .to_vec();
        forbidden.push(folder);
        forbidden.push(folder_name);
        if let Some(temporary) = std::env::temp_dir().to_str() {
            forbidden.push(temporary.trim_end_matches('/').to_owned());
        }
        forbidden.extend(identifiers);
        forbidden
    }
}

#[test]
fn log_never_leaks_paths_phrases_text_labels_or_identifiers() {
    let _serial = crate::test_support::TEST_LOCK.lock();
    let bench = LeakBench::new();
    let (identifiers, events) = capture_all(|| bench.exercise());
    assert_clean(&events);
    // La prueba no es vacía: ha pasado por éxitos, avisos y errores.
    for name in LEAK_EVENTS {
        assert!(!named(&events, name).is_empty(), "falta {name}");
    }
    let all: String = events.iter().map(|e| format!("{e}\n")).collect();
    for secret in &bench.forbidden(identifiers) {
        assert!(secret.len() >= 3, "centinela demasiado corto");
        assert!(!all.contains(secret.as_str()), "fuga de {secret:?}");
    }
}

mod exercise;
