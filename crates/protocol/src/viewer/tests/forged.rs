//! Entregas de un emisor que no es este programa. Las firma con su propia
//! clave, así que todas sus firmas son válidas: solo las reglas del
//! verificador pueden rechazarlas. Es como llega de verdad cada una de estas
//! formas, y por eso se prueban por la entrada pública y no por dentro.
use super::*;
use affinidi_sd_jwt::{Disclosure, SdHasher, Sha256Hasher};
use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use jsonwebtoken::{Algorithm, EncodingKey, Header};
use p256::{SecretKey, elliptic_curve::point::AffineCoordinates, pkcs8::EncodePrivateKey};
use serde::Serialize;
use serde_json::json;

const RECEIPT_TYPE: &str = "sealedlines+sd-jwt";
const DELIVERY_TYPE: &str = "sealedlines-delivery+jwt";
/// Sal sintética de una revelación: dieciséis bytes a cero.
const SALT: &str = "AAAAAAAAAAAAAAAAAAAAAA";
/// Nombres que llevan las revelaciones de un recibo bien hecho.
const OWN_NAMES: [&str; 3] = ["m001", "m002", "m003"];

/// Recibo de tres posiciones firmado por el emisor ajeno, con su clave y
/// las tres revelaciones a las que apuntan sus resúmenes.
struct Forged {
    /// Clave privada del emisor, fija: aquí no hace falta azar.
    private_der: Vec<u8>,
    /// Su clave pública, como viaja en un sobre inicial.
    key: Value,
    /// JWS compacto del recibo.
    receipt: String,
    /// Revelación a la que apunta cada posición, en orden.
    disclosures: Vec<Disclosure>,
}

/// Mensaje sintético de la posición `position`.
fn text_of(position: usize) -> String {
    format!("MARCADOR_SINTETICO_{position:03}")
}

impl Forged {
    /// Firma un recibo en el que la posición `n` apunta a una revelación de
    /// nombre `names[n - 1]`, tras aplicarle `edit`, con el tipo `typ`.
    fn receipt(names: [&str; 3], typ: &str, edit: impl Fn(&mut Value)) -> Self {
        let secret = SecretKey::from_slice(&[7; 32]).unwrap();
        let public = secret.public_key();
        let point = public.as_affine();
        let encoded = |coordinate| BASE64_URL_SAFE_NO_PAD.encode(coordinate);
        let key =
            json!({"kty": "EC", "crv": "P-256", "x": encoded(point.x()), "y": encoded(point.y())});
        let disclosures: Vec<_> = names
            .iter()
            .enumerate()
            .map(|(index, name)| {
                let line = json!({"alias": "A", "text": text_of(index + 1)});
                Disclosure::new_claim_with_salt(SALT, name, line, &Sha256Hasher).unwrap()
            })
            .collect();
        let mut receipt = json!({
            "v": 1,
            "iss": "urn:uuid:00000000-0000-4000-8000-000000000001",
            "n": 3,
            "_sd_alg": "sha-256",
        });
        for (name, disclosure) in OWN_NAMES.iter().zip(&disclosures) {
            receipt[name] = json!({"_sd": [disclosure.digest]});
        }
        edit(&mut receipt);
        let mut forged = Self {
            private_der: secret.to_pkcs8_der().unwrap().as_bytes().to_vec(),
            key,
            receipt: String::new(),
            disclosures,
        };
        forged.receipt = forged.sign(typ, &receipt);
        forged
    }
    /// El recibo que emitiría el programa.
    fn honest() -> Self {
        Self::receipt(OWN_NAMES, RECEIPT_TYPE, |_| {})
    }
    fn sign(&self, typ: &str, payload: &impl Serialize) -> String {
        let mut header = Header::new(Algorithm::ES256);
        header.typ = Some(typ.into());
        jsonwebtoken::encode(
            &header,
            payload,
            &EncodingKey::from_ec_der(&self.private_der),
        )
        .unwrap()
    }
    /// Presentación con las revelaciones a las que apuntan esas posiciones.
    fn presentation(&self, positions: &[usize]) -> String {
        let disclosed: String = positions
            .iter()
            .map(|position| format!("{}~", self.disclosures[position - 1].serialized))
            .collect();
        format!("{}~{disclosed}", self.receipt)
    }
    /// Contenido de una entrega inicial que declara `slots` y lleva esa
    /// presentación.
    fn delivery(&self, slots: &[u16], presentation: &str) -> Value {
        json!({
            "v": 1,
            "kind": "initial",
            "receiptId": Sha256Hasher.hash_b64(self.receipt.as_bytes()),
            "slots": slots,
            "presentation": presentation,
        })
    }
    /// Sobre inicial con ese contenido firmado.
    fn initial(&self, delivery: &Value) -> Vec<u8> {
        let outer = self.sign(DELIVERY_TYPE, delivery);
        self.envelope(&outer)
    }
    /// Sobre inicial con esa entrega ya firmada.
    fn envelope(&self, outer: &str) -> Vec<u8> {
        serde_json::to_vec(&json!({"v": 1, "kind": "initial", "key": self.key, "delivery": outer}))
            .unwrap()
    }
    /// Entrega inicial que revela `positions` y declara `slots`.
    fn revealing(&self, positions: &[usize], slots: &[u16]) -> Vec<u8> {
        self.initial(&self.delivery(slots, &self.presentation(positions)))
    }
    /// Sobre de una ampliación con ese contenido firmado.
    fn grant(&self, delivery: &impl Serialize) -> Vec<u8> {
        let outer = self.sign(DELIVERY_TYPE, delivery);
        serde_json::to_vec(&json!({"v": 1, "kind": "grant", "delivery": outer})).unwrap()
    }
}

