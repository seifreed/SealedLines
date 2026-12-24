//! Ensayo de interoperabilidad del escritorio. Recorre un intercambio completo
//! con el controlador real, acción a acción y con el mismo JSON que envía la
//! interfaz, sobre SQLCipher y disco: la fuente importa, entrega un mensaje y
//! concede el anterior; el lector acepta, pide y amplía. Deja los archivos
//! que la aplicación escribió para que los valide el verificador
//! independiente. Solo material ficticio, almacenes temporales y claves
//! efímeras.
use sealedlines_desktop::{
    Action, Adapters, Controller, Dialogs, FileKind, Line, PreviewView, Screen, View, WatchFlag,
    payload::DialogLabel,
};
use sealedlines_qr::QrCodes;
use sealedlines_store::{DiskFiles, SystemClock, SystemEntropy, VaultGate};
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    collections::VecDeque,
    path::{Path, PathBuf},
};

type Failure = Box<dyn std::error::Error>;

/// Frase pública de los almacenes temporales del ensayo.
const PHRASE: &str = "frase pública exclusiva del ensayo de escritorio";
/// Nombre que la interfaz daría al filtro de los diálogos de elegir.
const FILTER: &str = "Archivo del ensayo";
/// Conversación ficticia: el primer mensaje nunca se divulga.
const TRANSCRIPT: &str = "\
21/12/26, 9:15 - Persona ficticia: PRIVADO_INTEROP_01
21/12/26, 9:16 - Persona ficticia: Voy a denunciar el vertido.
21/12/26, 9:17 - Otra persona ficticia: Si haces eso, no vuelvas mañana.
";

/// Diálogos de archivo del ensayo: devuelven, en orden, las rutas preparadas.
#[derive(Default)]
struct Chosen {
    open: RefCell<VecDeque<PathBuf>>,
    save: RefCell<VecDeque<PathBuf>>,
}
impl Dialogs for Chosen {
    fn open(&self, _: FileKind, _: &DialogLabel) -> Option<PathBuf> {
        self.open.borrow_mut().pop_front()
    }
    fn save(&self, _: Option<&str>) -> Option<PathBuf> {
        self.save.borrow_mut().pop_front()
    }
}

/// Una instalación de la aplicación con sus diálogos.
struct Desk {
    controller: Controller,
    dialogs: Chosen,
}
impl Desk {
    fn new(root: PathBuf) -> Self {
        // El ensayo no tiene ventana ni sesión que vigilar: da la
        // vigilancia por arrancada.
        let watch = WatchFlag::default();
        watch.set(true);
        Self {
            controller: Controller::new(Adapters {
                vaults: Box::new(VaultGate::new(root)),
                watch: Box::new(watch),
                files: Box::new(DiskFiles),
                clock: Box::new(SystemClock),
                entropy: Box::new(SystemEntropy),
                codes: Box::new(QrCodes),
            }),
            dialogs: Chosen::default(),
        }
    }
    /// Ejecuta una acción con el JSON que enviaría la interfaz.
    fn run(&mut self, action: Value) -> Result<View, Failure> {
        let action: Action = serde_json::from_value(action)?;
        let view = self.controller.dispatch(action, &self.dialogs);
        // El código estable del fallo: el motivo es una clave para la interfaz.
        match view.error_code {
            Some(code) => Err(code.into()),
            None => Ok(view),
        }
    }
    /// Elige el modo y crea su almacén.
    fn unlock(&mut self, mode: &str) -> Result<(), Failure> {
        self.run(json!({"type": "select_mode", "mode": mode}))?;
        self.run(json!({"type": "unlock", "phrase": PHRASE, "confirmation": PHRASE}))?;
        Ok(())
    }
    /// Abre el archivo de intercambio `path` y devuelve la vista de revisión.
    fn open(&mut self, path: &Path) -> Result<PreviewView, Failure> {
        self.dialogs.open.borrow_mut().push_back(path.to_owned());
        preview(self.run(json!({"type": "choose_exchange", "filter": FILTER}))?)
    }
}

