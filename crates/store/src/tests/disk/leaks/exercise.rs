//! Lo que la prueba de fugas ejerce entre dos almacenes: el camino feliz y cada fallo.
use super::*;

/// Lo que el camino feliz deja para provocar después los fallos.
struct LeakExchange {
    id: String,
    request_id: String,
    grant_id: String,
    delivery: Vec<u8>,
    grant: Vec<u8>,
    request_path: PathBuf,
    grant_path: PathBuf,
}

impl LeakBench {
    /// Todo lo que la prueba ejerce, entre dos almacenes. Devuelve los
    /// identificadores que tampoco pueden salir en el registro.
    pub(super) fn exercise(&self) -> Vec<String> {
        let source_path = self.file("source.db");
        let viewer_path = self.file("viewer.db");
        let mut origin =
            Vault::create(&source_path, Mode::Source, leak_secret(LEAK_PHRASE)).unwrap();
        let mut viewer =
            Vault::create(&viewer_path, Mode::Viewer, leak_secret(LEAK_PHRASE)).unwrap();
        let exchange = self.happy_path(&mut origin, &mut viewer);
        self.failed_exports(&mut origin, &mut viewer, &exchange);
        self.failed_inputs(&mut viewer, &exchange.id);
        assert!(origin.delete_case_with(&exchange.id, false).is_err());
        assert!(Vault::unlock(&source_path, Mode::Source, leak_secret(LEAK_PHRASE)).is_err());
        origin.delete_case_with(&exchange.id, true).unwrap();
        origin.lock();
        viewer.lock();
        self.failed_openings(&source_path);
        Vault::unlock(&viewer_path, Mode::Viewer, leak_secret(LEAK_PHRASE))
            .unwrap()
            .lock();
        vec![exchange.id, exchange.request_id, exchange.grant_id]
    }
    /// Camino feliz completo entre los dos almacenes.
    fn happy_path(&self, origin: &mut Vault, viewer: &mut Vault) -> LeakExchange {
        let case = self.draft();
        let preview = case.preview_initial_now(&[3]).unwrap();
        let initial = self.file("initial.slines");
        let ExportResult::Written { receipt_id: id, .. } =
            commit_initial(origin, case, preview, Some(Output::File(&initial)), false).unwrap()
        else {
            panic!("Se debe crear la entrega");
        };
        let delivery = read_exchange(&initial).unwrap();
        assert_eq!(accept_initial(viewer, &delivery).unwrap(), id);
        assert_eq!(accept_initial(viewer, &delivery).unwrap(), id);
        let request_path = self.file("request.slines");
        let ExportResult::Written {
            operation_id: request_id,
            ..
        } = make_request(viewer, &id, 2, Some(Output::File(&request_path))).unwrap()
        else {
            panic!("Petición escrita");
        };
        let (grant_id, grant_path, grant) = self.granted(origin, viewer, &id, &request_path);
        let listed = origin.list_cases(0).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, id);
        assert_eq!(origin.operations(&id).unwrap().len(), 2);
        LeakExchange {
            id,
            request_id: request_id.as_str().to_owned(),
            grant_id,
            delivery,
            grant,
            request_path,
            grant_path,
        }
    }
    /// La fuente concede la petición —primero hacia una carpeta ausente— y el
    /// lector incorpora la ampliación.
    fn granted(
        &self,
        origin: &mut Vault,
        viewer: &mut Vault,
        id: &str,
        request_path: &Path,
    ) -> (String, PathBuf, Vec<u8>) {
        let request = read_exchange(request_path).unwrap();
        let preview = origin
            .load_source(id)
            .unwrap()
            .preview_request_now(&request)
            .unwrap();
        let ExportResult::Pending {
            operation_id: grant_id,
            ..
        } = decide_request(
            origin,
            id,
            preview,
            APPROVE,
            Some(Output::File(&self.file("absent").join("grant.slines"))),
        )
        .unwrap()
        else {
            panic!("Salida recuperable");
        };
        let grant_path = self.file("grant.slines");
        assert!(matches!(
            retry_export(origin, id, &grant_id, Some(Output::File(&grant_path))).unwrap(),
            ExportResult::Written { .. }
        ));
        let grant = read_exchange(&grant_path).unwrap();
        assert_eq!(
            accept_grant(viewer, id, &grant).unwrap(),
            ImportResult::Applied
        );
        assert_eq!(
            accept_grant(viewer, id, &grant).unwrap(),
            ImportResult::AlreadyApplied
        );
        (grant_id.as_str().to_owned(), grant_path, grant)
    }
    /// Caminos de fallo de las salidas y de las entregas.
    fn failed_exports(&self, origin: &mut Vault, viewer: &mut Vault, exchange: &LeakExchange) {
        let LeakExchange {
            id,
            grant_id,
            delivery,
            grant,
            request_path,
            grant_path,
            ..
        } = exchange;
        assert!(matches!(
            retry_export(origin, id, grant_id, Some(Output::File(grant_path))).unwrap(),
            ExportResult::Pending { .. }
        ));
        assert!(
            retry_export(
                origin,
                id,
                "OPERACION_CENTINELA",
                Some(Output::File(grant_path))
            )
            .is_err()
        );
        assert!(retry_export(origin, id, grant_id, None).is_ok());
        let duplicate = self.draft();
        let preview = duplicate.preview_initial_now(&[3]).unwrap();
        assert!(
            commit_initial(
                origin,
                duplicate,
                preview,
                Some(Output::File(&self.file("duplicate.slines"))),
                false
            )
            .is_err()
        );
        // El almacén tampoco admite la etiqueta repetida si alguien se salta
        // el caso de uso: su restricción falla la escritura.
        let mut unchecked = self.draft();
        let preview = unchecked.preview_initial_now(&[3]).unwrap();
        unchecked.decide_now(preview, APPROVE).unwrap();
        assert!(origin.save_source(&unchecked, None).is_err());
        assert!(accept_grant(viewer, id, delivery).is_err());
        assert!(accept_grant(viewer, "RECIBO_CENTINELA", grant).is_err());
        assert!(accept_initial(origin, delivery).is_err());
        assert!(make_request(origin, id, 1, Some(Output::File(request_path))).is_err());
        assert!(origin.load_source("RECIBO_CENTINELA").is_err());
    }
    /// Escritura obsoleta y archivos de entrada que se rechazan.
    fn failed_inputs(&self, viewer: &mut Vault, id: &str) {
        let mut stale = viewer.load_viewer(id).unwrap();
        let mut current = viewer.load_viewer(id).unwrap();
        assert_eq!(
            current.compare_receipt(id),
            sealedlines_protocol::Comparison::Matched
        );
        viewer.save_viewer(&current, None).unwrap();
        stale.make_request(1).unwrap();
        assert!(viewer.save_viewer(&stale, None).is_err());
        assert!(read_exchange(&self.file("ausente.slines")).is_err());
        assert!(read_exchange(self.directory.path()).is_err());
        assert!(read_transcript(&self.file("conversation.zip")).is_err());
        std::fs::write(
            self.file("conversation.txt"),
            format!("{LEAK_TEXT} sin formato"),
        )
        .unwrap();
        let _ = read_transcript(&self.file("conversation.txt"));
        assert!(read_bounded(&self.file("conversation.txt"), 3).is_err());
        assert!(
            crate::privacy::private_directory(&self.file("conversation.txt").join("sub")).is_err()
        );
    }
    /// Aperturas y creaciones que el almacén rechaza.
    fn failed_openings(&self, source_path: &Path) {
        let secret = leak_secret;
        assert!(Vault::unlock(source_path, Mode::Source, secret(LEAK_WRONG)).is_err());
        assert!(Vault::unlock(source_path, Mode::Viewer, secret(LEAK_PHRASE)).is_err());
        assert!(Vault::create(source_path, Mode::Source, secret(LEAK_PHRASE)).is_err());
        assert!(
            Vault::unlock(&self.file("ausente.db"), Mode::Source, secret(LEAK_PHRASE)).is_err()
        );
        std::fs::write(
            self.file("ajeno.db"),
            format!("{LEAK_TEXT} que no es un almacén"),
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(
                self.file("ajeno.db"),
                std::fs::Permissions::from_mode(0o600),
            )
            .unwrap();
        }
        assert!(Vault::unlock(&self.file("ajeno.db"), Mode::Source, secret(LEAK_PHRASE)).is_err());
    }
}