/// La verificación rechaza la entrega con ese error y un único aviso de ese
/// paso y, si lo hay, ese motivo.
fn assert_rejected(bytes: &[u8], error: Error, step: &str, reason: Option<&str>) {
    let (result, events) = capture(|| verify_initial(bytes).map(|_| ()));
    assert_eq!(result, Err(error), "{step}");
    let found = named(&events, "signature.rejected");
    assert_eq!(found.len(), 1, "{step}: {found:?}");
    assert_eq!(found[0]["level"], "WARN");
    assert_eq!(found[0]["step"], step);
    assert_eq!(
        found[0].get("reason").and_then(Value::as_str),
        reason,
        "{step}"
    );
    assert_eq!(found[0]["error_code"], error.code());
    assert!(named(&events, "signature.verified").is_empty());
}

/// Lo que el emisor ajeno firma como lo firmaría el programa se verifica:
/// lo que rechaza a las demás es lo que cada prueba cambia.
#[test]
fn delivery_of_a_foreign_issuer_that_follows_the_format_is_verified() {
    let forged = Forged::honest();
    let verified = verify_initial(&forged.revealing(&[2, 3], &[2, 3])).unwrap();
    assert_eq!(verified.positions(), [2, 3]);
    let case = ViewerCase::open(verified);
    let read: Vec<_> = case
        .visible_lines()
        .into_iter()
        .map(|line| match line {
            VisibleLine::Revealed { position, text, .. } => (position, Some(text)),
            VisibleLine::Private { position } => (position, None),
        })
        .collect();
    assert_eq!(
        read,
        [(1, None), (2, Some(text_of(2))), (3, Some(text_of(3)))]
    );
}

/// Una revelación ocupa la posición que lleva su nombre. Si el resumen de
/// una posición apunta a una revelación con el nombre de otra, no revela
/// ninguna de las dos, declare la entrega la que declare.
#[test]
fn disclosure_placed_under_another_position_reveals_nothing() {
    // La posición 2 apunta a una revelación llamada m003 y la 3 a una m002.
    let forged = Forged::receipt(["m001", "m003", "m002"], RECEIPT_TYPE, |_| {});
    for slots in [[2], [3]] {
        for position in [2, 3] {
            let bytes = forged.revealing(&[position], &slots);
            assert_rejected(&bytes, Error::Profile, "disclosures", None);
        }
    }
}

