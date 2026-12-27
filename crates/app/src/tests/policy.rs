//! Política de sesión con un reloj que solo avanza cuando la prueba lo dice:
//! inactividad, vigencia de la vista de consentimiento, vigilancia de sesión
//! y cuándo queda emitido un borrador.
use super::bench::{Bench, Resolved as _};
use crate::{
    AppError, ExportResult, Mode, Output,
    drafting::Drafting,
    initial::commit_initial,
    policy::{
        Activity, AutoLock, CLOCK_SLACK, Consent, IDLE_LIMIT, TICKET_LIFETIME, TicketRefusal,
    },
    ports::WriteStep,
    session::{Access, open_or_create},
    test_support::{FakeClock, FakeWatch, GateCall, MemoryGate},
};
use sealedlines_diagnostics::testing::{capture, named};
use sealedlines_protocol::Error;
use std::{path::Path, time::Duration};
use zeroize::Zeroizing;

const SECOND: Duration = Duration::from_secs(1);

#[test]
fn idle_session_stays_open_until_the_limit() {
    let clock = FakeClock::new();
    let activity = Activity::starting(&clock);
    clock.advance(IDLE_LIMIT - SECOND);
    assert_eq!(activity.auto_lock(&clock), None);
}

#[test]
fn idle_session_locks_at_the_limit() {
    let clock = FakeClock::new();
    let activity = Activity::starting(&clock);
    clock.advance(IDLE_LIMIT);
    assert_eq!(activity.auto_lock(&clock), Some(AutoLock::Idle));
}

#[test]
fn idle_limit_counts_from_the_last_activity() {
    let clock = FakeClock::new();
    let mut activity = Activity::starting(&clock);
    clock.advance(IDLE_LIMIT - SECOND);
    activity.touch(&clock);
    clock.advance(IDLE_LIMIT - SECOND);
    assert_eq!(activity.auto_lock(&clock), None);
}

/// Si el reloj retrocede más de lo que corrige un ajuste de hora no se
/// puede medir la inactividad: se cierra.
#[test]
fn clock_turned_back_locks_the_session() {
    let clock = FakeClock::new();
    let activity = Activity::starting(&clock);
    clock.turn_back(CLOCK_SLACK + SECOND);
    assert_eq!(activity.auto_lock(&clock), Some(AutoLock::ClockWentBack));
}

/// Un retroceso mínimo, como el de un ajuste de NTP, no cierra la sesión.
#[test]
fn clock_adjusted_within_the_slack_keeps_the_session_open() {
    for step in [Duration::from_millis(200), SECOND, CLOCK_SLACK] {
        let clock = FakeClock::new();
        let activity = Activity::starting(&clock);
        clock.turn_back(step);
        assert_eq!(activity.auto_lock(&clock), None, "{step:?}");
    }
}

/// El ajuste tolerado no reinicia la cuenta: el bloqueo por inactividad
/// llega, como mucho, el margen más tarde.
#[test]
fn clock_adjusted_within_the_slack_delays_the_idle_lock_by_no_more_than_the_slack() {
    let clock = FakeClock::new();
    let activity = Activity::starting(&clock);
    clock.turn_back(CLOCK_SLACK);
    clock.advance(IDLE_LIMIT + CLOCK_SLACK - SECOND);
    assert_eq!(activity.auto_lock(&clock), None);
    clock.advance(SECOND);
    assert_eq!(activity.auto_lock(&clock), Some(AutoLock::Idle));
}

