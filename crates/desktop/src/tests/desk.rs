//! Accesorio común de las pruebas: el controlador, los diálogos que la persona
//! atendería, el reloj de la prueba y un directorio temporal.
use super::*;

/// Carpeta de los almacenes en disco dentro del directorio temporal.
pub(super) const VAULTS: &str = "vaults";

/// Diálogos de archivo: devuelven, en orden, lo que la prueba dejó elegido;
/// sin nada pendiente, la persona cancela.
#[derive(Default)]
pub(super) struct Dialog {
    pub(super) open: RefCell<VecDeque<PathBuf>>,
    pub(super) save: RefCell<VecDeque<PathBuf>>,
    /// Nombre de filtro con el que se abrió cada diálogo de elegir.
    pub(super) filters: RefCell<Vec<String>>,
    /// Nombre de archivo que propuso cada diálogo de guardar.
    pub(super) proposed: RefCell<Vec<Option<String>>>,
}
impl Dialogs for Dialog {
    fn open(&self, _: FileKind, filter: &DialogLabel) -> Option<PathBuf> {
        self.filters.borrow_mut().push(filter.as_str().to_owned());
        self.open.borrow_mut().pop_front()
    }
    fn save(&self, name: Option<&str>) -> Option<PathBuf> {
        self.proposed.borrow_mut().push(name.map(str::to_owned));
        self.save.borrow_mut().pop_front()
    }
}
/// Nombre de filtro que llevan las acciones de las pruebas.
pub(super) const FILTER: &str = "Filtro ficticio";

/// Nombre de filtro tal como lo lleva una acción.
pub(super) fn filter(text: &str) -> DialogLabel {
    DialogLabel::try_from(text.to_owned()).expect("nombre de filtro válido")
}
/// La acción de elegir una conversación exportada.
pub(super) fn pick_transcript() -> Action {
    Action::Import(Import {
        filter: filter(FILTER),
    })
}
/// La acción de elegir un archivo de intercambio.
pub(super) fn pick_exchange() -> Action {
    Action::ChooseExchange(ChooseExchange {
        filter: filter(FILTER),
    })
}
/// Nombre de archivo, sin extensión, tal como lo lleva una acción.
pub(super) fn output_name(text: &str) -> Option<OutputName> {
    Some(OutputName::try_from(text.to_owned()).expect("nombre de archivo válido"))
}
/// La acción de abrir el ejemplo ficticio, con la conversación sintética
/// que redactaría la interfaz en castellano.
pub(super) fn open_demo() -> Action {
    Action::Demo(Demo {
        label: "Ejemplo ficticio".into(),
        other_label: "Otro destinatario ficticio".into(),
        texts: [
            "La cita es el martes.",
            "Voy a denunciar el vertido.",
            "Si haces eso, no vuelvas mañana.",
        ]
        .map(String::from)
        .to_vec(),
    })
}
/// Frase de los almacenes que abre `unlock`.
pub(super) const PHRASE: &str = "frase sintética de pruebas desktop";