/// Dos revelaciones con el mismo nombre no son una sola posición revelada,
/// aunque una de ellas esté en su sitio.
#[test]
fn two_disclosures_with_the_name_of_one_position_reveal_nothing() {
    // Las posiciones 2 y 3 apuntan cada una a una revelación llamada m003.
    let forged = Forged::receipt(["m001", "m003", "m003"], RECEIPT_TYPE, |_| {});
    assert!(verify_initial(&forged.revealing(&[3], &[3])).is_ok());
    let bytes = forged.revealing(&[2, 3], &[3]);
    assert_rejected(&bytes, Error::Profile, "disclosures", None);
}

/// La entrega declara exactamente las posiciones que revela: ni otra, ni
/// una de menos, ni una de más.
#[test]
fn declared_positions_that_are_not_exactly_the_revealed_ones_are_rejected() {
    let forged = Forged::honest();
    for (revealed, slots) in [
        (vec![3], vec![2]),
        (vec![2, 3], vec![3]),
        (vec![2, 3], vec![2]),
        (vec![3], vec![2, 3]),
        (vec![2], vec![2, 3]),
    ] {
        let bytes = forged.revealing(&revealed, &slots);
        assert_rejected(&bytes, Error::Profile, "slots", None);
    }
}

/// Una revelación que el recibo firmado no reconoce no se acepta, aunque
/// tenga la forma de una.
#[test]
fn disclosure_the_signed_receipt_does_not_point_to_is_rejected() {
    let forged = Forged::honest();
    let other = Forged::receipt(["m001", "m002", "m001"], RECEIPT_TYPE, |_| {});
    let presentation = format!(
        "{}{}~",
        forged.presentation(&[3]),
        other.disclosures[2].serialized
    );
    let bytes = forged.initial(&forged.delivery(&[3], &presentation));
    assert_rejected(&bytes, Error::Profile, "sd_jwt", None);
}

/// El identificador que declara la entrega es el resumen de su recibo.
#[test]
fn delivery_naming_another_receipt_than_the_one_it_carries_is_a_conflict() {
    let forged = Forged::honest();
    let mut delivery = forged.delivery(&[3], &forged.presentation(&[3]));
    delivery["receiptId"] = Sha256Hasher.hash_b64(b"otro recibo").into();
    let bytes = forged.initial(&delivery);
    assert_rejected(&bytes, Error::ReceiptConflict, "receipt_id", None);
}

/// El identificador se coteja antes de comprobar la firma del recibo: una
/// entrega que nombra otro recibo y trae uno cuya firma tampoco vale es, para
/// quien la recibe, de otro recibo. Es el orden que decide el error y el paso.
#[test]
fn delivery_naming_another_receipt_is_a_conflict_before_its_receipt_signature() {
    let mut forged = Forged::honest();
    // La firma de otro JWS de la misma clave: bien formada, y no la del recibo.
    let other_signature = forged.sign(DELIVERY_TYPE, &json!({}));
    let signature = other_signature.rsplit('.').next().unwrap();
    let signed_part = forged.receipt.rsplit_once('.').unwrap().0.to_owned();
    forged.receipt = format!("{signed_part}.{signature}");
    // Con su propio identificador, lo que falla es la firma del recibo.
    let bytes = forged.revealing(&[3], &[3]);
    assert_rejected(&bytes, Error::Signature, "receipt_jws", Some("signature"));
    let mut delivery = forged.delivery(&[3], &forged.presentation(&[3]));
    delivery["receiptId"] = Sha256Hasher.hash_b64(b"otro recibo").into();
    let bytes = forged.initial(&delivery);
    assert_rejected(&bytes, Error::ReceiptConflict, "receipt_id", None);
}