/// Los tres plazos de la política, con su número: cinco minutos sin
/// actividad, cinco segundos de retroceso del reloj y dos minutos de vista.
/// Las demás pruebas los citan por su nombre; aquí se escriben, y se
/// comprueba el borde de cada uno al nanosegundo.
#[test]
fn published_limits_of_the_session_policy_are_the_written_ones() {
    const TICK: Duration = Duration::from_nanos(1);
    let (idle, slack, ticket) = (
        Duration::from_secs(300),
        Duration::from_secs(5),
        Duration::from_secs(120),
    );
    let after = |advance: Duration| {
        let clock = FakeClock::new();
        let activity = Activity::starting(&clock);
        clock.advance(advance);
        activity.auto_lock(&clock)
    };
    assert_eq!(after(idle - TICK), None);
    assert_eq!(after(idle), Some(AutoLock::Idle));
    let turned_back = |back: Duration| {
        let clock = FakeClock::new();
        let activity = Activity::starting(&clock);
        clock.turn_back(back);
        activity.auto_lock(&clock)
    };
    assert_eq!(turned_back(slack), None);
    assert_eq!(turned_back(slack + TICK), Some(AutoLock::ClockWentBack));
    let redeemed_after = |age: Duration| {
        let clock = FakeClock::new();
        let mut consent = shown(&clock);
        clock.advance(age);
        consent.redeem("vista", &clock)
    };
    assert_eq!(redeemed_after(ticket - TICK), Ok("pendiente"));
    assert_eq!(redeemed_after(ticket), Err(TicketRefusal::Expired));
}

#[test]
fn auto_lock_is_one_event_with_its_reason() {
    let clock = FakeClock::new();
    let activity = Activity::starting(&clock);
    clock.advance(IDLE_LIMIT);
    let (_, events) = capture(|| activity.auto_lock(&clock));
    let locked = named(&events, "session.auto_lock");
    assert_eq!(locked.len(), 1);
    assert_eq!(locked[0]["level"], "INFO");
    assert_eq!(locked[0]["reason"], "idle");
}

/// La inactividad es rutina; que el reloj retroceda no: su bloqueo es un
/// aviso, con su propio motivo.
#[test]
fn auto_lock_for_a_clock_turned_back_is_one_warning_with_its_reason() {
    let clock = FakeClock::new();
    let activity = Activity::starting(&clock);
    clock.turn_back(CLOCK_SLACK + SECOND);
    let (_, events) = capture(|| activity.auto_lock(&clock));
    assert_eq!(events.len(), 1);
    let locked = named(&events, "session.auto_lock");
    assert_eq!(locked.len(), 1);
    assert_eq!(locked[0]["level"], "WARN");
    assert_eq!(locked[0]["reason"], "clock");
}

/// Vista enseñada con el identificador «vista» y un pendiente cualquiera.
fn shown(clock: &FakeClock) -> Consent<&'static str> {
    let mut consent = Consent::default();
    consent.show("vista".into(), "pendiente", clock);
    consent
}

#[test]
fn ticket_is_redeemed_once() {
    let clock = FakeClock::new();
    let mut consent = shown(&clock);
    assert_eq!(consent.redeem("vista", &clock), Ok("pendiente"));
    assert_eq!(consent.redeem("vista", &clock), Err(TicketRefusal::Missing));
}

#[test]
fn ticket_of_another_view_is_refused_and_spends_the_current_one() {
    let clock = FakeClock::new();
    let mut consent = shown(&clock);
    assert_eq!(consent.redeem("otra", &clock), Err(TicketRefusal::Mismatch));
    assert_eq!(consent.redeem("vista", &clock), Err(TicketRefusal::Missing));
}

#[test]
fn ticket_is_valid_one_second_before_its_lifetime() {
    let clock = FakeClock::new();
    let mut consent = shown(&clock);
    clock.advance(TICKET_LIFETIME - SECOND);
    assert_eq!(consent.redeem("vista", &clock), Ok("pendiente"));
}

#[test]
fn ticket_expires_at_its_lifetime() {
    let clock = FakeClock::new();
    let mut consent = shown(&clock);
    clock.advance(TICKET_LIFETIME);
    assert_eq!(consent.redeem("vista", &clock), Err(TicketRefusal::Expired));
}

/// Una vista enseñada «después» de ahora delata un reloj que retrocedió.
#[test]
fn ticket_shown_after_now_is_expired() {
    let clock = FakeClock::new();
    let mut consent = shown(&clock);
    clock.turn_back(SECOND);
    assert_eq!(consent.redeem("vista", &clock), Err(TicketRefusal::Expired));
}

