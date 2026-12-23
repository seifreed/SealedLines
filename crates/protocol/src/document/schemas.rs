//! Contratos JSON Schema integrados y elección del que corresponde a cada
//! documento según su versión.
use super::{Document, envelope::kind_of};
use crate::{
    Error, Operation, format,
    limits::{FIRST_FORMAT_VERSION, PADDED_FORMAT_VERSION},
};
use serde_json::Value;
use std::sync::LazyLock;

/// Los cinco contratos v1 y los tres que cambian en la versión 2.
#[derive(Clone, Copy)]
pub(super) enum Schema {
    /// Sobre v1.
    Envelope,
    /// Cabecera JOSE.
    Header,
    /// Entrega v1.
    Delivery,
    /// Recibo v1.
    Receipt,
    /// Revelación.
    Disclosure,
    /// Sobre v2.
    EnvelopeV2,
    /// Entrega v2.
    DeliveryV2,
    /// Recibo v2.
    ReceiptV2,
}

/// Número de contratos embebidos.
const SCHEMA_COUNT: usize = 8;

/// Por qué un contrato embebido no sirve. Solo puede darse por un defecto
/// del repositorio, nunca por una entrada del usuario.
#[derive(Debug)]
pub(super) enum Defect {
    /// El archivo no es JSON.
    Json,
    /// No es un JSON Schema 2020-12 válido.
    Contract,
    /// No se puede compilar sin red.
    Compile,
}

/// Los ocho contratos compilados, cada uno con su nombre.
pub(super) struct Validators {
    envelope: jsonschema::Validator,
    header: jsonschema::Validator,
    delivery: jsonschema::Validator,
    receipt: jsonschema::Validator,
    disclosure: jsonschema::Validator,
    envelope_v2: jsonschema::Validator,
    delivery_v2: jsonschema::Validator,
    receipt_v2: jsonschema::Validator,
}
impl Validators {
    fn of(&self, schema: Schema) -> &jsonschema::Validator {
        match schema {
            Schema::Envelope => &self.envelope,
            Schema::Header => &self.header,
            Schema::Delivery => &self.delivery,
            Schema::Receipt => &self.receipt,
            Schema::Disclosure => &self.disclosure,
            Schema::EnvelopeV2 => &self.envelope_v2,
            Schema::DeliveryV2 => &self.delivery_v2,
            Schema::ReceiptV2 => &self.receipt_v2,
        }
    }
}

/// Compila un contrato embebido.
fn compile(schema: Schema) -> Result<jsonschema::Validator, Defect> {
    let schema: Value = serde_json::from_str(schema.source()).map_err(|_| Defect::Json)?;
    jsonschema::meta::validate(&schema).map_err(|_| Defect::Contract)?;
    jsonschema::validator_for(&schema).map_err(|_| Defect::Compile)
}

/// Compila los ocho contratos embebidos.
pub(super) fn compile_all() -> Result<Validators, Defect> {
    Ok(Validators {
        envelope: compile(Schema::Envelope)?,
        header: compile(Schema::Header)?,
        delivery: compile(Schema::Delivery)?,
        receipt: compile(Schema::Receipt)?,
        disclosure: compile(Schema::Disclosure)?,
        envelope_v2: compile(Schema::EnvelopeV2)?,
        delivery_v2: compile(Schema::DeliveryV2)?,
        receipt_v2: compile(Schema::ReceiptV2)?,
    })
}

#[expect(
    clippy::expect_used,
    reason = "los esquemas van embebidos en el binario y la prueba `embedded_schemas_compile` falla si alguno no compila: aquí no llega ninguna entrada del usuario"
)]
static VALIDATORS: LazyLock<Validators> = LazyLock::new(|| {
    let started = crate::metrics::start();
    let validators = compile_all().expect("Contratos integrados válidos y compilables sin red");
    tracing::debug!(
        event_name = "schema.initialized",
        count = SCHEMA_COUNT,
        duration_ms = started.elapsed_ms(),
        "Esquemas integrados compilados"
    );
    validators
});

impl Schema {
    /// Contrato que rige un documento. Fuera de la versión 1 solo se admiten
    /// las combinaciones que este lector implementa: sobre v2 `initial` o
    /// `grant`, entrega v2 y recibo v2. La petición no tiene versión 2. Todo
    /// lo demás es de otra versión.
    pub(super) fn of(document: Document, value: &Value) -> Result<Self, Error> {
        let (first, second) = match document {
            Document::Envelope => (Self::Envelope, Some(Self::EnvelopeV2)),
            Document::Delivery => (Self::Delivery, Some(Self::DeliveryV2)),
            Document::Receipt => (Self::Receipt, Some(Self::ReceiptV2)),
            Document::Header => (Self::Header, None),
            Document::Disclosure => (Self::Disclosure, None),
        };
        let declared = value.get(format::VERSION).and_then(Value::as_u64);
        let (Some(second), Some(version)) = (second, declared) else {
            return Ok(first);
        };
        if version == u64::from(FIRST_FORMAT_VERSION) {
            return Ok(first);
        }
        let kind = kind_of(value);
        let implemented = version == u64::from(PADDED_FORMAT_VERSION)
            && (!matches!(document, Document::Envelope)
                || matches!(kind, Some(Operation::Initial | Operation::Grant)));
        if implemented {
            Ok(second)
        } else {
            Err(Error::Version)
        }
    }

    /// El documento cumple este contrato.
    pub(super) fn is_valid(self, value: &Value) -> bool {
        VALIDATORS.of(self).is_valid(value)
    }

    fn source(self) -> &'static str {
        match self {
            Self::Envelope => include_str!("../../../../schemas/envelope.schema.json"),
            Self::Header => include_str!("../../../../schemas/header.schema.json"),
            Self::Delivery => include_str!("../../../../schemas/delivery.schema.json"),
            Self::Receipt => include_str!("../../../../schemas/receipt.schema.json"),
            Self::Disclosure => include_str!("../../../../schemas/disclosure.schema.json"),
            Self::EnvelopeV2 => include_str!("../../../../schemas/envelope-v2.schema.json"),
            Self::DeliveryV2 => include_str!("../../../../schemas/delivery-v2.schema.json"),
            Self::ReceiptV2 => include_str!("../../../../schemas/receipt-v2.schema.json"),
        }
    }
}
