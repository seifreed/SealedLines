//! Intercambio ya avanzado sobre almacenes en memoria. Cada etapa se prepara
//! con los casos de uso, sin pasar por el controlador, para que la prueba de
//! una etapa parta del estado que deja la anterior en lugar de repetirla.
use super::{Desk, PHRASE, case_of, clock, secret};
use crate::{Action, CaseView, DesktopMode, payload::OpenCase};
use sealedlines_app::{
    ExportResult, Mode, Output,
    drafting::Drafting,
    grant, import, initial,
    phrase::Phrase,
    ports::{AnyStore, Exchange, OpenStore, SourceStore, StoreGate, ViewerStore},
    request,
    test_support::{
        MemoryGate,
        internals::{accept_grant, accept_initial},
    },
};
use sealedlines_protocol::{Decision, test_support::TestEntropy, transcript::Confirmations};
use sealedlines_store::{DiskFiles, VaultGate};
use std::path::{Path, PathBuf};

/// Conversación sintética de la que sale el tramo: registros 2 a 4.
const TRANSCRIPT: &[u8] = include_bytes!("../../../../examples/whatsapp/android.txt");
/// Mensaje del tramo que la fuente entrega de inicio y mensaje que el lector
/// pide, por su número de orden. Sus posiciones en el recibo, que es v2 y
/// empieza en un punto aleatorio, van en [`Staged`].
const DELIVERED: u16 = 3;
const REQUESTED: u16 = 2;

/// Lo que dejó escrito un intercambio preparado.
pub(super) struct Staged {
    /// Recibo del expediente, el mismo en los dos almacenes.
    pub(super) receipt_id: String,
    /// Archivo de la última salida: entrega inicial, petición o ampliación.
    pub(super) file: PathBuf,
    /// Posición del recibo del primer mensaje del tramo, que nunca se entrega.
    pub(super) first: u16,
    /// Posición del recibo que el lector pide.
    pub(super) requested: u16,
    /// Posición del recibo de la entrega inicial.
    pub(super) delivered: u16,
}
impl Staged {
    /// La misma etapa con otro archivo como última salida.
    fn then(&self, file: PathBuf) -> Self {
        Self {
            receipt_id: self.receipt_id.clone(),
            file,
            ..*self
        }
    }
}

/// Los dos almacenes en memoria, abiertos por la preparación.
struct Stores {
    source: Box<dyn SourceStore + Send>,
    viewer: Box<dyn ViewerStore + Send>,
    entropy: TestEntropy,
}

/// Puertos de un caso de uso sobre uno de los almacenes.
fn ports<'a, S: ?Sized>(
    store: &'a mut S,
    clock: &'a super::FakeClock,
    entropy: &'a mut TestEntropy,
) -> Exchange<'a, S> {
    Exchange {
        store,
        files: &DiskFiles,
        clock,
        entropy,
    }
}
/// Archivo que dejó una salida recién escrita.
fn written(result: ExportResult, file: &Path) -> String {
    let ExportResult::Written { receipt_id, .. } = result else {
        panic!("La preparación debe escribir {}", file.display())
    };
    receipt_id
}

impl Stores {
    /// Crea los almacenes de los dos modos con la frase de las pruebas.
    fn create(gate: &dyn StoreGate) -> Self {
        let open = |mode| {
            gate.create(mode, Phrase::new(secret(PHRASE)).unwrap())
                .unwrap()
        };
        let (OpenStore::Source(source), OpenStore::Viewer(viewer)) =
            (open(Mode::Source), open(Mode::Viewer))
        else {
            panic!("La puerta entrega cada almacén del modo pedido")
        };
        Self {
            source,
            viewer,
            entropy: TestEntropy,
        }
    }
    /// La fuente importa la conversación, fija el tramo y entrega el 03.
    fn issue(&mut self, desk: &Desk) -> Staged {
        let chat = desk.write("android.txt", TRANSCRIPT);
        let mut drafting = Drafting::default();
        drafting.import(&DiskFiles, &chat).unwrap();
        drafting.review_range(2, 4).unwrap();
        let confirmed = Confirmations {
            boundaries: true,
            participants: true,
            warnings: true,
        };
        let draft = drafting.accept(confirmed).unwrap().to_vec();
        let clock = clock();
        let label = "Redacción ficticia".into();
        let (source, preview) = initial::preview_initial(
            &mut ports(&mut *self.source, &clock, &mut self.entropy),
            draft,
            label,
            &[DELIVERED],
        )
        .unwrap();
        let [first, requested, delivered] =
            [1, REQUESTED, DELIVERED].map(|ordinal| source.position_of(ordinal));
        let file = desk.file("initial.slines");
        let result = initial::commit_initial(
            &mut ports(&mut *self.source, &clock, &mut self.entropy),
            &mut drafting,
            source,
            preview,
            Some(Output::File(&file)),
            false,
        )
        .unwrap();
        Staged {
            receipt_id: written(result, &file),
            file,
            first,
            requested,
            delivered,
        }
    }
    /// El lector incorpora la entrega inicial y pide el 02.
    fn request(&mut self, desk: &Desk, issued: &Staged) -> Staged {
        let delivery = std::fs::read(&issued.file).unwrap();
        let receipt_id = accept_initial(&mut *self.viewer, &delivery).unwrap();
        assert_eq!(receipt_id, issued.receipt_id);
        let file = desk.file("request.slines");
        let result = request::make_request(
            &mut ports(&mut *self.viewer, &clock(), &mut self.entropy),
            &receipt_id,
            issued.requested,
            Some(Output::File(&file)),
        )
        .unwrap();
        written(result, &file);
        issued.then(file)
    }
    /// La fuente concede la petición.
    fn grant(&mut self, desk: &Desk, requested: &Staged) -> Staged {
        let clock = clock();
        let incoming = import::classify(std::fs::read(&requested.file).unwrap()).unwrap();
        let Ok(import::OpenedExchange::Request(opened)) =
            import::open_exchange(&AnyStore::Source(&mut *self.source), &clock, incoming)
        else {
            panic!("La fuente debe abrir la petición")
        };
        let opened = *opened;
        let file = desk.file("grant.slines");
        let result = grant::decide_request(
            &mut ports(&mut *self.source, &clock, &mut self.entropy),
            &opened.receipt_id,
            opened.preview,
            Decision::Approve { confirm_all: false },
            Some(Output::File(&file)),
        )
        .unwrap();
        assert_eq!(written(result, &file), requested.receipt_id);
        requested.then(file)
    }
}