/// Canjeada antes de preguntar dónde guardar, sigue valiendo si la
/// respuesta llega a tiempo.
#[test]
fn ticket_redeemed_early_is_confirmed_while_in_time() {
    let clock = FakeClock::new();
    let mut consent = shown(&clock);
    let (pending, validity) = consent.redeem_early("vista", &clock).unwrap();
    clock.advance(TICKET_LIFETIME - SECOND);
    assert_eq!(pending, "pendiente");
    assert_eq!(validity.confirm(&clock), Ok(()));
}

/// Si la persona tarda en contestar más de lo que vale la vista, lo
/// pendiente ya no se usa, y el rechazo deja su evento.
#[test]
fn ticket_redeemed_early_expires_while_the_person_answers() {
    let clock = FakeClock::new();
    let mut consent = shown(&clock);
    let (_, validity) = consent.redeem_early("vista", &clock).unwrap();
    clock.advance(TICKET_LIFETIME);
    let (outcome, events) = capture(|| validity.confirm(&clock));
    assert_eq!(outcome, Err(TicketRefusal::Expired));
    assert_eq!(
        named(&events, "consent.ticket_rejected")[0]["reason"],
        "expired"
    );
}

/// Canjeada antes de tiempo o no, vale una sola vez.
#[test]
fn ticket_redeemed_early_is_spent() {
    let clock = FakeClock::new();
    let mut consent = shown(&clock);
    assert!(consent.redeem_early("vista", &clock).is_ok());
    assert_eq!(consent.redeem("vista", &clock), Err(TicketRefusal::Missing));
}

/// Una vista canjeada cuya decisión no llegó a tomarse vuelve a esperar con
/// otro identificador y con la vigencia que le quedaba: reponerla no la
/// rejuvenece.
#[test]
fn ticket_shown_again_waits_under_its_new_name_with_the_time_it_had_left() {
    let clock = FakeClock::new();
    let mut consent = shown(&clock);
    clock.advance(TICKET_LIFETIME - SECOND);
    let (pending, validity) = consent.redeem_early("vista", &clock).unwrap();
    consent.show_again("repuesta".into(), pending, validity);
    assert_eq!(consent.redeem("repuesta", &clock), Ok("pendiente"));

    let mut consent = shown(&clock);
    clock.advance(TICKET_LIFETIME - SECOND);
    let (pending, validity) = consent.redeem_early("vista", &clock).unwrap();
    consent.show_again("repuesta".into(), pending, validity);
    clock.advance(SECOND);
    assert_eq!(
        consent.redeem("repuesta", &clock),
        Err(TicketRefusal::Expired)
    );
}

/// Hay vista enseñada desde que se enseña o se repone hasta que se canjea o
/// se retira.
#[test]
fn ticket_is_shown_until_it_is_redeemed_or_withdrawn() {
    let clock = FakeClock::new();
    let mut consent = Consent::<&str>::default();
    assert!(!consent.is_shown());
    consent.show("vista".into(), "pendiente", &clock);
    assert!(consent.is_shown());
    let (pending, validity) = consent.redeem_early("vista", &clock).unwrap();
    assert!(!consent.is_shown());
    consent.show_again("repuesta".into(), pending, validity);
    assert!(consent.is_shown());
    consent.withdraw();
    assert!(!consent.is_shown());
}

#[test]
fn ticket_withdrawn_is_missing() {
    let clock = FakeClock::new();
    let mut consent = shown(&clock);
    consent.withdraw();
    assert_eq!(consent.redeem("vista", &clock), Err(TicketRefusal::Missing));
}

#[test]
fn ticket_refusal_is_one_warning_with_its_reason() {
    let clock = FakeClock::new();
    let mut consent = shown(&clock);
    let (_, events) = capture(|| consent.redeem("otra", &clock));
    let rejected = named(&events, "consent.ticket_rejected");
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0]["level"], "WARN");
    assert_eq!(rejected[0]["reason"], "mismatch");
}

#[test]
fn ticket_refusal_without_a_view_names_that_it_is_missing() {
    let clock = FakeClock::new();
    let mut consent = Consent::<&str>::default();
    let (outcome, events) = capture(|| consent.redeem("vista", &clock));
    assert_eq!(outcome, Err(TicketRefusal::Missing));
    let rejected = named(&events, "consent.ticket_rejected");
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0]["level"], "WARN");
    assert_eq!(rejected[0]["reason"], "missing");
}

