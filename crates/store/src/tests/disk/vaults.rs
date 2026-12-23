//! Los dos almacenes reales de un intercambio, en una misma carpeta privada.
use super::*;

/// Almacén de la fuente y del lector en una misma carpeta privada.
pub(super) struct TwoVaults {
    directory: tempfile::TempDir,
    pub(super) source: Vault,
    pub(super) viewer: Vault,
}

impl TwoVaults {
    pub(super) fn create() -> Self {
        let directory = directory();
        let source =
            Vault::create(&directory.path().join("source.db"), Mode::Source, phrase()).unwrap();
        let viewer =
            Vault::create(&directory.path().join("viewer.db"), Mode::Viewer, phrase()).unwrap();
        Self {
            directory,
            source,
            viewer,
        }
    }
    pub(super) fn path(&self, name: &str) -> PathBuf {
        self.directory.path().join(name)
    }
    /// Cierra los dos almacenes y los vuelve a abrir, como tras reiniciar.
    pub(super) fn restart(self) -> Self {
        let Self {
            directory,
            source,
            viewer,
        } = self;
        source.lock();
        viewer.lock();
        let source =
            Vault::unlock(&directory.path().join("source.db"), Mode::Source, phrase()).unwrap();
        let viewer =
            Vault::unlock(&directory.path().join("viewer.db"), Mode::Viewer, phrase()).unwrap();
        Self {
            directory,
            source,
            viewer,
        }
    }
    /// Emite la entrega inicial de `draft` en `initial.slines`. Devuelve el recibo.
    pub(super) fn deliver(&mut self, draft: SourceCase, slots: &[u16]) -> String {
        let preview = draft.preview_initial_now(slots).unwrap();
        let path = self.path("initial.slines");
        let result = commit_initial(
            &mut self.source,
            draft,
            preview,
            Some(Output::File(&path)),
            false,
        )
        .unwrap();
        let ExportResult::Written { receipt_id: id, .. } = result else {
            panic!("Se debe crear la entrega");
        };
        id
    }
    /// El lector abre la entrega de `initial.slines`. Devuelve el recibo.
    pub(super) fn receive(&mut self) -> String {
        let initial = read_exchange(&self.path("initial.slines")).unwrap();
        accept_initial(&mut self.viewer, &initial).unwrap()
    }
}