thread_local! {
    /// Reloj de la prueba en curso: cada prueba corre en su hilo y lo mueve
    /// con [`elapse`] en lugar de tocar el estado del controlador.
    static CLOCK: FakeClock = FakeClock::new();
    /// Vigilancia de sesión de la prueba en curso: en marcha salvo que la
    /// prueba la apague.
    static WATCH: FakeWatch = FakeWatch::default();
}
/// Copia de la vigilancia de sesión de la prueba; todas comparten el estado.
pub(super) fn watch() -> FakeWatch {
    WATCH.with(Clone::clone)
}
/// Copia del reloj de la prueba; todas comparten la hora.
pub(super) fn clock() -> FakeClock {
    CLOCK.with(Clone::clone)
}
/// Pasa el tiempo para el controlador de esta prueba.
pub(super) fn elapse(time: Duration) {
    clock().advance(time);
}
/// Controlador sobre los adaptadores dados; el reloj es el de la prueba.
pub(super) fn controller_over(
    vaults: Box<dyn Vaults + Send>,
    files: Box<dyn ExchangeFiles + Send>,
) -> Controller {
    Controller::new(Adapters {
        vaults,
        watch: Box::new(watch()),
        files,
        clock: Box::new(clock()),
        entropy: Box::new(TestEntropy),
        codes: Box::new(QrCodes),
    })
}
/// Controlador de las pruebas de integración: SQLCipher y disco reales bajo
/// `root`.
pub(super) fn disk_controller(root: PathBuf) -> Controller {
    controller_over(Box::new(VaultGate::new(root)), Box::new(DiskFiles))
}
/// Accesorio común de una prueba: un controlador, los diálogos que la
/// persona atendería y un directorio temporal para los archivos que elige o
/// guarda.
pub(super) struct Desk {
    pub(super) controller: Controller,
    pub(super) dialogs: Dialog,
    pub(super) temp: tempfile::TempDir,
    /// Nombre de la carpeta de los almacenes en disco, dentro de `temp`.
    vaults: &'static str,
    /// Turno de las pruebas que abren almacenes en disco.
    _serial: Option<std::sync::MutexGuard<'static, ()>>,
}
impl Desk {
    /// Sobre almacenes en memoria: lo que no necesita SQLCipher. Los
    /// archivos que la persona elige siguen en el directorio temporal.
    pub(super) fn memory() -> Self {
        Self::over(Box::new(MemoryGate::default()))
    }
    /// Sobre una puerta de almacenes ya preparada por la prueba.
    pub(super) fn over(gate: Box<dyn Vaults + Send>) -> Self {
        Self::with(gate, Box::new(DiskFiles))
    }
    /// Sobre la puerta y los archivos que elija la prueba.
    pub(super) fn with(gate: Box<dyn Vaults + Send>, files: Box<dyn ExchangeFiles + Send>) -> Self {
        Self {
            controller: controller_over(gate, files),
            dialogs: Dialog::default(),
            temp: tempfile::tempdir().unwrap(),
            vaults: VAULTS,
            _serial: None,
        }
    }
    /// Prueba de integración: SQLCipher y disco reales, en `vaults` dentro
    /// del directorio temporal.
    pub(super) fn disk() -> Self {
        Self::disk_in(VAULTS)
    }
    /// Como [`Desk::disk`], con otro nombre para la carpeta de los almacenes.
    pub(super) fn disk_in(vaults: &'static str) -> Self {
        let serial = sealedlines_store::test_support::TEST_LOCK.lock();
        let temp = tempfile::tempdir().unwrap();
        Self {
            controller: disk_controller(temp.path().join(vaults)),
            dialogs: Dialog::default(),
            temp,
            vaults,
            _serial: Some(serial),
        }
    }
    /// Otra instalación en disco, con su propia carpeta, mientras esta
    /// prueba conserva el turno de las que abren almacenes.
    pub(super) fn another_install(&self) -> Self {
        assert!(
            self._serial.is_some(),
            "la primera instalación guarda el turno"
        );
        let temp = tempfile::tempdir().unwrap();
        Self {
            controller: disk_controller(temp.path().join(VAULTS)),
            dialogs: Dialog::default(),
            temp,
            vaults: VAULTS,
            _serial: None,
        }
    }
    /// En memoria, con el almacén de `mode` ya abierto.
    pub(super) fn unlocked(mode: DesktopMode) -> Self {
        let mut desk = Self::memory();
        desk.unlock(mode);
        desk
    }
    /// Carpeta de los almacenes de [`Desk::disk`].
    pub(super) fn vaults(&self) -> PathBuf {
        self.file(self.vaults)
    }
    /// Ruta de un archivo del directorio temporal.
    pub(super) fn file(&self, name: &str) -> PathBuf {
        self.temp.path().join(name)
    }
    /// Escribe un archivo en el directorio temporal y devuelve su ruta.
    pub(super) fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.file(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }
    /// El próximo diálogo de abrir devolverá este archivo.
    pub(super) fn offer(&self, path: PathBuf) {
        self.dialogs.open.borrow_mut().push_back(path);
    }
    /// El próximo diálogo de guardar devolverá esta ruta.
    pub(super) fn save_to(&self, path: PathBuf) {
        self.dialogs.save.borrow_mut().push_back(path);
    }
    /// Ejecuta una acción y devuelve su proyección, se acepte o no.
    pub(super) fn attempt(&mut self, action: Action) -> View {
        self.controller.dispatch(action, &self.dialogs)
    }
    /// Ejecuta una acción que debe aceptarse y devuelve su proyección.
    pub(super) fn run(&mut self, action: Action) -> View {
        let view = self.attempt(action);
        assert_eq!(view.error, None);
        view
    }
    /// Elige el modo y abre su almacén, creándolo si hace falta.
    pub(super) fn unlock(&mut self, mode: DesktopMode) {
        self.run(Action::SelectMode(SelectMode { mode }));
        self.run(Action::Unlock(Unlock {
            phrase: secret(PHRASE),
            confirmation: Some(secret(PHRASE)),
        }));
    }
    /// Importa una conversación como lo hace la persona: la elige en el
    /// diálogo. `suffix` es la extensión, que decide la fuente.
    pub(super) fn import(&mut self, suffix: &str, bytes: &[u8]) -> View {
        self.offer(self.write(&format!("conversacion{suffix}"), bytes));
        self.run(pick_transcript())
    }
    /// Deja como borrador un tramo de un solo participante con esos textos,
    /// por el camino de la persona: importar, revisar el tramo y aceptarlo.
    pub(super) fn draft_of(&mut self, texts: &[&str]) -> View {
        let transcript: String = texts
            .iter()
            .map(|text| format!("21/12/26, 9:15 - Persona ficticia: {text}\n"))
            .collect();
        self.import(".txt", transcript.as_bytes());
        self.run(Action::PrepareRange(PrepareRange {
            start: 1,
            end: texts.len(),
        }));
        self.run(Action::AcceptRange(AcceptRange {
            boundaries: true,
            participants: true,
            warnings: true,
        }))
    }
    /// Deja un borrador de ocho mensajes largos y su entrega completa a la
    /// vista: demasiado para códigos. Devuelve el tique.
    pub(super) fn oversized_ticket(&mut self) -> String {
        let texts: Vec<String> = (0..8)
            .map(|number| format!("Texto ficticio {number} ").repeat(400))
            .collect();
        let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
        self.draft_of(&texts);
        preview_id(self.run(Action::PreviewInitial(PreviewInitial {
            label: "Ejemplo".into(),
            slots: (1..=8).collect(),
        })))
    }
}
