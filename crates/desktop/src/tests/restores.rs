//! Cada paso de una acción restaura el expediente una sola vez. Restaurar
//! repite toda la verificación de lo guardado (la entrega inicial y cada
//! ampliación), así que hacerlo tres veces por acción triplicaba un coste
//! que crece con el número de ampliaciones. Se cuenta por el evento que deja
//! cada restauración, `case.restored`, no por el reloj.
//!
//! Un paso es lo que el controlador hace de una vez: la acción entera, o
//! cada una de sus dos mitades cuando pregunta dónde guardar o qué abrir
//! (decisión 0037). Lo que se comprueba antes de preguntar se comprueba con
//! el expediente de ese momento, y la respuesta trabaja con el de después.
use super::*;
use crate::Step;

/// Restauraciones entre unos eventos. Ninguna falla en estas pruebas.
fn restores(events: &[Value]) -> usize {
    assert!(named(events, "case.restore_failed").is_empty());
    named(events, "case.restored").len()
}
/// Una acción que termina sin preguntar: su vista y sus restauraciones.
fn done(desk: &mut Desk, action: Action) -> (View, usize) {
    let (step, events) = capture(|| match desk.controller.begin(action) {
        Step::Done(view) => *view,
        Step::Ask(_) => panic!("La acción no debía preguntar"),
    });
    assert_eq!(step.error, None);
    (step, restores(&events))
}
/// Evento con el que la prueba separa las dos mitades de una acción.
const ANSWER: &str = "test.answered";
/// Una acción que pregunta, contestada con `chosen`: su vista y las
/// restauraciones de cada mitad, antes de preguntar y al contestar. Las dos
/// van en una misma captura, separadas por un evento de la prueba: la
/// pregunta conserva la operación abierta, y una captura no termina
/// mientras quede algo suyo vivo.
fn asked(desk: &mut Desk, action: Action, chosen: PathBuf) -> (View, (usize, usize)) {
    let (view, events) = capture(|| {
        let Step::Ask(asking) = desk.controller.begin(action) else {
            panic!("La acción debía preguntar")
        };
        tracing::info!(event_name = ANSWER, "La persona contesta");
        desk.controller.resume(asking, Some(chosen))
    });
    assert_eq!(view.error, None);
    let answer = events
        .iter()
        .position(|event| event["event_name"] == ANSWER)
        .unwrap();
    let (before, after) = events.split_at(answer);
    (view, (restores(before), restores(after)))
}
/// Una acción que pregunta dónde guardar, contestada con el archivo `name`
/// del directorio temporal.
fn saved(desk: &mut Desk, action: Action, name: &str) -> (View, (usize, usize)) {
    let chosen = desk.file(name);
    asked(desk, action, chosen)
}
/// Abre el archivo de intercambio `file`: el tique de su vista y las
/// restauraciones al preguntar y al abrirlo.
fn opened(desk: &mut Desk, file: PathBuf) -> (String, (usize, usize)) {
    let (view, restores) = asked(desk, pick_exchange(), file);
    (preview_id(view), restores)
}
fn request(position: u16, codes: bool) -> Action {
    Action::Request(Request {
        position,
        codes,
        file: None,
    })
}
fn decide(preview_id: String, approve: bool) -> Action {
    Action::Decide(Decide {
        preview_id,
        approve,
        confirm_all: false,
        codes: false,
        file: None,
    })
}
fn commit(preview_id: String, codes: bool) -> Action {
    Action::Commit(Commit {
        preview_id,
        confirm_all: true,
        codes,
        file: None,
    })
}
/// El expediente que dejó en pantalla una acción es el mismo que enseña
/// abrirlo de nuevo desde el almacén: enseñar la copia que la acción ya
/// tenía no cambia nada de lo que se ve. Lo recién añadido solo lo sabe la
/// acción que lo añadió, y no se compara.
fn assert_shown_as_stored(desk: &mut Desk, view: View) {
    let mut shown = case_of(view);
    shown.new_positions.clear();
    let id = shown.receipt_id.clone();
    let (reopened, restores) = done(desk, Action::OpenCase(OpenCase { id }));
    assert_eq!(restores, 1, "abrir un expediente lo restaura una vez");
    assert_eq!(
        serde_json::to_value(&shown).unwrap(),
        serde_json::to_value(case_of(reopened)).unwrap()
    );
}

