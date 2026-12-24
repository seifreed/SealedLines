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

/// Retroceso de la hora de pared que se tolera sin cerrar la sesión: lo que
/// corrige de un salto un ajuste de hora (NTP), que solo llega a saltar
/// hacia atrás cuando el desfase pasa de décimas de segundo y rara vez de
/// unos pocos segundos. Más que esto ya no es un ajuste: alguien cambió la
/// hora, o el reloj no es de fiar. Tolerarlo retrasa el bloqueo por
/// inactividad, como mucho, este mismo margen. Motivo y alternativas:
/// docs/decisions/0033.
pub const CLOCK_SLACK: Duration = Duration::from_secs(5);

/// Por qué una sesión abierta debe cerrarse sin que nadie lo pida.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutoLock {
    /// Pasó [`IDLE_LIMIT`] sin actividad de la persona.
    Idle,
    /// El reloj del sistema retrocedió más de [`CLOCK_SLACK`]: la
    /// inactividad no se puede medir.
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
        let now = clock.wall();
        let reason = match now.checked_sub(self.last) {
            Some(idle) if idle < IDLE_LIMIT => return None,
            Some(_) => AutoLock::Idle,
            // Un ajuste de hora, no una manipulación: la sesión sigue y la
            // inactividad se cuenta desde la misma última actividad.
            None if self.last.saturating_sub(now) <= CLOCK_SLACK => return None,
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

/// Hora de pared en que se enseñó una vista de consentimiento: de ella sale
/// si sigue vigente.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shown(Duration);
impl Shown {
    /// La vista sigue vigente: ni caducó ni se enseñó «después» de ahora,
    /// que delataría un reloj que retrocedió.
    fn check(self, clock: &dyn Clock) -> Result<(), TicketRefusal> {
        let fresh = clock
            .wall()
            .checked_sub(self.0)
            .is_some_and(|age| age < TICKET_LIFETIME);
        if fresh {
            Ok(())
        } else {
            Err(TicketRefusal::Expired)
        }
    }
}

/// Vista de consentimiento enseñada, con lo que espera a la decisión.
struct Ticket<P> {
    id: String,
    shown: Shown,
    pending: P,
}
impl<P> Ticket<P> {
    /// La decisión cita esta vista y a tiempo.
    fn check(&self, id: &str, clock: &dyn Clock) -> Result<(), TicketRefusal> {
        if self.id != id {
            return Err(TicketRefusal::Mismatch);
        }
        self.shown.check(clock)
    }
}

/// Vigencia de una vista ya canjeada. Entre canjearla y usar lo pendiente
/// puede pasar tiempo, porque la decisión aún pregunta algo a la persona
/// (dónde guardar): antes de usarlo se confirma que la vista sigue a tiempo.
#[derive(Debug, PartialEq, Eq)]
pub struct Validity(Shown);
impl Validity {
    /// La vista canjeada sigue a tiempo. Un rechazo deja el único evento.
    pub fn confirm(self, clock: &dyn Clock) -> Result<(), TicketRefusal> {
        self.0.check(clock).map_err(refused)
    }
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
            shown: Shown(clock.wall()),
            pending,
        });
    }
    /// Repone una vista ya canjeada cuya decisión no llegó a tomarse (la
    /// persona no eligió dónde guardar): lo pendiente vuelve a esperar,
    /// bajo un identificador nuevo porque el anterior ya se gastó, y con la
    /// vigencia que le quedaba. Reponerla no la rejuvenece: lo que se
    /// revisó sigue siendo de cuando se enseñó.
    pub fn show_again(&mut self, id: String, pending: P, validity: Validity) {
        self.ticket = Some(Ticket {
            id,
            shown: validity.0,
            pending,
        });
    }
    /// Retira la vista en curso: lo que se revisó ya no es lo que hay.
    pub fn withdraw(&mut self) {
        self.ticket = None;
    }
    /// Hay una vista enseñada que nadie ha canjeado ni retirado.
    pub fn is_shown(&self) -> bool {
        self.ticket.is_some()
    }
    /// Canjea la vista: entrega lo pendiente si la decisión cita esta vista
    /// y a tiempo. Valga o no, la vista queda gastada, y un rechazo deja el
    /// único evento.
    pub fn redeem(&mut self, id: &str, clock: &dyn Clock) -> Result<P, TicketRefusal> {
        self.redeem_early(id, clock).map(|(pending, _)| pending)
    }
    /// Canjea la vista para una decisión que aún tiene que preguntar algo a
    /// la persona. Entrega lo pendiente ya, para saber qué se decide antes
    /// de preguntar, y la vigencia que habrá que confirmar al usarlo.
    pub fn redeem_early(
        &mut self,
        id: &str,
        clock: &dyn Clock,
    ) -> Result<(P, Validity), TicketRefusal> {
        let ticket = self
            .ticket
            .take()
            .ok_or_else(|| refused(TicketRefusal::Missing))?;
        ticket.check(id, clock).map_err(refused)?;
        Ok((ticket.pending, Validity(ticket.shown)))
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
