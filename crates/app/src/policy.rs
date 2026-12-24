//! Política de sesión: cuánto tiempo sigue abierto un almacén sin que la
//! persona haga nada y cuánto vale una vista de consentimiento. Las reglas
//! están aquí, con el reloj como puerto; la presentación solo pregunta.
use super::{LOG_TARGET, ports::Clock};
use sealedlines_protocol::PREVIEW_LIFETIME;
use std::time::Duration;

/// Sin actividad de la persona durante este tiempo, el almacén se bloquea.
pub const IDLE_LIMIT: Duration = Duration::from_secs(300);
/// Una vista de consentimiento deja de valer pasado este tiempo: el mismo
/// que el dominio da a la vista previa que hay detrás.
pub const TICKET_LIFETIME: Duration = PREVIEW_LIFETIME;

/// Por qué una sesión abierta debe cerrarse sin que nadie lo pida.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutoLock {
    /// Pasó [`IDLE_LIMIT`] sin actividad de la persona.
    Idle,
    /// El reloj del sistema retrocedió: la inactividad no se puede medir.
    ClockWentBack,
}
impl AutoLock {
    /// Palabra fija para el diagnóstico.
    pub fn name(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::ClockWentBack => "clock",
        }
    }
}

/// Última actividad de la persona, en hora de pared: mide la inactividad
/// aunque el equipo se suspenda.
#[derive(Clone, Copy, Debug)]
pub struct Activity {
    last: Duration,
}
impl Activity {
    /// La sesión empieza ahora.
    pub fn starting(clock: &dyn Clock) -> Self {
        Self { last: clock.wall() }
    }
    /// La persona acaba de hacer algo.
    pub fn touch(&mut self, clock: &dyn Clock) {
        self.last = clock.wall();
    }
    /// Si un almacén abierto debe cerrarse ya, y por qué. Deja el único
    /// evento del bloqueo automático: lo anota quien lo decide.
    pub fn auto_lock(&self, clock: &dyn Clock) -> Option<AutoLock> {
        let reason = match clock.wall().checked_sub(self.last) {
            Some(idle) if idle < IDLE_LIMIT => return None,
            Some(_) => AutoLock::Idle,
            None => AutoLock::ClockWentBack,
        };
        match reason {
            AutoLock::Idle => tracing::info!(
                target: LOG_TARGET,
                event_name = "session.auto_lock",
                reason = reason.name(),
                "Bloqueo automático por inactividad"
            ),
            AutoLock::ClockWentBack => tracing::warn!(
                target: LOG_TARGET,
                event_name = "session.auto_lock",
                reason = reason.name(),
                "Bloqueo automático: el reloj del sistema retrocedió"
            ),
        }
        Some(reason)
    }
}

/// Por qué no vale la vista de consentimiento que cita una decisión.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TicketRefusal {
    /// No hay ninguna vista en curso.
    Missing,
    /// La decisión cita otra vista.
    Mismatch,
    /// La vista caducó, o se enseñó después de ahora: el reloj retrocedió.
    Expired,
}
impl TicketRefusal {
    /// Palabra fija para el diagnóstico.
    pub fn name(self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::Mismatch => "mismatch",
            Self::Expired => "expired",
        }
    }
}

/// Vista de consentimiento enseñada, con lo que espera a la decisión.
struct Ticket<P> {
    id: String,
    /// Hora de pared en que se enseñó.
    shown: Duration,
    pending: P,
}

/// La vista de consentimiento en curso, si la hay. Ata cada decisión a lo
/// que la persona revisó: vale una vez, para esa vista y a tiempo.
pub struct Consent<P> {
    ticket: Option<Ticket<P>>,
}
impl<P> Default for Consent<P> {
    fn default() -> Self {
        Self { ticket: None }
    }
}
impl<P> Consent<P> {
    /// Enseña una vista nueva, que sustituye a la anterior. `id` es el
    /// identificador con el que la decisión deberá citarla.
    pub fn show(&mut self, id: String, pending: P, clock: &dyn Clock) {
        self.ticket = Some(Ticket {
            id,
            shown: clock.wall(),
            pending,
        });
    }
    /// Retira la vista en curso: lo que se revisó ya no es lo que hay.
    pub fn withdraw(&mut self) {
        self.ticket = None;
    }
    /// Lo que espera a la decisión que cita `id`, sin gastar la vista: para
    /// saber si sirve antes de pedir nada más a la persona.
    pub fn check(&self, id: &str, clock: &dyn Clock) -> Result<&P, TicketRefusal> {
        let ticket = self.ticket.as_ref().ok_or(TicketRefusal::Missing)?;
        if ticket.id != id {
            return Err(TicketRefusal::Mismatch);
        }
        let fresh = clock
            .wall()
            .checked_sub(ticket.shown)
            .is_some_and(|age| age < TICKET_LIFETIME);
        if fresh {
            Ok(&ticket.pending)
        } else {
            Err(TicketRefusal::Expired)
        }
    }
    /// Canjea la vista: entrega lo pendiente si la decisión cita esta vista
    /// y a tiempo. Valga o no, la vista queda gastada, y un rechazo deja el
    /// único evento.
    pub fn redeem(&mut self, id: &str, clock: &dyn Clock) -> Result<P, TicketRefusal> {
        let checked = self.check(id, clock).map(|_| ());
        let ticket = self.ticket.take();
        match (checked, ticket) {
            (Ok(()), Some(ticket)) => Ok(ticket.pending),
            (Ok(()), None) => Err(refused(TicketRefusal::Missing)),
            (Err(refusal), _) => Err(refused(refusal)),
        }
    }
}

/// Constancia de una vista de consentimiento que no vale.
fn refused(refusal: TicketRefusal) -> TicketRefusal {
    tracing::warn!(
        target: LOG_TARGET,
        event_name = "consent.ticket_rejected",
        reason = refusal.name(),
        "Vista de consentimiento rechazada; hay que revisarla de nuevo"
    );
    refusal
}