/// La versión se coteja antes que la clase: una entrega firmada que declara
/// otra versión y otra clase que su sobre es de otra versión.
#[test]
fn signed_delivery_of_another_version_and_kind_than_its_envelope_is_a_version_error() {
    let forged = Forged::honest();
    let mut delivery = forged.delivery(&[3], &forged.presentation(&[3]));
    delivery["v"] = 2.into();
    let bytes = forged.initial(&delivery);
    assert_rejected(&bytes, Error::Version, "version", None);
    delivery["kind"] = "grant".into();
    delivery["requestId"] = "00000000-0000-4000-8000-000000000002".into();
    let bytes = forged.initial(&delivery);
    assert_rejected(&bytes, Error::Version, "version", None);
}

/// Cada JWS lleva el tipo de lo que es: un recibo firmado como entrega, o
/// una entrega firmada como recibo, no se confunden aunque su firma valga.
#[test]
fn signed_document_typed_as_the_other_one_is_rejected_by_its_type() {
    let forged = Forged::honest();
    let delivery = forged.delivery(&[3], &forged.presentation(&[3]));
    let mistyped = forged.envelope(&forged.sign(RECEIPT_TYPE, &delivery));
    assert_rejected(&mistyped, Error::Profile, "outer_jws", Some("typ"));
    let forged = Forged::receipt(OWN_NAMES, DELIVERY_TYPE, |_| {});
    let bytes = forged.revealing(&[3], &[3]);
    assert_rejected(&bytes, Error::Profile, "receipt_jws", Some("typ"));
}

/// Un JWS con el tipo que toca y un contenido que no es el documento que
/// dice ser se rechaza por su contenido, antes de mirar la firma: también
/// el recibo, que el sobre y la entrega solo leen como JWS.
#[test]
fn signed_content_that_is_not_its_document_is_rejected_by_its_payload() {
    let forged = Forged::receipt(OWN_NAMES, RECEIPT_TYPE, |receipt| {
        receipt.as_object_mut().unwrap().remove("iss");
    });
    let bytes = forged.revealing(&[3], &[3]);
    assert_rejected(&bytes, Error::Format, "receipt_jws", Some("payload"));
}

/// El perfil no usa caducidad ni audiencia: una entrega o un recibo que las
/// trajera no tiene la forma del documento, y no llega a comprobarse su firma.
#[test]
fn registered_claims_have_no_place_in_a_delivery_or_in_a_receipt() {
    for claim in ["exp", "nbf", "aud"] {
        let forged = Forged::honest();
        let mut delivery = forged.delivery(&[3], &forged.presentation(&[3]));
        delivery[claim] = json!(1);
        let bytes = forged.initial(&delivery);
        assert_rejected(&bytes, Error::Format, "outer_jws", Some("payload"));
        let forged = Forged::receipt(OWN_NAMES, RECEIPT_TYPE, |receipt| {
            receipt[claim] = json!(1);
        });
        let bytes = forged.revealing(&[3], &[3]);
        assert_rejected(&bytes, Error::Format, "receipt_jws", Some("payload"));
    }
}

/// El perfil tampoco usa vínculo de clave: una presentación que trae un JWT
/// detrás de sus revelaciones no tiene la forma de una entrega.
#[test]
fn presentation_with_a_key_binding_is_not_a_delivery() {
    let forged = Forged::honest();
    let bound = format!("{}{}", forged.presentation(&[3]), forged.receipt);
    let bytes = forged.initial(&forged.delivery(&[3], &bound));
    let (result, events) = capture(|| verify_initial(&bytes).map(|_| ()));
    assert_eq!(result, Err(Error::Format));
    let rejected = named(&events, "signature.rejected");
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0]["step"], "outer_jws");
    assert_eq!(rejected[0]["reason"], "payload");
    let unread = named(&events, "document.rejected");
    assert_eq!(unread.len(), 1);
    assert_eq!(unread[0]["kind"], "delivery");
    assert_eq!(unread[0]["reason"], "schema");
}