fn phrase() -> Zeroizing<String> {
    Zeroizing::new("frase sintética de la política".to_owned())
}

/// Sin vigilancia de sesión no se crea ni se abre ningún almacén.
#[test]
fn store_is_not_opened_without_a_session_watch() {
    let (gate, watch) = (MemoryGate::default(), FakeWatch::default());
    watch.set(false);
    let access = Access::over(&gate, &watch);
    let refused = open_or_create(&access, Mode::Source, phrase(), Some(phrase()));
    assert!(matches!(refused, Err(AppError::Unwatched)));
    assert!(gate.take_journal().is_empty());
}

/// La vigilancia se consulta en cada intento: los mismos puertos que no
/// abrieron con ella caída abren en cuanto vuelve.
#[test]
fn store_opens_once_the_session_watch_is_back() {
    let (gate, watch) = (MemoryGate::default(), FakeWatch::default());
    let access = Access::over(&gate, &watch);
    watch.set(false);
    let refused = open_or_create(&access, Mode::Source, phrase(), Some(phrase()));
    assert!(matches!(refused, Err(AppError::Unwatched)));
    watch.set(true);
    let opened = open_or_create(&access, Mode::Source, phrase(), Some(phrase())).unwrap();
    assert_eq!(opened.mode(), Mode::Source);
    // El intento rechazado no pidió nada a la puerta: todo es del segundo.
    assert_eq!(
        gate.take_journal(),
        [
            GateCall::Prepare,
            GateCall::Exists(Mode::Source),
            GateCall::Create(Mode::Source),
            GateCall::ClearGuard(Mode::Source)
        ]
    );
}

#[test]
fn refusal_without_a_session_watch_is_one_warning() {
    let (gate, watch) = (MemoryGate::default(), FakeWatch::default());
    watch.set(false);
    let access = Access::over(&gate, &watch);
    let (refusal, events) = capture(|| open_or_create(&access, Mode::Source, phrase(), None).err());
    assert_eq!(refusal, Some(AppError::Unwatched));
    let refused = named(&events, "session.monitor_unavailable");
    assert_eq!(refused.len(), 1);
    assert_eq!(refused[0]["level"], "WARN");
}

/// Trabajo previo con un borrador de tres mensajes ofrecido.
fn drafted() -> Drafting {
    let mut drafting = Drafting::default();
    drafting.offer(super::bench::three_lines());
    drafting
}

/// Comprometida la entrega, el borrador queda emitido aunque el archivo no
/// llegue a constar.
#[test]
fn draft_is_emitted_once_the_delivery_is_committed() {
    let mut bench = Bench::new();
    let mut drafting = drafted();
    let (source, preview) = bench.reviewed();
    let receipt_id = source.receipt_id().to_owned();
    let output = Output::File(Path::new("/intercambio/emitida.slines"));
    bench
        .files
        .fail_next_write(WriteStep::Write, std::io::ErrorKind::StorageFull);
    let result = commit_initial(
        &mut bench.ports(),
        &mut drafting,
        source,
        preview,
        output,
        false,
    )
    .resolved();
    assert_eq!(
        result,
        Ok(ExportResult::Pending {
            receipt_id,
            operation_id: crate::OperationId::initial(),
        })
    );
    assert_eq!(drafting.draft().err(), Some(AppError::NoDraft));
}

/// Una vista caducada no emite nada: el borrador sigue ahí para revisarlo.
#[test]
fn draft_survives_a_refused_delivery() {
    let mut bench = Bench::new();
    let mut drafting = drafted();
    let (source, preview) = bench.reviewed();
    bench.clock.advance(TICKET_LIFETIME);
    let output = Output::Codes;
    let result = commit_initial(
        &mut bench.ports(),
        &mut drafting,
        source,
        preview,
        output,
        false,
    )
    .resolved();
    assert_eq!(result, Err(AppError::Protocol(Error::StalePreview)));
    assert!(drafting.draft().is_ok());
}
