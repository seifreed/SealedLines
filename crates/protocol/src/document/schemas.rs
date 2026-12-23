//! Contratos JSON Schema integrados y elección del que corresponde a cada
//! documento según su versión.
use super::Document;
use crate::{
    Error, Operation,
    limits::{FIRST_FORMAT_VERSION, PADDED_FORMAT_VERSION},
};
use serde_json::Value;
use std::sync::LazyLock;

/// Los cinco contratos v1 y los tres que cambian en la versión 2.
#[derive(Clone, Copy)]
pub(super) enum Schema {
    Envelope,
    Header,
    Delivery,
    Receipt,
    Disclosure,
    EnvelopeV2,
    DeliveryV2,
    ReceiptV2,
}

/// Todos los contratos, en el orden de declaración de [`Schema`].
const ALL: [Schema; 8] = [
    Schema::Envelope,
    Schema::Header,
    Schema::Delivery,
    Schema::Receipt,
    Schema::Disclosure,
    Schema::EnvelopeV2,
    Schema::DeliveryV2,
    Schema::ReceiptV2,
];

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

/// Compila los ocho contratos embebidos, en el orden de [`ALL`].
pub(super) fn compile_all() -> Result<[jsonschema::Validator; 8], Defect> {
    let mut validators = Vec::with_capacity(ALL.len());
    for schema in ALL {
        let schema: Value = serde_json::from_str(schema.source()).map_err(|_| Defect::Json)?;
        jsonschema::meta::validate(&schema).map_err(|_| Defect::Contract)?;
        validators.push(jsonschema::validator_for(&schema).map_err(|_| Defect::Compile)?);
    }
    validators.try_into().map_err(|_| Defect::Compile)
}

#[expect(
    clippy::expect_used,
    reason = "los esquemas van embebidos en el binario y la prueba `embedded_schemas_compile` falla si alguno no compila: aquí no llega ninguna entrada del usuario"
)]
static VALIDATORS: LazyLock<[jsonschema::Validator; 8]> = LazyLock::new(|| {
    let started = crate::metrics::start();
    let validators = compile_all().expect("Contratos integrados válidos y compilables sin red");
    tracing::debug!(
        event_name = "schema.initialized",
        count = validators.len(),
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
        let (Some(second), Some(version)) = (second, value.get("v").and_then(Value::as_u64)) else {
            return Ok(first);
        };
        if version == u64::from(FIRST_FORMAT_VERSION) {
            return Ok(first);
        }
        let kind = value
            .get("kind")
            .and_then(Value::as_str)
            .and_then(Operation::parse);
        let implemented = version == u64::from(PADDED_FORMAT_VERSION)
            && (!matches!(document, Document::Envelope)
                || matches!(kind, Some(Operation::Initial | Operation::Grant)));
        if implemented {
            Ok(second)
        } else {
            Err(Error::Version)
        }
    }

    pub(super) fn is_valid(self, value: &Value) -> bool {
        // `VALIDATORS` sigue el orden de declaración de la enumeración.
        VALIDATORS[self as usize].is_valid(value)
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