/// La entrega firmada es de la clase que dice su sobre.
#[test]
fn signed_delivery_of_another_kind_than_its_envelope_is_rejected() {
    let forged = Forged::honest();
    let mut delivery = forged.delivery(&[3], &forged.presentation(&[3]));
    delivery["kind"] = "grant".into();
    delivery["requestId"] = "00000000-0000-4000-8000-000000000002".into();
    let bytes = forged.initial(&delivery);
    assert_rejected(&bytes, Error::Profile, "kind", None);
}

/// Una ampliación de este mismo recibo que declara otra versión de formato,
/// en su sobre y en lo firmado, se rechaza por la versión: su recibo es de
/// la primera. El expediente no cambia.
#[test]
fn grant_of_the_same_receipt_declaring_another_version_is_a_version_error() {
    let forged = Forged::honest();
    let mut case = ViewerCase::open(verify_initial(&forged.revealing(&[3], &[3])).unwrap());
    case.make_request(2, &mut crate::test_support::TestEntropy)
        .unwrap();
    let mut delivery = forged.delivery(&[2], &forged.presentation(&[2]));
    delivery["kind"] = "grant".into();
    delivery["requestId"] = case.request_id(2).unwrap().into();
    // Con la versión del recibo, la ampliación entra: lo que la rechaza
    // después es solo la versión.
    let mut same_version = case.clone();
    assert_eq!(
        same_version.incorporate(&forged.grant(&delivery)),
        Ok(ImportResult::Applied)
    );
    delivery["v"] = 2.into();
    let outer = forged.sign(DELIVERY_TYPE, &delivery);
    let bytes = serde_json::to_vec(&json!({"v": 2, "kind": "grant", "delivery": outer})).unwrap();
    let (result, events) = capture(|| case.incorporate(&bytes));
    assert_eq!(result, Err(Error::Version));
    let rejected = named(&events, "signature.rejected");
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0]["step"], "version");
    assert_eq!(rejected[0]["error_code"], "PROTO_VERSION");
    assert_eq!(revealed(&case), [3]);
    assert_eq!(case.revision(), 1);
}

/// La clase de la entrega se coteja antes de mirar su recibo y sus
/// revelaciones: una entrega de otra clase que su sobre lo es, lleve además
/// el identificador de otro recibo o una revelación fuera de su sitio.
#[test]
fn signed_delivery_of_another_kind_is_rejected_before_its_receipt_is_looked_at() {
    let as_grant = |delivery: &mut Value| {
        delivery["kind"] = "grant".into();
        delivery["requestId"] = "00000000-0000-4000-8000-000000000002".into();
    };
    let forged = Forged::honest();
    let mut delivery = forged.delivery(&[3], &forged.presentation(&[3]));
    delivery["receiptId"] = Sha256Hasher.hash_b64(b"otro recibo").into();
    assert_rejected(
        &forged.initial(&delivery),
        Error::ReceiptConflict,
        "receipt_id",
        None,
    );
    as_grant(&mut delivery);
    assert_rejected(&forged.initial(&delivery), Error::Profile, "kind", None);
    // La posición 2 apunta a una revelación llamada m003.
    let forged = Forged::receipt(["m001", "m003", "m002"], RECEIPT_TYPE, |_| {});
    let mut delivery = forged.delivery(&[2], &forged.presentation(&[2]));
    assert_rejected(
        &forged.initial(&delivery),
        Error::Profile,
        "disclosures",
        None,
    );
    as_grant(&mut delivery);
    assert_rejected(&forged.initial(&delivery), Error::Profile, "kind", None);
}