/// El lector: aceptar la entrega inicial, pedir, cancelar, reactivar,
/// cotejar y repetir una petición.
#[test]
fn viewer_steps_restore_the_case_once() {
    let (mut desk, issued) = Desk::with_initial();
    desk.unlock(DesktopMode::Viewer);
    // Sin expediente todavía no hay nada que restaurar: la entrega inicial
    // se verifica al abrirla y al aceptarla, y el expediente nace de ella.
    let (ticket, restores) = opened(&mut desk, issued.file.clone());
    assert_eq!(restores, (0, 0));
    let (view, restores) = done(
        &mut desk,
        Action::AcceptDelivery(AcceptDelivery { preview_id: ticket }),
    );
    assert_eq!(restores, 0);
    assert_shown_as_stored(&mut desk, view);

    // Pedir a un archivo: se comprueba antes de preguntar y se crea al
    // contestar, cada cosa con una restauración.
    let asks = request(issued.requested, false);
    let (view, restores) = saved(&mut desk, asks, "peticion.slines");
    assert_eq!(restores, (1, 1));
    assert_eq!(view.notice, Some(Notice::FileWritten));
    assert_shown_as_stored(&mut desk, view);

    let position = issued.requested;
    let (view, restores) = done(&mut desk, Action::CancelRequest(CancelRequest { position }));
    assert_eq!(restores, 1);
    assert_shown_as_stored(&mut desk, view);
    let (view, restores) = done(
        &mut desk,
        Action::ReactivateRequest(ReactivateRequest { position }),
    );
    assert_eq!(restores, 1);
    assert_shown_as_stored(&mut desk, view);

    let id = issued.receipt_id.clone();
    let (view, restores) = done(&mut desk, Action::Compare(Compare { id }));
    assert_eq!(restores, 1);
    assert_shown_as_stored(&mut desk, view);

    // Como códigos no se pregunta nada: una sola restauración crea la
    // petición, la enseña y deja el expediente detrás de los códigos.
    let (view, restores) = done(&mut desk, request(issued.first, true));
    assert_eq!(restores, 1);
    assert!(matches!(view.screen, Screen::Codes { .. }));
    let (view, restores) = done(&mut desk, Action::CodesDone {});
    assert_eq!(restores, 1);

    // Repetir una petición reservada: una restauración para enseñarla y
    // otra, tras preguntar, para escribirla.
    let operation = retryable(&case_of(view))[0].to_owned();
    let (view, restores) = done(&mut desk, Action::Retry(Retry { operation }));
    assert_eq!(restores, 1);
    let again = commit(preview_id(view), false);
    let (view, restores) = saved(&mut desk, again, "peticion-otra-vez.slines");
    assert_eq!(restores, (0, 1));
    assert_eq!(view.notice, Some(Notice::FileWritten));
    assert_shown_as_stored(&mut desk, view);
}

/// El lector incorpora una ampliación, y la misma otra vez.
#[test]
fn viewer_restores_the_case_once_to_accept_a_grant() {
    let (mut desk, granted) = Desk::with_grant();
    desk.open(DesktopMode::Viewer, &granted);
    for notice in [
        Notice::GrantVerified {
            position: granted.requested,
        },
        Notice::AlreadyVerified,
    ] {
        // Con un expediente abierto, elegir un archivo comprueba antes que
        // su cotejo no discrepa; abrirlo comprueba la ampliación contra él.
        let (ticket, restores) = opened(&mut desk, granted.file.clone());
        assert_eq!(restores, (1, 1));
        let (view, restores) = done(
            &mut desk,
            Action::AcceptDelivery(AcceptDelivery { preview_id: ticket }),
        );
        assert_eq!(restores, 1);
        assert_eq!(view.notice, Some(notice));
        assert_shown_as_stored(&mut desk, view);
    }
}

/// La fuente: denegar y conceder una petición, y repetir una entrega.
#[test]
fn source_steps_restore_the_case_once() {
    let (mut desk, requested) = Desk::with_request();
    desk.open(DesktopMode::Source, &requested);
    let (ticket, restores) = opened(&mut desk, requested.file.clone());
    assert_eq!(restores, (0, 1));
    let (view, restores) = done(&mut desk, decide(ticket, false));
    assert_eq!(restores, 1);
    assert_eq!(view.notice, Some(Notice::RequestDenied));
    assert_shown_as_stored(&mut desk, view);

    let (ticket, _) = opened(&mut desk, requested.file.clone());
    let (view, restores) = saved(&mut desk, decide(ticket, true), "ampliacion.slines");
    assert_eq!(restores, (0, 1));
    assert_eq!(view.notice, Some(Notice::FileWritten));
    let case = case_of(view.clone());
    assert_eq!(case.authorized, [requested.requested, requested.delivered]);
    assert_shown_as_stored(&mut desk, view);

    // Las dos salidas, cada una repetida como códigos en una sola acción.
    for operation in retryable(&case) {
        let operation = operation.to_owned();
        let (view, restores) = done(&mut desk, Action::Retry(Retry { operation }));
        assert_eq!(restores, 1);
        let (view, restores) = done(&mut desk, commit(preview_id(view), true));
        assert_eq!(restores, 1);
        assert!(matches!(view.screen, Screen::Codes { .. }));
    }
}

