import {
  checkRevealedSlots,
  linesOf,
  readDisclosures,
  resolvePresentation,
} from "./disclosures.mjs";
import { document } from "./document.mjs";
import { sha256Base64Url } from "./encoding.mjs";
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
 * @import { JwsProfile, VerificationKey } from "./jws.mjs"
 * @import { Delivery, DeliveryEnvelope, Envelope, FormatVersion, Receipt, VerifiedDelivery } from "./types.mjs"
 */

/**
 * Lee un sobre de entrega. En la versión 2 exige, antes de cualquier firma, que el contenido
 * declare esa misma versión: un sobre v2 con una entrega de otra versión no cumple su contrato.
 * @param {Uint8Array} bytes
 * @returns {Envelope} Sobre válido; su tipo lo comprueba quien conoce la posición del archivo.
 */
export function readDeliveryEnvelope(bytes) {
  const envelope = document("envelope", bytes);
  if (envelope.v === 2 && typeof envelope.delivery === "string") {
    const declared = declaredVersion(envelope.delivery);
    check(declared === undefined || declared === 2, "E_SCHEMA");
  }
  return envelope;
}

/**
 * Firma exterior: la entrega, del mismo tipo que su sobre.
 * @param {DeliveryEnvelope} envelope
 * @param {VerificationKey} key
 * @returns {Promise<Delivery>}
 */
async function verifyOuterSignature(envelope, key) {
  const outer = await verifyJws(envelope.delivery, {
    key,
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
 * @param {VerificationKey} key
 * @param {FormatVersion} version
 * @returns {JwsProfile}
 */
const receiptProfile = (key, version) => ({
  key,
  typ: RECEIPT_TYP,
  kind: "receipt",
  signatureCode: "E_RECEIPT_SIGNATURE",
  version,
});

/**
 * Comprueba una entrega completa, en este orden: firma exterior, firma interior, referencia
 * del recibo, perfil, posiciones declaradas, revelaciones, SD-JWT y posiciones reveladas.
 * @param {DeliveryEnvelope} envelope
 * @param {VerificationKey} key Clave del sobre inicial de la cadena.
 * @returns {Promise<VerifiedDelivery>}
 */
export async function verifyDelivery(envelope, key) {
  const version = envelope.v;
  const outer = await verifyOuterSignature(envelope, key);
  const { receipt, disclosures } = splitPresentation(outer.presentation);
  const profile = receiptProfile(key, version);
  /** @type {Receipt} */
  const claims = await verifyJws(receipt, profile);
  const receiptId = sha256Base64Url(Buffer.from(receipt, "ascii"));
  check(receiptId === outer.receiptId, "E_RECEIPT_ID");
  const names = positionNames(claims.n);
  checkReceiptProfile(claims, names);
  checkDeclaredSlots(outer.slots, claims.n);
  const disclosed = readDisclosures(disclosures);
  const payload = await resolvePresentation(outer.presentation, profile);
  const lines = linesOf(names, payload, disclosed);
  checkRevealedSlots(lines, disclosed, outer.slots);
  return { receiptId, receipt, lines, outer, version };
}