impl Stores {
    /// El lector incorpora la ampliación: el 02 queda a la vista.
    fn accept(&mut self, granted: &Staged) {
        let grant = std::fs::read(&granted.file).unwrap();
        accept_grant(&mut *self.viewer, &granted.receipt_id, &grant).unwrap();
    }
}

/// Etapa hasta la que llega un intercambio preparado.
#[derive(Clone, Copy)]
enum Stage {
    Issued,
    Requested,
    Granted,
    Accepted,
}

impl Stores {
    /// Recorre el intercambio hasta `stage` y devuelve lo último que se escribió.
    fn advance(&mut self, desk: &Desk, stage: Stage) -> Staged {
        let issued = self.issue(desk);
        if matches!(stage, Stage::Issued) {
            return issued;
        }
        let requested = self.request(desk, &issued);
        if matches!(stage, Stage::Requested) {
            return requested;
        }
        let granted = self.grant(desk, &requested);
        if matches!(stage, Stage::Accepted) {
            self.accept(&granted);
        }
        granted
    }
}

impl Desk {
    /// Crea los almacenes de los dos modos tras `gate`, deja en ellos el
    /// intercambio hasta `stage` y los cierra. El controlador empieza
    /// bloqueado, como tras abrir la aplicación.
    fn staged(self, gate: &dyn StoreGate, stage: Stage) -> (Self, Staged) {
        let staged = Stores::create(gate).advance(&self, stage);
        (self, staged)
    }
    /// En memoria, con el intercambio hasta `stage`.
    fn memory_at(stage: Stage) -> (Self, Staged) {
        let gate = MemoryGate::default();
        Self::over(Box::new(gate.clone())).staged(&gate, stage)
    }
    /// Sobre SQLCipher y disco reales, con el intercambio hasta `stage`.
    fn disk_at(stage: Stage) -> (Self, Staged) {
        let desk = Self::disk();
        let gate = VaultGate::new(desk.vaults());
        gate.prepare().unwrap();
        desk.staged(&gate, stage)
    }
    /// La fuente ya emitió la entrega inicial: su archivo espera al lector.
    pub(super) fn with_initial() -> (Self, Staged) {
        Self::memory_at(Stage::Issued)
    }
    /// Como [`Desk::with_initial`], sobre SQLCipher y disco reales.
    pub(super) fn disk_with_initial() -> (Self, Staged) {
        Self::disk_at(Stage::Issued)
    }
    /// El lector ya aceptó la entrega y pidió el 02: su petición espera a la
    /// fuente.
    pub(super) fn with_request() -> (Self, Staged) {
        Self::memory_at(Stage::Requested)
    }
    /// La fuente ya concedió el 02: la ampliación espera al lector.
    pub(super) fn with_grant() -> (Self, Staged) {
        Self::memory_at(Stage::Granted)
    }
    /// Como [`Desk::with_grant`], sobre SQLCipher y disco reales.
    pub(super) fn disk_with_grant() -> (Self, Staged) {
        Self::disk_at(Stage::Granted)
    }
    /// El lector ya incorporó la ampliación del 02.
    pub(super) fn with_accepted_grant() -> (Self, Staged) {
        Self::memory_at(Stage::Accepted)
    }
    /// Abre el almacén de `mode` y el expediente del intercambio preparado.
    pub(super) fn open(&mut self, mode: DesktopMode, staged: &Staged) -> CaseView {
        self.unlock(mode);
        let id = staged.receipt_id.clone();
        case_of(self.run(Action::OpenCase(OpenCase { id })))
    }
}
