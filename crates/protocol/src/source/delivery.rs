//! Entregas: presentación de las posiciones elegidas, firma y comprobación.
use super::{LOG_TARGET, SourceCase};
use crate::{
    Envelope, Error, Operation, ViewerCase,
    document::{answer_request, delivery_claims, delivery_envelope},
    format::{DELIVERY_TYPE, TYPE_HEADER, claim_name},
    viewer::{DeliveryKind, Origin, verify, verify_initial_from},
};
use affinidi_sd_jwt::{JwtSigner, Sha256Hasher, holder};
use serde_json::{Value, json};

/// Para qué se firma una entrega.
#[derive(Clone, Copy)]
enum Purpose {
    /// Comprobar el expediente; el resultado no sale de la memoria.
    SelfCheck,
    /// Archivo que recibirá el destinatario.
    Export,
}

impl Purpose {
    /// Palabra fija para el registro.
    fn as_str(self) -> &'static str {
        match self {
            Self::SelfCheck => "self_check",
            Self::Export => "export",
        }
    }
}

/// Paso de la firma o de la comprobación propia.
#[derive(Clone, Copy)]
pub(super) enum Step {
    /// Reunir las revelaciones elegidas.
    Presentation,
    /// Firmar la entrega.
    Sign,
    /// Serializar el sobre.
    Encode,
    /// Leer el sobre recién serializado.
    Envelope,
    /// Verificar la entrega con la clave del expediente.
    Verify,
    /// Comparar lo verificado con lo pedido.
    Selection,
    /// La entrega completa, leída como la leería un destinatario.
    Reverify,
    /// Comparar lo leído con el tramo.
    Compare,
}

impl Step {
    /// Nombre del paso en los eventos de emisión y de exportación.
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Presentation => "presentation",
            Self::Sign => "sign",
            Self::Encode => "encode",
            Self::Envelope => "envelope",
            Self::Verify | Self::Reverify => "verify",
            Self::Selection => "selection",
            Self::Compare => "compare",
        }
    }
    /// Nombre del paso al restaurar un expediente guardado.
    pub(super) fn restore_name(self) -> &'static str {
        match self {
            Self::Reverify => "self_check_verify",
            Self::Compare => "self_check_compare",
            Self::Presentation
            | Self::Sign
            | Self::Encode
            | Self::Envelope
            | Self::Verify
            | Self::Selection => "self_check_delivery",
        }
    }
}

/// Error de una entrega junto al paso que falló: quien llama lo registra una
/// sola vez con su contexto.
pub(super) struct Failure {
    /// Error que recibe quien llama.
    pub(super) error: Error,
    /// Paso que falló.
    pub(super) step: Step,
}

/// Adjunta a un error el paso en el que ocurrió.
fn failed(step: Step) -> impl FnOnce(Error) -> Failure {
    move |error| Failure { error, step }
}

impl SourceCase {
    /// Bytes ya firmados de la entrega inicial, o de la ampliación de una
    /// petición, para exportarlos otra vez sin firmar de nuevo. Lo que este
    /// expediente no ha emitido no se puede repetir.
    pub fn retry_export(&self, request_id: Option<&str>) -> Result<&[u8], Error> {
        match request_id {
            Some(id) => self.grants.get(id),
            None => self.initial.as_ref(),
        }
        .map(Vec::as_slice)
        .ok_or(Error::RequestMismatch)
    }
    /// Entrega para el destinatario; un fallo es un defecto y se registra.
    pub(super) fn delivery(
        &self,
        slots: &[u16],
        request_id: Option<&str>,
    ) -> Result<Vec<u8>, Error> {
        self.build_delivery(slots, request_id, Purpose::Export, Origin::External)
            .map_err(|Failure { error, step }| {
                tracing::error!(
                    target: LOG_TARGET,
                    event_name = "delivery.self_check_failed",
                    error_code = error.code(),
                    step = step.name(),
                    "La entrega recién firmada no supera la comprobación propia"
                );
                error
            })
    }
    /// Firma la emisión completa y la lee como un destinatario: debe coincidir
    /// con el tramo. No publica ni autoriza ninguna posición.
    /// `origin` dice si lo que se comprueba se acaba de emitir o se guardó.
    pub(super) fn self_check(&self, positions: &[u16], origin: Origin) -> Result<(), Failure> {
        let bytes = self.build_delivery(positions, None, Purpose::SelfCheck, origin)?;
        let verified = verify_initial_from(&bytes, origin).map_err(failed(Step::Reverify))?;
        let viewer = ViewerCase::open(verified);
        if self.matches_viewer(&viewer) {
            Ok(())
        } else {
            Err(failed(Step::Compare)(Error::Profile))
        }
    }
    /// Firma y comprueba una entrega.
    fn build_delivery(
        &self,
        slots: &[u16],
        request_id: Option<&str>,
        purpose: Purpose,
        origin: Origin,
    ) -> Result<Vec<u8>, Failure> {
        let presentation = self.present(slots)?;
        let kind = if request_id.is_some() {
            DeliveryKind::Grant
        } else {
            DeliveryKind::Initial
        };
        let envelope = self.sign_envelope(slots, request_id, kind.operation(), &presentation)?;
        let bytes = serde_json::to_vec(&envelope)
            .map_err(|_| Error::Format)
            .map_err(failed(Step::Encode))?;
        let envelope = Envelope::read(&bytes).map_err(failed(Step::Envelope))?;
        let verified = verify(&envelope, kind, &self.key, origin).map_err(failed(Step::Verify))?;
        if verified.positions() != slots || verified.receipt_id() != self.receipt_id {
            return Err(failed(Step::Selection)(Error::Profile));
        }
        // `positions` es el número de posiciones reveladas, nunca cuáles.
        tracing::debug!(
            target: LOG_TARGET,
            event_name = "delivery.signed",
            kind = kind.operation().as_str(),
            purpose = purpose.as_str(),
            positions = slots.len(),
            bytes = bytes.len(),
            "Entrega firmada y comprobada"
        );
        Ok(bytes)
    }
    /// Presentación SD-JWT con las revelaciones de `slots`, en orden.
    fn present(&self, slots: &[u16]) -> Result<String, Failure> {
        let names: Vec<_> = slots.iter().copied().map(claim_name).collect();
        let names: Vec<_> = names.iter().map(String::as_str).collect();
        let mut disclosures = holder::select_disclosures(&self.full, &names);
        disclosures.sort_by(|a, b| a.claim_name.cmp(&b.claim_name));
        holder::present(&self.full, &disclosures, None, &Sha256Hasher)
            .map(|presentation| presentation.serialize())
            .map_err(|_| Error::Profile)
            .map_err(failed(Step::Presentation))
    }
    /// Sobre con la entrega firmada; solo la inicial lleva la clave pública.
    fn sign_envelope(
        &self,
        slots: &[u16],
        request_id: Option<&str>,
        kind: Operation,
        presentation: &str,
    ) -> Result<Value, Failure> {
        let mut payload =
            delivery_claims(self.version, kind, &self.receipt_id, slots, presentation);
        if let Some(id) = request_id {
            answer_request(&mut payload, id);
        }
        let delivery = self
            .signer
            .sign_jwt(&json!({TYPE_HEADER: DELIVERY_TYPE}), &payload)
            .map_err(|_| Error::Signature)
            .map_err(failed(Step::Sign))?;
        let key = request_id.is_none().then_some(&self.key);
        Ok(delivery_envelope(self.version, kind, &delivery, key))
    }
}