/// La versión del recibo se coteja antes de resolver sus revelaciones: una
/// entrega de otra versión que su recibo lo es, traiga además una revelación
/// que ese recibo no reconoce.
#[test]
fn receipt_of_another_version_than_its_delivery_is_a_version_error_before_its_disclosures() {
    let forged = Forged::honest();
    let other = Forged::receipt(["m001", "m002", "m001"], RECEIPT_TYPE, |_| {});
    let presentation = format!(
        "{}{}~",
        forged.presentation(&[3]),
        other.disclosures[2].serialized
    );
    let second_version = |delivery: &Value| {
        let mut delivery = delivery.clone();
        delivery["v"] = 2.into();
        let outer = forged.sign(DELIVERY_TYPE, &delivery);
        let envelope = json!({"v": 2, "kind": "initial", "key": forged.key, "delivery": outer});
        serde_json::to_vec(&envelope).unwrap()
    };
    let unknown = forged.delivery(&[3], &presentation);
    assert_rejected(&forged.initial(&unknown), Error::Profile, "sd_jwt", None);
    assert_rejected(&second_version(&unknown), Error::Version, "version", None);
}

/// Una clave con sus dos coordenadas que no es un punto de la curva no
/// verifica nada, y el registro lo dice con un nombre fijo.
#[test]
fn key_that_is_not_a_point_of_the_curve_verifies_nothing() {
    let mut envelope: Value = serde_json::from_slice(INITIAL).unwrap();
    envelope["key"]["x"] = BASE64_URL_SAFE_NO_PAD.encode([0; 32]).into();
    let bytes = serde_json::to_vec(&envelope).unwrap();
    let (result, events) = capture(|| verify_initial(&bytes).map(|_| ()));
    assert_eq!(result, Err(Error::Signature));
    let found = named(&events, "signature.rejected");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["step"], "outer_jws");
    assert_eq!(found[0]["reason"], "signature");
    assert_eq!(found[0]["error_type"], "invalid_key");
    assert_eq!(found[0]["error_code"], "PROTO_SIGNATURE");
}

/// El mismo contenido de una ampliación, con sus campos en otro orden: otra
/// entrega auténtica para la misma petición.
#[derive(Serialize)]
struct Reordered<'a> {
    slots: [u16; 1],
    #[serde(rename = "requestId")]
    request_id: &'a str,
    presentation: &'a str,
    #[serde(rename = "receiptId")]
    receipt_id: &'a str,
    kind: &'a str,
    v: u8,
}

/// Una petición satisfecha deja de esperar: otra ampliación que responda a
/// la misma, aunque sea auténtica y distinta de la primera, no vuelve a
/// entrar.
#[test]
fn second_grant_for_a_satisfied_request_is_not_incorporated() {
    let forged = Forged::honest();
    let mut case = ViewerCase::open(verify_initial(&forged.revealing(&[3], &[3])).unwrap());
    case.make_request(2, &mut crate::test_support::TestEntropy)
        .unwrap();
    let request_id = case.request_id(2).unwrap().to_owned();
    let presentation = forged.presentation(&[2]);
    let mut first = forged.delivery(&[2], &presentation);
    first["kind"] = "grant".into();
    first["requestId"] = request_id.clone().into();
    let again = Reordered {
        slots: [2],
        request_id: &request_id,
        presentation: &presentation,
        receipt_id: case.receipt_id(),
        kind: "grant",
        v: 1,
    };
    let (first, again) = (forged.grant(&first), forged.grant(&again));
    assert_ne!(first, again);
    assert_eq!(case.incorporate(&first), Ok(ImportResult::Applied));
    assert_eq!(revealed(&case), [2, 3]);
    let (result, events) = capture(|| case.incorporate(&again));
    assert_eq!(result, Err(Error::RequestMismatch));
    let rejected = named(&events, "delivery.rejected");
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0]["level"], "WARN");
    assert_eq!(rejected[0]["reason"], "request");
    assert_eq!(rejected[0]["error_code"], Error::RequestMismatch.code());
    assert_eq!(
        rejected[0]["message"],
        "Entrega no incorporada al expediente"
    );
    // Una revisión por la petición y otra por la primera ampliación.
    assert_eq!(case.revision(), 2);
    assert_eq!(revealed(&case), [2, 3]);
}