/// La vista de consentimiento que hay en pantalla.
fn preview(view: View) -> Result<PreviewView, Failure> {
    match view.screen {
        Screen::Preview { preview } => Ok(preview),
        _ => Err("Se esperaba una vista de consentimiento".into()),
    }
}
/// Posiciones a la vista del expediente que hay en pantalla, y cuántas tiene.
fn reading(view: &View) -> Result<(Vec<u16>, usize), Failure> {
    let Screen::Case { case } = &view.screen else {
        return Err("Se esperaba un expediente".into());
    };
    let shown = case
        .lines
        .iter()
        .filter_map(|line| match line {
            Line::Revealed { position, .. } => Some(*position),
            Line::Private { .. } => None,
        })
        .collect();
    Ok((shown, case.lines.len()))
}

/// La fuente importa la conversación, fija el tramo y entrega solo el tercer
/// mensaje. Devuelve el recibo.
fn deliver(source: &mut Desk, work: &Path, initial: &Path) -> Result<String, Failure> {
    let chat = work.join("conversacion.txt");
    std::fs::write(&chat, TRANSCRIPT)?;
    source.unlock("source")?;
    source.dialogs.open.borrow_mut().push_back(chat);
    source.run(json!({"type": "import", "filter": FILTER}))?;
    source.run(json!({"type": "prepare_range", "start": 1, "end": 3}))?;
    source.run(json!({
        "type": "accept_range", "boundaries": true, "participants": true, "warnings": true
    }))?;
    // La persona elige el tercer mensaje de su borrador: la posición que
    // ocupa en el recibo la decide el núcleo.
    let ticket = preview(source.run(json!({
        "type": "preview_initial", "label": "Destinatario ficticio de ensayo", "slots": [3]
    }))?)?;
    source
        .dialogs
        .save
        .borrow_mut()
        .push_back(initial.to_owned());
    source.run(json!({"type": "commit", "preview_id": ticket.id, "confirm_all": false}))?;
    Ok(ticket.receipt_id)
}

fn main() -> Result<(), Failure> {
    let directory = std::env::args_os()
        .nth(1)
        .ok_or("Falta directorio temporal de prueba")?;
    let directory = PathBuf::from(directory);
    let work = tempfile::tempdir()?;
    let file = |name: &str| directory.join(name);
    let (initial, request, grant) = (
        file("01-inicial.slines"),
        file("02-pedir-contexto.slines"),
        file("03-ampliacion.slines"),
    );
    // Dos instalaciones: cada una con sus almacenes.
    let mut source = Desk::new(work.path().join("fuente"));
    let mut viewer = Desk::new(work.path().join("lector"));
    let receipt_id = deliver(&mut source, work.path(), &initial)?;

    // El lector acepta la entrega y pide el mensaje anterior al que ve.
    viewer.unlock("viewer")?;
    let ticket = viewer.open(&initial)?;
    let accepted = viewer.run(json!({"type": "accept_delivery", "preview_id": ticket.id}))?;
    let (first_visible, positions) = reading(&accepted)?;
    let Screen::Case { case } = &accepted.screen else {
        return Err("Se esperaba un expediente".into());
    };
    let asked = case
        .previous
        .first()
        .and_then(|option| option.request)
        .ok_or("El lector debe poder pedir el anterior")?;
    viewer.dialogs.save.borrow_mut().push_back(request.clone());
    viewer.run(json!({"type": "request", "position": asked}))?;

    // La fuente la revisa y la concede; el lector incorpora la ampliación.
    let ticket = source.open(&request)?;
    source.dialogs.save.borrow_mut().push_back(grant.clone());
    source.run(json!({
        "type": "decide", "preview_id": ticket.id, "approve": true, "confirm_all": false
    }))?;
    let ticket = viewer.open(&grant)?;
    let extended = viewer.run(json!({"type": "accept_delivery", "preview_id": ticket.id}))?;
    let (after_grant, _) = reading(&extended)?;

    let expected = json!({
        "format": 2,
        "receiptId": receipt_id,
        "positions": positions,
        "firstVisible": first_visible,
        "afterGrantVisible": after_grant,
        "neverDisclosed": [asked.saturating_sub(1)],
        "declineProducesFile": false,
        "privateKeyIncluded": false
    });
    std::fs::write(
        file("esperado.json"),
        serde_json::to_string_pretty(&expected)? + "\n",
    )?;
    Ok(())
}
