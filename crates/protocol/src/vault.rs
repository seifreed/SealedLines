//! Almacenes independientes con SQLCipher real. Nunca hay recuperación en claro.
use crate::{SourceCase, ViewerCase};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use std::{
    fs::{File, OpenOptions},
    path::Path,
};
use zeroize::Zeroizing;

// Los procesos del harness no deben heredar fugazmente bloqueos de otras pruebas.
#[cfg(test)]
pub(crate) static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Source,
    Viewer,
}
impl Mode {
    fn name(self) -> &'static str {
        match self {
            Self::Source => "source",
            Self::Viewer => "viewer",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VaultError {
    Phrase,
    Exists,
    Open,
    Engine,
    Mode,
    Locked,
    Write,
}
impl VaultError {
    /// Código estable para diagnóstico; no contiene datos del usuario.
    pub fn code(self) -> &'static str {
        match self {
            Self::Phrase => "VAULT_PHRASE",
            Self::Exists => "VAULT_EXISTS",
            Self::Open => "VAULT_OPEN",
            Self::Engine => "VAULT_ENGINE",
            Self::Mode => "VAULT_MODE",
            Self::Locked => "VAULT_LOCKED",
            Self::Write => "VAULT_WRITE",
        }
    }
}
impl std::fmt::Display for VaultError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Phrase => "Revisa la frase y su confirmación (15 caracteres a 512 bytes)",
            Self::Exists => "El almacén ya existe. No se ha sustituido",
            Self::Open => "No se puede abrir el almacén",
            Self::Engine => "El cifrado local no está disponible",
            Self::Mode => "El almacén pertenece a otro modo",
            Self::Locked => "El almacén está abierto en otra sesión",
            Self::Write => "No se pudo guardar la operación",
        })
    }
}
impl std::error::Error for VaultError {}

