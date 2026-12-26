//! Sesión: modo elegido, almacén abierto, guardas de acceso y la vista de
//! consentimiento en curso. Cuánto dura una sesión sin actividad y cuánto
//! vale una vista lo decide `sealedlines_app::policy`; aquí se pregunta y se
//! traduce la respuesta a lo que ve la persona.
use super::{
    LOG_TARGET,
    action::DesktopMode,
    controller::{Adapters, Controller},
    failure::{Failure, UI_LOCKED, UI_MODE, UI_STATE, UI_TICKET, fail},
    ids,
    view::{PreviewView, Purpose, Refusal, Screen},
};
use sealedlines_app::{
    OperationId,
    drafting::Drafting,
    import::IncomingDelivery,
    policy::{Activity, Consent, Validity},
    ports::{AnyStore, CaseIndex, Exchange, OpenStore, SourceStore, ViewerStore},
};
use sealedlines_protocol::{SourceCase, SourcePreview};

/// Palabra del diagnóstico cuando no hay modo elegido.
const NO_MODE_TOKEN: &str = "none";

pub(super) struct Session {
    pub(super) mode: Option<DesktopMode>,
    pub(super) vault: Option<OpenStore>,
    /// Última actividad de la persona.
    pub(super) activity: Activity,
}
impl Session {
    pub(super) fn new(activity: Activity) -> Self {
        Self {
            mode: None,
            vault: None,
            activity,
        }
    }
    /// Palabra fija del modo para el diagnóstico: la que le da la
    /// aplicación, o que no hay ninguno elegido.
    pub(super) fn mode_token(&self) -> &'static str {
        self.mode.map_or(NO_MODE_TOKEN, |mode| mode.core().name())
    }
}

/// Lo que espera a la decisión de la persona tras una vista de consentimiento.
pub(super) enum Pending {
    Initial {
        source: Box<SourceCase>,
        preview: SourcePreview,
    },
    Grant {
        id: String,
        preview: SourcePreview,
    },
    Delivery(IncomingDelivery),
    /// Salida reservada que se quiere exportar otra vez.
    Retry {
        /// Recibo del expediente.
        id: String,
        /// Salida reservada.
        operation_id: OperationId,
    },
}
impl Pending {
    pub(super) fn purpose(&self) -> Purpose {
        match self {
            Self::Initial { .. } => Purpose::Initial,
            Self::Grant { .. } => Purpose::Grant,
            Self::Delivery(_) => Purpose::Delivery,
            Self::Retry { .. } => Purpose::Retry,
        }
    }
}
/// Expediente abierto y vista de consentimiento en curso.
#[derive(Default)]
pub(super) struct Focus {
    pub(super) current: Option<String>,
    pub(super) ticket: Consent<Pending>,
}

/// Constancia de una vista de consentimiento que queda a la espera.
fn ticket_issued(pending: &Pending) {
    tracing::debug!(
        target: LOG_TARGET,
        event_name = "consent.ticket_issued",
        purpose = pending.purpose().token(),
        "Vista de consentimiento emitida"
    );
}

/// La vista de consentimiento falta, caducó o no es la que se decide.
fn stale_ticket() -> Failure {
    fail(UI_TICKET, Refusal::ReviewSelection)
}
/// El almacén está bloqueado: el único rechazo que lo dice.
pub(super) fn locked() -> Failure {
    fail(UI_LOCKED, Refusal::UnlockFirst)
}
/// La acción pertenece al otro modo.
fn other_mode() -> Failure {
    tracing::debug!(
        target: LOG_TARGET,
        event_name = "session.guard_denied",
        reason = "wrong_mode",
        "Acción denegada: pertenece al otro modo"
    );
    fail(UI_MODE, Refusal::OtherMode)
}
/// Puertos de un caso de uso de intercambio sobre un almacén ya elegido.
fn ports<'a, S: ?Sized>(store: &'a mut S, adapters: &'a mut Adapters) -> Exchange<'a, S> {
    Exchange {
        store,
        files: &*adapters.files,
        clock: &*adapters.clock,
        entropy: &mut *adapters.entropy,
    }
}

