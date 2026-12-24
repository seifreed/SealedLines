import {
  checkRevealedSlots,
  linesOf,
  readDisclosures,
  resolvePresentation,
} from "./disclosures.mjs";
import { readDocument } from "./document.mjs";
import { sha256Base64Url, utf8 } from "./encoding.mjs";
import { check } from "./errors.mjs";
import {
  DELIVERY_TYP,
  RECEIPT_TYP,
  declaredVersion,
  verifyJws,
} from "./jws.mjs";
import {
  checkDeclaredSlots,
  checkReceiptProfile,
  positionNames,
  splitPresentation,
} from "./receipt.mjs";

/**
 * @import { Validators } from "./contracts.mjs"
 * @import { JwsProfile, Trust } from "./jws.mjs"
 * @import { Delivery, DeliveryEnvelope, Envelope, FormatVersion, VerifiedDelivery } from "./types.mjs"
 */

/**
 * Lee el sobre del archivo que ocupa un lugar de entrega (inicial o ampliación). Devuelve el sobre
 * que haya, también una petición: su tipo lo comprueba quien conoce la posición del archivo. Si
 * es una entrega de la versión 2 exige, antes de cualquier firma, que el contenido declare esa
 * misma versión: un sobre v2 con una entrega de otra versión no cumple su contrato.
 * @param {Validators} validators
 * @param {Uint8Array} bytes
 * @returns {Envelope} Sobre válido, de cualquier tipo.
 */
export function readEnvelopeForDelivery(validators, bytes) {
  const envelope = readDocument(validators, "envelope", bytes);
  if (envelope.v === 2 && typeof envelope.delivery === "string") {
    const declared = declaredVersion(envelope.delivery);
    check(declared === undefined || declared === 2, "E_SCHEMA");
  }
  return envelope;
}

/**
 * Firma exterior: la entrega, del mismo tipo que su sobre.
 * @param {DeliveryEnvelope} envelope
 * @param {Trust} trust
 * @returns {Promise<Delivery>}
 */
async function verifyOuterSignature(envelope, trust) {
  const outer = await verifyJws(envelope.delivery, {
    ...trust,
    typ: DELIVERY_TYP,
    kind: "delivery",
    signatureCode: "E_OUTER_SIGNATURE",
    version: envelope.v,
  });
  check(outer.kind === envelope.kind, "E_KIND");
  return outer;
}

/**
 * Lo que se exige a la firma interior, la del recibo.
 * @param {Trust} trust
 * @param {FormatVersion} version
 * @returns {JwsProfile<"receipt">}
 */
const receiptProfile = (trust, version) => ({
  ...trust,
  typ: RECEIPT_TYP,
  kind: "receipt",
  signatureCode: "E_RECEIPT_SIGNATURE",
  version,
});

/**
 * Comprueba una entrega completa, en este orden: firma exterior, firma interior, referencia
 * del recibo, perfil, posiciones declaradas, revelaciones, SD-JWT y posiciones reveladas.
 * @param {DeliveryEnvelope} envelope
 * @param {Trust} trust Clave del sobre inicial de la cadena y contratos.
 * @returns {Promise<VerifiedDelivery>}
 */
export async function verifyDelivery(envelope, trust) {
  const version = envelope.v;
  const outer = await verifyOuterSignature(envelope, trust);
  const { receipt, disclosures } = splitPresentation(outer.presentation);
  const profile = receiptProfile(trust, version);
  const claims = await verifyJws(receipt, profile);
  const receiptId = await sha256Base64Url(utf8(receipt));
  check(receiptId === outer.receiptId, "E_RECEIPT_ID");
  const names = positionNames(claims.n);
  checkReceiptProfile(claims, names);
  checkDeclaredSlots(outer.slots, claims.n);
  const disclosed = readDisclosures(disclosures, trust.validators);
  const payload = await resolvePresentation(outer.presentation, profile);
  const lines = linesOf(names, payload, disclosed);
  checkRevealedSlots(lines, disclosed, outer.slots);
  return { receiptId, receipt, lines, outer, version };
}