/// Emitir la entrega inicial no restaura nada: el expediente que se guarda
/// es el que la persona revisó, y es el que queda en pantalla.
#[test]
fn committing_the_initial_delivery_restores_nothing() {
    let preview = || {
        Action::PreviewInitial(PreviewInitial {
            label: "Destino ficticio".into(),
            slots: vec![1],
        })
    };
    let mut desk = Desk::unlocked(DesktopMode::Source);
    desk.draft_of(&["Mensaje ficticio", "Otro mensaje ficticio"]);
    let (view, restores) = done(&mut desk, preview());
    assert_eq!(restores, 0);
    let emits = commit(preview_id(view), false);
    let (view, restores) = saved(&mut desk, emits, "inicial.slines");
    assert_eq!(restores, (0, 0));
    assert_eq!(view.notice, Some(Notice::FileWritten));
    assert_shown_as_stored(&mut desk, view);

    let mut desk = Desk::unlocked(DesktopMode::Source);
    desk.draft_of(&["Mensaje ficticio"]);
    let (view, _) = done(&mut desk, preview());
    let (view, restores) = done(&mut desk, commit(preview_id(view), true));
    assert_eq!(restores, 0);
    assert!(matches!(view.screen, Screen::Codes { .. }));
    let (view, _) = done(&mut desk, Action::CodesDone {});
    assert_shown_as_stored(&mut desk, view);
}

/// Una salida comprometida cuyo archivo no llega a constar deja en pantalla
/// el expediente tal como quedó guardado, con la salida pendiente de
/// escribir: no lo que había antes de pedirla.
#[test]
fn pending_export_shows_the_case_as_it_was_saved() {
    let (mut desk, issued) = Desk::with_initial();
    desk.unlock(DesktopMode::Viewer);
    let (ticket, _) = opened(&mut desk, issued.file.clone());
    desk.run(Action::AcceptDelivery(AcceptDelivery {
        preview_id: ticket,
    }));
    // La carpeta elegida no existe: el archivo no se puede escribir.
    let asks = request(issued.requested, false);
    let (view, restores) = saved(&mut desk, asks, "no-existe/peticion.slines");
    assert_eq!(restores, (1, 1));
    assert_eq!(view.notice, Some(Notice::FilePending));
    let case = case_of(view.clone());
    assert_eq!(
        request_states(&case),
        [(issued.requested, RequestState::Pending)]
    );
    assert_eq!(case.operations.len(), 1);
    assert!(!case.operations[0].written);
    assert_shown_as_stored(&mut desk, view);
}

/// Adaptador de códigos que no dibuja nada.
struct NoCodes;
impl sealedlines_app::ports::CodeDrawer for NoCodes {
    fn draw(&self, _: &[u8]) -> Result<Matrix, codes::CodeError> {
        Err(codes::CodeError::TooLarge)
    }
}
impl sealedlines_app::ports::CodeReader for NoCodes {
    fn read(&self, _: usize, _: usize, _: &[u8]) -> Result<Vec<Vec<u8>>, codes::CodeError> {
        Ok(Vec::new())
    }
}

/// Si la salida reservada no se puede dibujar como códigos, ya está
/// comprometida: en pantalla queda el expediente que la guarda, desde el
/// que se puede sacar otra vez, con el motivo del fallo.
#[test]
fn reserved_output_that_cannot_be_drawn_stays_in_the_case_on_screen() {
    let mut desk = Desk::memory();
    desk.controller = Controller::new(Adapters {
        vaults: Box::new(MemoryGate::default()),
        watch: Box::new(watch()),
        files: Box::new(DiskFiles),
        clock: Box::new(clock()),
        entropy: Box::new(TestEntropy),
        codes: Box::new(NoCodes),
    });
    desk.unlock(DesktopMode::Source);
    desk.draft_of(&["Mensaje ficticio"]);
    let ticket = preview_id(desk.run(Action::PreviewInitial(PreviewInitial {
        label: "Destino ficticio".into(),
        slots: vec![1],
    })));
    let view = desk.attempt(commit(ticket, true));
    assert_eq!(view.error_code, Some("QR_TOO_LARGE"));
    let Screen::Case { case } = &view.screen else {
        panic!("El expediente con la salida reservada")
    };
    assert_eq!(case.operations.len(), 1);
    assert!(!case.operations[0].written);
    assert_eq!(retryable(case).len(), 1);
}