impl Controller {
    /// Anota que la persona acaba de hacer algo.
    pub(super) fn touch(&mut self) {
        self.session.activity.touch(&*self.adapters.clock);
    }
    /// Cierra el almacén abierto si la política de sesión dice que ya toca.
    pub(super) fn check_time(&mut self) {
        let due = self.session.vault.is_some()
            && self
                .session
                .activity
                .auto_lock(&*self.adapters.clock)
                .is_some();
        if due {
            self.lock();
        }
    }
    /// Comprueba la inactividad y exige el almacén abierto. La denegación
    /// consta en el registro.
    pub(super) fn require_open(&mut self) -> Result<(), Failure> {
        self.require_open_unlogged().inspect_err(|_| {
            tracing::debug!(
                target: LOG_TARGET,
                event_name = "session.guard_denied",
                reason = "locked",
                "Acción denegada: el almacén está bloqueado"
            );
        })
    }
    /// Como [`Controller::require_open`], sin anotar la denegación: para las
    /// acciones que no dejan ninguna constancia.
    pub(super) fn require_open_unlogged(&mut self) -> Result<(), Failure> {
        self.check_time();
        if self.session.vault.is_none() {
            return Err(locked());
        }
        Ok(())
    }
    /// El almacén abierto, tras comprobar la inactividad.
    pub(super) fn store(&mut self) -> Result<&mut OpenStore, Failure> {
        self.require_open()?;
        self.session.vault.as_mut().ok_or_else(locked)
    }
    /// El índice del almacén abierto, del modo que sea.
    pub(super) fn index(&mut self) -> Result<&mut dyn CaseIndex, Failure> {
        Ok(self.store()?.index_mut())
    }
    /// El almacén abierto, si es el de la fuente.
    pub(super) fn source(&mut self) -> Result<&mut dyn SourceStore, Failure> {
        self.store()?.source().ok_or_else(other_mode)
    }
    /// El almacén abierto, si es el del lector.
    pub(super) fn viewer(&mut self) -> Result<&mut dyn ViewerStore, Failure> {
        self.store()?.viewer().ok_or_else(other_mode)
    }
    /// Puertos de un caso de uso de intercambio de la fuente.
    pub(super) fn source_exchange(
        &mut self,
    ) -> Result<Exchange<'_, dyn SourceStore + '_>, Failure> {
        Ok(self.issuing()?.0)
    }
    /// Lo que hace falta para emitir: los puertos de la fuente y el trabajo
    /// previo del que sale el borrador. Como los demás puertos de
    /// intercambio, no vuelve a mirar la inactividad: a ellos solo se llega
    /// desde una acción o desde la respuesta a un diálogo, que ya la miraron;
    /// sin almacén abierto contestan que está bloqueado.
    pub(super) fn issuing(
        &mut self,
    ) -> Result<(Exchange<'_, dyn SourceStore + '_>, &mut Drafting), Failure> {
        let vault = self.session.vault.as_mut().ok_or_else(locked)?;
        let store = vault.source().ok_or_else(other_mode)?;
        Ok((ports(store, &mut self.adapters), &mut self.drafting))
    }
    /// Puertos de un caso de uso de intercambio del lector.
    pub(super) fn viewer_exchange(
        &mut self,
    ) -> Result<Exchange<'_, dyn ViewerStore + '_>, Failure> {
        let vault = self.session.vault.as_mut().ok_or_else(locked)?;
        let store = vault.viewer().ok_or_else(other_mode)?;
        Ok(ports(store, &mut self.adapters))
    }
    /// El almacén abierto y los adaptadores, para un caso de uso de
    /// intercambio que vale en los dos modos.
    pub(super) fn any_store(&mut self) -> Result<(AnyStore<'_>, &mut Adapters), Failure> {
        let vault = self.session.vault.as_mut().ok_or_else(locked)?;
        Ok((vault.any(), &mut self.adapters))
    }
    /// Exige el almacén abierto y que la acción sea del modo en uso.
    pub(super) fn role(&mut self, mode: DesktopMode) -> Result<(), Failure> {
        self.require_open()?;
        if self.session.mode != Some(mode) {
            return Err(other_mode());
        }
        Ok(())
    }
    /// Identificador del expediente abierto.
    pub(super) fn id(&self) -> Result<String, Failure> {
        self.focus
            .current
            .clone()
            .ok_or_else(|| fail(UI_STATE, Refusal::NoCase))
    }
    /// Canjea la vista de consentimiento: vale una vez, para la vista que se
    /// revisó y a tiempo.
    pub(super) fn ticket(&mut self, id: &str) -> Result<Pending, Failure> {
        self.focus
            .ticket
            .redeem(id, &*self.adapters.clock)
            .map_err(|_| stale_ticket())
    }
    /// Canjea la vista de una decisión que aún va a preguntar dónde guardar.
    /// Lo pendiente se entrega ya: así se sabe si la vista sirve antes de
    /// abrir ningún diálogo, y la decisión trabaja solo con lo que le
    /// corresponde. La vigencia se confirma con [`Controller::in_time`]
    /// cuando la persona contesta.
    pub(super) fn ticket_before_asking(
        &mut self,
        id: &str,
    ) -> Result<(Pending, Validity), Failure> {
        self.focus
            .ticket
            .redeem_early(id, &*self.adapters.clock)
            .map_err(|_| stale_ticket())
    }
    /// La vista canjeada antes de preguntar sigue a tiempo.
    pub(super) fn in_time(&self, validity: Validity) -> Result<(), Failure> {
        validity
            .confirm(&*self.adapters.clock)
            .map_err(|_| stale_ticket())
    }
    /// Enseña la vista de consentimiento y guarda lo que queda por decidir.
    /// La decisión cita el identificador con el que se construyó la vista.
    pub(super) fn show_ticket(&mut self, pending: Pending, view: PreviewView) {
        ticket_issued(&pending);
        self.focus
            .ticket
            .show(view.id.clone(), pending, &*self.adapters.clock);
        self.display.screen = Screen::Preview { preview: view };
    }
    /// Deja a la espera de la decisión la vista que sigue en pantalla, tras
    /// canjearla una decisión que no llegó a tomarse. El identificador
    /// anterior ya se gastó: la vista lleva uno nuevo, y la vigencia que le
    /// quedaba. Sin vista en pantalla no hay nada que reponer.
    pub(super) fn keep_reviewing(&mut self, pending: Pending, validity: Validity) {
        let Screen::Preview { preview } = &mut self.display.screen else {
            return;
        };
        ticket_issued(&pending);
        let id = ids::ticket_id();
        preview.id = id.clone();
        self.focus.ticket.show_again(id, pending, validity);
    }
}

/// Puertos de un caso de uso de intercambio sobre el almacén de cualquier
/// modo, ya prestado.
pub(super) fn any_exchange<'a, 'b>(
    store: &'a mut AnyStore<'b>,
    adapters: &'a mut Adapters,
) -> Exchange<'a, AnyStore<'b>> {
    ports(store, adapters)
}
