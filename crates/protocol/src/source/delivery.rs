//! Entregas: presentación de las posiciones elegidas, firma y comprobación.
use super::{LOG_TARGET, SourceCase};
use crate::{
    DeliveryKind, Envelope, Error, Operation,
    document::{answer_request, delivery_claims, delivery_envelope},
    format::{DELIVERY_TYPE, TYPE_HEADER, claim_name},
    viewer::Origin,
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
    /// Leer el sobre recién serializado.
    Envelope,
    /// Verificar la entrega con la clave del expediente.
    Verify,
}

impl Step {
    /// Nombre del paso en los eventos de emisión y de exportación.
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Presentation => "presentation",
            Self::Sign => "sign",
            Self::Envelope => "envelope",
            Self::Verify => "verify",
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
    /// Otra entrega inicial de este recibo, con esas posiciones: lo que la
    /// vía pública no deja pedir, para probar que quien la recibe la rechaza.
    #[cfg(feature = "testing")]
    pub(crate) fn second_initial(&self, slots: &[u16]) -> Result<Vec<u8>, Error> {
        self.delivery(slots, None)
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
    /// Firma la emisión completa y la comprueba como la comprobaría quien
    /// la recibe. No publica ni autoriza ninguna posición. Lo que así se
    /// lee es el tramo: los mensajes del expediente son los que se firmaron
    /// o, en uno restaurado, los que se leyeron de ese mismo recibo.
    /// `origin` dice si lo que se comprueba se acaba de emitir o se guardó.
    pub(super) fn self_check(&self, positions: &[u16], origin: Origin) -> Result<(), Failure> {
        self.build_delivery(positions, None, Purpose::SelfCheck, origin)
            .map(|_| ())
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
        let bytes = envelope.to_string().into_bytes();
        let envelope = Envelope::read(&bytes).map_err(failed(Step::Envelope))?;
        // La verificación ya exige que las posiciones declaradas, que son
        // `slots`, sean exactamente las reveladas, y que el recibo sea el de
        // su identificador: no hay nada más que comparar después.
        self.verify_own(&envelope, origin)
            .map_err(failed(Step::Verify))?;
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
    /// Presentación SD-JWT con las revelaciones de `slots`. Van en el orden
    /// en que el recibo las guarda, que al emitir es el de sus posiciones.
    fn present(&self, slots: &[u16]) -> Result<String, Failure> {
        let names: Vec<_> = slots.iter().copied().map(claim_name).collect();
        let names: Vec<_> = names.iter().map(String::as_str).collect();
        let disclosures = holder::select_disclosures(&self.full, &names);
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