pub struct Vault {
    connection: Connection,
    _lock: File,
    mode: Mode,
    cipher_version: String,
}
impl Vault {
    pub fn create(
        path: &Path,
        mode: Mode,
        phrase: Zeroizing<String>,
        confirmation: Zeroizing<String>,
    ) -> Result<Self, VaultError> {
        validate_phrase(&phrase)?;
        if phrase.as_str() != confirmation.as_str() {
            return Err(VaultError::Phrase);
        }
        private_parent(path)?;
        let mut options = OpenOptions::new();
        options.read(true).write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let file = options.open(path).map_err(|error| {
            if error.kind() == std::io::ErrorKind::AlreadyExists {
                VaultError::Exists
            } else {
                VaultError::Open
            }
        })?;
        drop(file);
        #[cfg(windows)]
        crate::privacy::restrict(path).map_err(|_| VaultError::Open)?;
        let file = lock_file(path)?;
        let mut vault = Self::connect(path, mode, &phrase, file)?;
        let transaction = vault
            .connection
            .transaction()
            .map_err(|_| VaultError::Write)?;
        transaction.execute_batch("CREATE TABLE meta (id INTEGER PRIMARY KEY CHECK(id=1), marker TEXT NOT NULL, mode TEXT NOT NULL); PRAGMA user_version=1;").map_err(|_| VaultError::Write)?;
        transaction
            .execute(
                "INSERT INTO meta VALUES (1, 'sealedlines-vault', ?1)",
                [mode.name()],
            )
            .map_err(|_| VaultError::Write)?;
        transaction.commit().map_err(|_| VaultError::Write)?;
        vault.migrate()?;
        Ok(vault)
    }
    pub fn unlock(path: &Path, mode: Mode, phrase: Zeroizing<String>) -> Result<Self, VaultError> {
        validate_phrase(&phrase)?;
        private_parent(path)?;
        let metadata = std::fs::symlink_metadata(path).map_err(|_| VaultError::Open)?;
        if !metadata.file_type().is_file() || metadata.len() == 0 {
            return Err(VaultError::Open);
        }
        #[cfg(windows)]
        crate::privacy::restrict(path).map_err(|_| VaultError::Open)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if metadata.permissions().mode() & 0o077 != 0 {
                return Err(VaultError::Open);
            }
        }
        let file = lock_file(path)?;
        let mut vault = Self::connect(path, mode, &phrase, file)?;
        let version: u32 = vault
            .connection
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .map_err(|_| VaultError::Open)?;
        if !matches!(version, 1..=3) {
            return Err(VaultError::Open);
        }
        let (marker, stored_mode): (String, String) = vault
            .connection
            .query_row("SELECT marker, mode FROM meta WHERE id=1", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .map_err(|_| VaultError::Open)?;
        if marker != "sealedlines-vault" {
            return Err(VaultError::Open);
        }
        if stored_mode != mode.name() {
            return Err(VaultError::Mode);
        }
        vault.migrate()?;
        Ok(vault)
    }
    fn migrate(&mut self) -> Result<(), VaultError> {
        let version: u32 = self
            .connection
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .map_err(|_| VaultError::Open)?;
        if version == 3 {
            return Ok(());
        }
        if !matches!(version, 1 | 2) {
            return Err(VaultError::Open);
        }
        let tx = self
            .connection
            .transaction()
            .map_err(|_| VaultError::Write)?;
        if version == 1 {
            tx.execute_batch("CREATE TABLE cases (receipt_id TEXT PRIMARY KEY NOT NULL, label TEXT UNIQUE, revision INTEGER NOT NULL CHECK(revision>=0), state BLOB NOT NULL);").map_err(|_| VaultError::Write)?;
        }
        tx.execute_batch("CREATE TABLE outbox (receipt_id TEXT NOT NULL REFERENCES cases(receipt_id) ON DELETE CASCADE, operation_id TEXT NOT NULL, bytes BLOB NOT NULL, written INTEGER NOT NULL DEFAULT 0 CHECK(written IN (0,1)), PRIMARY KEY(receipt_id,operation_id)); PRAGMA user_version=3;").map_err(|_| VaultError::Write)?;
        tx.commit().map_err(|_| VaultError::Write)
    }
    pub fn save_source(&mut self, case: &SourceCase) -> Result<(), VaultError> {
        self.require(Mode::Source)?;
        let state = case.snapshot().map_err(|_| VaultError::Write)?;
        self.save(
            case.receipt_id(),
            Some(case.recipient_label()),
            case.revision(),
            &state,
            None,
        )
    }
    pub fn save_viewer(&mut self, case: &ViewerCase) -> Result<(), VaultError> {
        self.require(Mode::Viewer)?;
        let state = case.snapshot().map_err(|_| VaultError::Write)?;
        self.save(case.receipt_id(), None, case.revision(), &state, None)
    }
    pub(crate) fn require(&self, mode: Mode) -> Result<(), VaultError> {
        if self.mode != mode {
            return Err(VaultError::Mode);
        }
        Ok(())
    }
    fn save(
        &mut self,
        id: &str,
        label: Option<&str>,
        revision: u64,
        state: &[u8],
        operation: Option<(&str, &[u8])>,
    ) -> Result<(), VaultError> {
        let revision = i64::try_from(revision).map_err(|_| VaultError::Write)?;
        let tx = self
            .connection
            .transaction()
            .map_err(|_| VaultError::Write)?;
        let old: Option<(i64, Vec<u8>)> = tx
            .query_row(
                "SELECT revision,state FROM cases WHERE receipt_id=?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|_| VaultError::Write)?;
        if let Some((old_revision, old_state)) = old {
            let old_state = Zeroizing::new(old_state);
            if !(old_revision == revision && old_state.as_slice() == state)
                && old_revision.checked_add(1) != Some(revision)
            {
                return Err(VaultError::Write);
            }
        }
        tx.execute("INSERT INTO cases VALUES (?1,?2,?3,?4) ON CONFLICT(receipt_id) DO UPDATE SET label=excluded.label,revision=excluded.revision,state=excluded.state",
            rusqlite::params![id,label,revision,state]).map_err(|_| VaultError::Write)?;
        if let Some((operation, bytes)) = operation {
            let existing: Option<Vec<u8>> = tx
                .query_row(
                    "SELECT bytes FROM outbox WHERE receipt_id=?1 AND operation_id=?2",
                    [id, operation],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|_| VaultError::Write)?;
            if existing.as_ref().is_some_and(|b| b != bytes) {
                return Err(VaultError::Write);
            }
            tx.execute(
                "INSERT OR IGNORE INTO outbox(receipt_id,operation_id,bytes) VALUES (?1,?2,?3)",
                rusqlite::params![id, operation, bytes],
            )
            .map_err(|_| VaultError::Write)?;
        }
        tx.commit().map_err(|_| VaultError::Write)
    }
    pub(crate) fn reserve_source(
        &mut self,
        case: &SourceCase,
        request: Option<&str>,
    ) -> Result<String, VaultError> {
        self.require(Mode::Source)?;
        let state = case.snapshot().map_err(|_| VaultError::Write)?;
        let bytes = case.retry_export(request).map_err(|_| VaultError::Write)?;
        let operation = request.unwrap_or("initial");
        self.save(
            case.receipt_id(),
            Some(case.recipient_label()),
            case.revision(),
            &state,
            Some((operation, &bytes)),
        )?;
        Ok(operation.into())
    }
    pub(crate) fn reserve_request(
        &mut self,
        case: &ViewerCase,
        position: u16,
    ) -> Result<String, VaultError> {
        self.require(Mode::Viewer)?;
        let state = case.snapshot().map_err(|_| VaultError::Write)?;
        let bytes = case
            .request_bytes(position)
            .map_err(|_| VaultError::Write)?;
        let envelope = crate::read_document(crate::Document::Envelope, bytes)
            .map_err(|_| VaultError::Write)?;
        let operation = envelope["requestId"].as_str().ok_or(VaultError::Write)?;
        self.save(
            case.receipt_id(),
            None,
            case.revision(),
            &state,
            Some((operation, bytes)),
        )?;
        Ok(operation.into())
    }
    pub(crate) fn outbox(&self, id: &str, operation: &str) -> Result<Vec<u8>, VaultError> {
        self.connection
            .query_row(
                "SELECT bytes FROM outbox WHERE receipt_id=?1 AND operation_id=?2",
                [id, operation],
                |r| r.get(0),
            )
            .map_err(|_| VaultError::Open)
    }
    pub(crate) fn mark_written(&mut self, id: &str, operation: &str) -> Result<(), VaultError> {
        let changed = self
            .connection
            .execute(
                "UPDATE outbox SET written=1 WHERE receipt_id=?1 AND operation_id=?2",
                [id, operation],
            )
            .map_err(|_| VaultError::Write)?;
        if changed != 1 {
            return Err(VaultError::Write);
        }
        Ok(())
    }
    fn load(&self, id: &str) -> Result<(u64, Zeroizing<Vec<u8>>), VaultError> {
        let (revision, bytes): (i64, Vec<u8>) = self
            .connection
            .query_row(
                "SELECT revision,state FROM cases WHERE receipt_id=?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|_| VaultError::Open)?;
        Ok((
            u64::try_from(revision).map_err(|_| VaultError::Open)?,
            Zeroizing::new(bytes),
        ))
    }
    pub fn load_source(&self, id: &str) -> Result<SourceCase, VaultError> {
        self.require(Mode::Source)?;
        let (revision, bytes) = self.load(id)?;
        let case = SourceCase::restore(&bytes).map_err(|_| VaultError::Open)?;
        if case.receipt_id() != id || case.revision() != revision {
            return Err(VaultError::Open);
        }
        Ok(case)
    }
    pub fn load_viewer(&self, id: &str) -> Result<ViewerCase, VaultError> {
        self.require(Mode::Viewer)?;
        let (revision, bytes) = self.load(id)?;
        let case = ViewerCase::restore(&bytes).map_err(|_| VaultError::Open)?;
        if case.receipt_id() != id || case.revision() != revision {
            return Err(VaultError::Open);
        }
        Ok(case)
    }
    pub fn list_cases(&self, page: usize) -> Result<Vec<String>, VaultError> {
        let offset = page
            .checked_mul(100)
            .and_then(|n| i64::try_from(n).ok())
            .ok_or(VaultError::Open)?;
        let mut statement = self
            .connection
            .prepare("SELECT receipt_id FROM cases ORDER BY receipt_id LIMIT 100 OFFSET ?1")
            .map_err(|_| VaultError::Open)?;
        statement
            .query_map([offset], |r| r.get(0))
            .map_err(|_| VaultError::Open)?
            .collect::<Result<_, _>>()
            .map_err(|_| VaultError::Open)
    }
    pub(crate) fn operations(&self, id: &str) -> Result<Vec<(String, bool)>, VaultError> {
        let mut query = self
            .connection
            .prepare(
                "SELECT operation_id,written FROM outbox WHERE receipt_id=?1 ORDER BY operation_id",
            )
            .map_err(|_| VaultError::Open)?;
        query
            .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|_| VaultError::Open)?
            .collect::<Result<_, _>>()
            .map_err(|_| VaultError::Open)
    }
    pub(crate) fn contains_case(&self, id: &str) -> Result<bool, VaultError> {
        self.connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM cases WHERE receipt_id=?1)",
                [id],
                |r| r.get(0),
            )
            .map_err(|_| VaultError::Open)
    }
    pub fn delete_case(&mut self, id: &str, confirmed: bool) -> Result<(), VaultError> {
        if !confirmed {
            return Err(VaultError::Write);
        }
        self.connection
            .execute("DELETE FROM cases WHERE receipt_id=?1", [id])
            .map_err(|_| VaultError::Write)?;
        Ok(())
    }
    fn connect(path: &Path, mode: Mode, phrase: &str, file: File) -> Result<Self, VaultError> {
        let connection = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(|_| VaultError::Open)?;
        // El descriptor y la frase siguen vivos; SQLCipher copia la clave antes de retornar.
        let status = unsafe {
            rusqlite::ffi::sqlite3_key(
                connection.handle(),
                phrase.as_ptr().cast(),
                phrase.len() as i32,
            )
        };
        if status != rusqlite::ffi::SQLITE_OK {
            return Err(VaultError::Engine);
        }
        let cipher_version: String = connection
            .pragma_query_value(None, "cipher_version", |r| r.get(0))
            .map_err(|_| VaultError::Engine)?;
        if cipher_version.is_empty() {
            return Err(VaultError::Engine);
        }
        connection
            .query_row("SELECT count(*) FROM sqlite_master", [], |r| {
                r.get::<_, u32>(0)
            })
            .map_err(|_| VaultError::Open)?;
        connection.execute_batch("PRAGMA foreign_keys=ON; PRAGMA temp_store=MEMORY; PRAGMA journal_mode=DELETE; PRAGMA synchronous=FULL; PRAGMA secure_delete=ON; PRAGMA cipher_memory_security=ON;").map_err(|_| VaultError::Engine)?;
        Ok(Self {
            connection,
            _lock: file,
            mode,
            cipher_version,
        })
    }
    pub fn mode(&self) -> Mode {
        self.mode
    }
    pub fn cipher_version(&self) -> &str {
        &self.cipher_version
    }
    pub fn lock(self) {
        drop(self);
    }
}
fn lock_file(path: &Path) -> Result<File, VaultError> {
    let path = path.with_added_extension("lock");
    if let Ok(metadata) = std::fs::symlink_metadata(&path)
        && !metadata.file_type().is_file()
    {
        return Err(VaultError::Open);
    }
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let file = options.open(&path).map_err(|_| VaultError::Open)?;
    #[cfg(windows)]
    crate::privacy::restrict(&path).map_err(|_| VaultError::Open)?;
    file.try_lock().map_err(|_| VaultError::Locked)?;
    // No borrar el archivo de bloqueo: otra sesión podría conservar su inode abierto.
    Ok(file)
}
fn validate_phrase(phrase: &str) -> Result<(), VaultError> {
    if phrase.chars().count() < 15 || phrase.len() > 512 {
        return Err(VaultError::Phrase);
    }
    Ok(())
}
fn private_parent(path: &Path) -> Result<(), VaultError> {
    let parent = path.parent().ok_or(VaultError::Open)?;
    let metadata = std::fs::metadata(parent).map_err(|_| VaultError::Open)?;
    if !metadata.is_dir() {
        return Err(VaultError::Open);
    }
    #[cfg(windows)]
    crate::privacy::restrict(parent).map_err(|_| VaultError::Open)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o077 != 0 {
            return Err(VaultError::Open);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn private_temp() -> tempfile::TempDir {
        let directory = tempfile::tempdir().unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(directory.path(), std::fs::Permissions::from_mode(0o700))
                .unwrap();
        }
        directory
    }
    fn phrase() -> Zeroizing<String> {
        Zeroizing::new("frase sintética exclusiva de las pruebas".into())
    }
    #[test]
    fn v21_real_cipher_reopen_wrong_phrase_and_no_overwrite() {
        let _serial = TEST_LOCK.lock().unwrap();
        let temp = private_temp();
        let path = temp.path().join("source.db");
        let mut vault = Vault::create(&path, Mode::Source, phrase(), phrase()).unwrap();
        assert!(vault.cipher_version().starts_with('4'));
        vault.connection.execute_batch("CREATE TABLE synthetic (text TEXT NOT NULL); INSERT INTO synthetic VALUES ('MARCADOR_PRIVADO_SQLCIPHER');").unwrap();
        assert!(matches!(
            Vault::unlock(&path, Mode::Source, phrase()),
            Err(VaultError::Locked)
        ));
        vault.lock();
        let before = std::fs::read(&path).unwrap();
        assert!(
            !before
                .windows(b"MARCADOR_PRIVADO_SQLCIPHER".len())
                .any(|w| w == b"MARCADOR_PRIVADO_SQLCIPHER")
        );
        assert!(!before.starts_with(b"SQLite format 3"));
        assert!(matches!(
            Vault::unlock(
                &path,
                Mode::Source,
                Zeroizing::new("otra frase sintética incorrecta".into())
            ),
            Err(VaultError::Open)
        ));
        assert!(matches!(
            Vault::create(&path, Mode::Source, phrase(), phrase()),
            Err(VaultError::Exists)
        ));
        assert_eq!(std::fs::read(&path).unwrap(), before);
        vault = Vault::unlock(&path, Mode::Source, phrase()).unwrap();
        let marker: String = vault
            .connection
            .query_row("SELECT text FROM synthetic", [], |r| r.get(0))
            .unwrap();
        assert_eq!(marker, "MARCADOR_PRIVADO_SQLCIPHER");
        assert_eq!(
            vault
                .connection
                .pragma_query_value(None, "temp_store", |r| r.get::<_, u32>(0))
                .unwrap(),
            2
        );
        let sqlite = if cfg!(target_os = "macos") {
            "/usr/bin/sqlite3"
        } else {
            "sqlite3"
        };
        if let Ok(result) = std::process::Command::new(sqlite)
            .arg(&path)
            .arg("SELECT * FROM synthetic;")
            .output()
        {
            assert!(!result.status.success());
        } else {
            eprintln!("SQLite ordinario no disponible: comprobación externa pendiente");
        }
    }
    #[test]
    fn v27_independent_modes_and_transaction_rollback() {
        let _serial = TEST_LOCK.lock().unwrap();
        let temp = private_temp();
        let source = temp.path().join("source.db");
        let viewer = temp.path().join("viewer.db");
        let vault = Vault::create(&source, Mode::Source, phrase(), phrase()).unwrap();
        vault.lock();
        assert!(matches!(
            Vault::unlock(&source, Mode::Viewer, phrase()),
            Err(VaultError::Mode)
        ));
        let mut vault = Vault::create(&viewer, Mode::Viewer, phrase(), phrase()).unwrap();
        let tx = vault.connection.transaction().unwrap();
        tx.execute_batch("CREATE TABLE rollback_test (id INTEGER PRIMARY KEY); INSERT INTO rollback_test VALUES(1);").unwrap();
        assert!(
            tx.execute("INSERT INTO rollback_test VALUES(1)", [])
                .is_err()
        );
        drop(tx);
        assert!(
            vault
                .connection
                .prepare("SELECT * FROM rollback_test")
                .is_err()
        );
        assert_eq!(vault.mode(), Mode::Viewer);
    }
    #[test]
    fn v21_phrase_policy_missing_file_and_symlinks() {
        let _serial = TEST_LOCK.lock().unwrap();
        let temp = private_temp();
        let path = temp.path().join("absent.db");
        assert!(matches!(
            Vault::unlock(&path, Mode::Source, phrase()),
            Err(VaultError::Open)
        ));
        assert!(!path.exists());
        assert!(matches!(
            Vault::create(
                &path,
                Mode::Source,
                Zeroizing::new("corta".into()),
                phrase()
            ),
            Err(VaultError::Phrase)
        ));
        assert!(!path.exists());
        assert!(matches!(
            Vault::create(
                &path,
                Mode::Source,
                phrase(),
                Zeroizing::new("confirmación diferente".into())
            ),
            Err(VaultError::Phrase)
        ));
        #[cfg(unix)]
        {
            let actual = temp.path().join("actual.db");
            std::fs::write(&actual, b"no modificar").unwrap();
            std::os::unix::fs::symlink(&actual, &path).unwrap();
            assert!(matches!(
                Vault::unlock(&path, Mode::Source, phrase()),
                Err(VaultError::Open)
            ));
            assert_eq!(std::fs::read(actual).unwrap(), b"no modificar");
        }
    }

    #[test]
    fn v03_v05_v19_v26_v27_two_vaults_reopen_and_continue_same_receipt() {
        let _serial = TEST_LOCK.lock().unwrap();
        use crate::{Comparison, FrozenLine, ImportResult, VisibleLine, verify_initial};
        let temp = private_temp();
        let source_path = temp.path().join("source.db");
        let viewer_path = temp.path().join("viewer.db");
        let mut source_vault =
            Vault::create(&source_path, Mode::Source, phrase(), phrase()).unwrap();
        let mut viewer_vault =
            Vault::create(&viewer_path, Mode::Viewer, phrase(), phrase()).unwrap();
        let mut source = SourceCase::new(
            vec![
                FrozenLine {
                    alias: "A".into(),
                    text: "PRIVADO_PERSISTENCIA".into(),
                },
                FrozenLine {
                    alias: "A".into(),
                    text: "Contexto ficticio".into(),
                },
                FrozenLine {
                    alias: "B".into(),
                    text: "Mensaje ficticio".into(),
                },
            ],
            "DESTINO_PRIVADO".into(),
        )
        .unwrap();
        let initial = source
            .decide(source.preview_initial(&[3]).unwrap(), true, false)
            .unwrap()
            .unwrap();
        source_vault.save_source(&source).unwrap();
        let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap()).unwrap();
        viewer_vault.save_viewer(&viewer).unwrap();
        let id = viewer.receipt_id().to_owned();
        viewer.compare_receipt(&id).unwrap();
        viewer_vault.save_viewer(&viewer).unwrap();
        let request = viewer.make_request(2).unwrap();
        viewer_vault.save_viewer(&viewer).unwrap();
        assert!(matches!(
            source_vault.save_viewer(&viewer),
            Err(VaultError::Mode)
        ));
        assert!(matches!(
            viewer_vault.save_source(&source),
            Err(VaultError::Mode)
        ));
        drop(viewer);
        drop(source);
        source_vault.lock();
        viewer_vault.lock();
        let mut source_vault = Vault::unlock(&source_path, Mode::Source, phrase()).unwrap();
        let mut viewer_vault = Vault::unlock(&viewer_path, Mode::Viewer, phrase()).unwrap();
        let mut source = source_vault.load_source(&id).unwrap();
        let mut viewer = viewer_vault.load_viewer(&id).unwrap();
        assert_eq!(viewer.comparison(), Comparison::Matched);
        assert_eq!(source.retry_export(None).unwrap(), initial);
        assert_eq!(viewer.make_request(2).unwrap(), request);
        let grant = source
            .decide(source.preview_request(&request).unwrap(), true, false)
            .unwrap()
            .unwrap();
        source_vault.save_source(&source).unwrap();
        assert_eq!(viewer.incorporate(&grant), Ok(ImportResult::Applied));
        viewer_vault.save_viewer(&viewer).unwrap();
        drop(viewer);
        drop(source);
        source_vault.lock();
        viewer_vault.lock();
        let mut source_vault = Vault::unlock(&source_path, Mode::Source, phrase()).unwrap();
        let viewer_vault = Vault::unlock(&viewer_path, Mode::Viewer, phrase()).unwrap();
        let mut viewer = viewer_vault.load_viewer(&id).unwrap();
        assert_eq!(viewer.incorporate(&grant), Ok(ImportResult::AlreadyApplied));
        assert!(matches!(
            viewer.visible_lines()[0],
            VisibleLine::Private { position: 1 }
        ));
        assert!(
            matches!(&viewer.visible_lines()[1],VisibleLine::Revealed {position:2,text,..} if text=="Contexto ficticio")
        );
        assert_eq!(viewer.receipt_id(), id);
        source_vault.delete_case(&id, true).unwrap();
        assert!(source_vault.load_source(&id).is_err());
        assert_eq!(viewer_vault.load_viewer(&id).unwrap().receipt_id(), id);
        for path in [&source_path, &viewer_path] {
            let bytes = std::fs::read(path).unwrap();
            for marker in [
                "PRIVADO_PERSISTENCIA",
                "DESTINO_PRIVADO",
                "Contexto ficticio",
            ] {
                assert!(!bytes.windows(marker.len()).any(|w| w == marker.as_bytes()));
            }
        }
    }

    #[test]
    fn v19_v21_stale_writes_migration_rollback_and_invalid_state() {
        let _serial = TEST_LOCK.lock().unwrap();
        use crate::{FrozenLine, verify_initial};
        let temp = private_temp();
        let path = temp.path().join("viewer.db");
        let mut vault = Vault::create(&path, Mode::Viewer, phrase(), phrase()).unwrap();
        let mut source = SourceCase::new(
            vec![
                FrozenLine {
                    alias: "A".into(),
                    text: "Uno ficticio".into(),
                },
                FrozenLine {
                    alias: "B".into(),
                    text: "Dos ficticio".into(),
                },
            ],
            "Prueba".into(),
        )
        .unwrap();
        let initial = source
            .decide(source.preview_initial(&[2]).unwrap(), true, false)
            .unwrap()
            .unwrap();
        let viewer = ViewerCase::open(verify_initial(&initial).unwrap()).unwrap();
        vault.save_viewer(&viewer).unwrap();
        let id = viewer.receipt_id();
        let mut first = vault.load_viewer(id).unwrap();
        let mut stale = vault.load_viewer(id).unwrap();
        first.make_request(1).unwrap();
        vault.save_viewer(&first).unwrap();
        stale.compare_receipt(id).unwrap();
        assert!(matches!(vault.save_viewer(&stale), Err(VaultError::Write)));
        assert_eq!(
            vault.load_viewer(id).unwrap().comparison(),
            crate::Comparison::Pending
        );
        vault.connection.execute_batch("CREATE TRIGGER synthetic_write_failure BEFORE UPDATE ON cases BEGIN SELECT RAISE(FAIL,'synthetic'); END;").unwrap();
        first.compare_receipt(id).unwrap();
        assert!(matches!(vault.save_viewer(&first), Err(VaultError::Write)));
        assert_eq!(
            vault.load_viewer(id).unwrap().comparison(),
            crate::Comparison::Pending
        );
        vault
            .connection
            .execute_batch("DROP TRIGGER synthetic_write_failure;")
            .unwrap();
        vault
            .connection
            .execute_batch("DROP TABLE outbox; PRAGMA user_version=2;")
            .unwrap();
        vault.migrate().unwrap();
        assert_eq!(
            vault.load_viewer(id).unwrap().comparison(),
            crate::Comparison::Pending
        );
        vault
            .connection
            .execute("UPDATE cases SET state=x'00' WHERE receipt_id=?1", [id])
            .unwrap();
        assert!(matches!(vault.load_viewer(id), Err(VaultError::Open)));
        vault
            .connection
            .execute_batch("PRAGMA user_version=1;")
            .unwrap();
        assert!(matches!(vault.migrate(), Err(VaultError::Write)));
        assert_eq!(
            vault
                .connection
                .pragma_query_value(None, "user_version", |r| r.get::<_, u32>(0))
                .unwrap(),
            1
        );
        vault
            .connection
            .execute_batch("DROP TABLE outbox; DROP TABLE cases; PRAGMA user_version=1;")
            .unwrap();
        vault.lock();
        let vault = Vault::unlock(&path, Mode::Viewer, phrase()).unwrap();
        assert!(vault.list_cases(0).unwrap().is_empty());
        assert_eq!(
            vault
                .connection
                .pragma_query_value(None, "user_version", |r| r.get::<_, u32>(0))
                .unwrap(),
            3
        );
    }

    #[test]
    fn v19_v21_process_cut_encrypted_journal_and_full_database() {
        use std::{
            process::Command,
            time::{Duration, Instant},
        };
        const MARKER: &str = "MARCADOR_FICTICIO_DE_CORTE_7842";
        if let Ok(directory) = std::env::var("SEALEDLINES_CRASH_TEST") {
            let directory = Path::new(&directory);
            let mut vault =
                Vault::unlock(&directory.join("cut.db"), Mode::Source, phrase()).unwrap();
            vault
                .connection
                .execute_batch("PRAGMA cache_size=2")
                .unwrap();
            let tx = vault.connection.transaction().unwrap();
            tx.execute("INSERT INTO crash_probe VALUES(?1)", [MARKER.repeat(40000)])
                .unwrap();
            if std::env::var("SEALEDLINES_CRASH_PHASE").unwrap() == "after" {
                tx.commit().unwrap();
            } else {
                // Mantener la transacción viva hasta que el padre termine este proceso.
                std::mem::forget(tx);
            }
            std::fs::write(directory.join("ready"), b"ready").unwrap();
            loop {
                std::thread::park();
            }
        }
        let _serial = TEST_LOCK.lock().unwrap();
        let temp = private_temp();
        let path = temp.path().join("cut.db");
        let vault = Vault::create(&path, Mode::Source, phrase(), phrase()).unwrap();
        vault
            .connection
            .execute_batch("CREATE TABLE crash_probe(value BLOB NOT NULL)")
            .unwrap();
        vault.lock();
        for (phase, expected) in [("before", 0i64), ("after", 1)] {
            let mut child = Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "vault::tests::v19_v21_process_cut_encrypted_journal_and_full_database",
                    "--nocapture",
                ])
                .env("SEALEDLINES_CRASH_TEST", temp.path())
                .env("SEALEDLINES_CRASH_PHASE", phase)
                .spawn()
                .unwrap();
            let deadline = Instant::now() + Duration::from_secs(30);
            while !temp.path().join("ready").exists() {
                if child.try_wait().unwrap().is_some() || Instant::now() > deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    panic!("El proceso de ensayo no llegó al punto de corte");
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            let mut found_journal = false;
            for entry in std::fs::read_dir(temp.path()).unwrap() {
                let entry = entry.unwrap();
                let bytes = std::fs::read(entry.path()).unwrap();
                assert!(
                    !bytes
                        .windows(MARKER.len())
                        .any(|part| part == MARKER.as_bytes())
                );
                found_journal |= entry.file_name().to_string_lossy().ends_with("-journal");
            }
            if phase == "before" {
                assert!(found_journal);
            }
            child.kill().unwrap();
            child.wait().unwrap();
            std::fs::remove_file(temp.path().join("ready")).unwrap();
            let vault = Vault::unlock(&path, Mode::Source, phrase()).unwrap();
            assert_eq!(
                vault
                    .connection
                    .query_row("SELECT count(*) FROM crash_probe", [], |row| row
                        .get::<_, i64>(0))
                    .unwrap(),
                expected
            );
            assert_eq!(
                vault
                    .connection
                    .query_row("PRAGMA integrity_check", [], |row| row.get::<_, String>(0))
                    .unwrap(),
                "ok"
            );
            vault.lock();
        }
        let mut vault = Vault::unlock(&path, Mode::Source, phrase()).unwrap();
        let pages: u32 = vault
            .connection
            .query_row("PRAGMA page_count", [], |row| row.get(0))
            .unwrap();
        vault
            .connection
            .execute_batch(&format!("PRAGMA max_page_count={pages}"))
            .unwrap();
        let tx = vault.connection.transaction().unwrap();
        let error = tx
            .execute("INSERT INTO crash_probe VALUES(zeroblob(4194304))", [])
            .unwrap_err();
        assert!(
            matches!(error, rusqlite::Error::SqliteFailure(code, _) if code.code == rusqlite::ErrorCode::DiskFull)
        );
        drop(tx);
        vault.lock();
        let vault = Vault::unlock(&path, Mode::Source, phrase()).unwrap();
        assert_eq!(
            vault
                .connection
                .query_row("SELECT count(*) FROM crash_probe", [], |row| row
                    .get::<_, i64>(0))
                .unwrap(),
            1
        );
    }

    #[test]
    fn v05_process_restart() {
        let _serial = TEST_LOCK.lock().unwrap();
        use crate::{FrozenLine, ImportResult, VisibleLine, verify_initial};
        if let Some(directory) = std::env::var_os("SEALEDLINES_TEST_RESTART_DIR") {
            let directory = std::path::PathBuf::from(directory);
            let mut source_vault =
                Vault::unlock(&directory.join("source.db"), Mode::Source, phrase()).unwrap();
            let mut viewer_vault =
                Vault::unlock(&directory.join("viewer.db"), Mode::Viewer, phrase()).unwrap();
            let id = viewer_vault.list_cases(0).unwrap().remove(0);
            let mut source = source_vault.load_source(&id).unwrap();
            let mut viewer = viewer_vault.load_viewer(&id).unwrap();
            let request = viewer.make_request(2).unwrap();
            let grant = source
                .decide(source.preview_request(&request).unwrap(), true, false)
                .unwrap()
                .unwrap();
            source_vault.save_source(&source).unwrap();
            assert_eq!(viewer.incorporate(&grant), Ok(ImportResult::Applied));
            viewer_vault.save_viewer(&viewer).unwrap();
            return;
        }
        let temp = private_temp();
        let mut source_vault = Vault::create(
            &temp.path().join("source.db"),
            Mode::Source,
            phrase(),
            phrase(),
        )
        .unwrap();
        let mut viewer_vault = Vault::create(
            &temp.path().join("viewer.db"),
            Mode::Viewer,
            phrase(),
            phrase(),
        )
        .unwrap();
        let session = crate::transcript::ImportSession::parse(include_bytes!(
            "../../../examples/whatsapp/android.txt"
        ))
        .unwrap();
        let mut session = session;
        let review = session.review_range(2, 4).unwrap();
        let rows: Vec<FrozenLine> = session.accept(review, true, true, true).unwrap();
        let mut source = SourceCase::new(rows, "Destinatario ficticio".into()).unwrap();
        let initial = source
            .decide(source.preview_initial(&[3]).unwrap(), true, false)
            .unwrap()
            .unwrap();
        source_vault.save_source(&source).unwrap();
        let mut viewer = ViewerCase::open(verify_initial(&initial).unwrap()).unwrap();
        let id = viewer.receipt_id().to_owned();
        viewer_vault.save_viewer(&viewer).unwrap();
        viewer.make_request(2).unwrap();
        viewer_vault.save_viewer(&viewer).unwrap();
        drop(viewer);
        drop(source);
        source_vault.lock();
        viewer_vault.lock();
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "vault::tests::v05_process_restart",
                "--nocapture",
            ])
            .env("SEALEDLINES_TEST_RESTART_DIR", temp.path())
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "El proceso de ensayo debe completar la ampliación"
        );
        let viewer_vault =
            Vault::unlock(&temp.path().join("viewer.db"), Mode::Viewer, phrase()).unwrap();
        let viewer = viewer_vault.load_viewer(&id).unwrap();
        assert_eq!(viewer.receipt_id(), id);
        assert!(matches!(
            viewer.visible_lines()[0],
            VisibleLine::Private { position: 1 }
        ));
        assert!(
            matches!(&viewer.visible_lines()[1],VisibleLine::Revealed {position:2,text,..} if text=="Voy a denunciar el vertido.")
        );
    }
}
