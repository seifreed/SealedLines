import { base64url, compactVerify } from "jose";
import { readDocument } from "./document.mjs";
import { decodeBase64Url, sameBytes } from "./encoding.mjs";
import { VerifyError, check, regroup } from "./errors.mjs";
import {
  MAX_FILE,
  MAX_HEADER_BASE64URL,
  MAX_HEADER_BYTES,
  SIGNATURE_BASE64URL,
  SIGNATURE_BYTES,
} from "./limits.mjs";

/**
 * @import { importJWK } from "jose"
 * @import { Validators } from "./contracts.mjs"
 * @import { ErrorCode } from "./errors.mjs"
 * @import { Documents, FormatVersion, ProtectedHeader } from "./types.mjs"
 */

/**
 * Clave pública importada con la que se verifican las firmas de la cadena.
 * @typedef {Awaited<ReturnType<typeof importJWK>>} VerificationKey
 */

/**
 * Con qué se comprueba una cadena: la clave de su sobre inicial y los contratos.
 * @typedef {object} Trust
 * @property {VerificationKey} key Clave que debe verificar todas las firmas.
 * @property {Validators} validators Contratos de los documentos que se leen.
 */

/**
 * Clase de contenido que viaja firmado en una JWS.
 * @typedef {"delivery" | "receipt"} SignedKind
 */

/**
 * Lo que se exige a una JWS compacta.
 * @template {SignedKind} [K=SignedKind]
 * @typedef {object} JwsProfile
 * @property {VerificationKey} key Clave que debe verificar la firma.
 * @property {Validators} validators Contratos de la cabecera y del contenido.
 * @property {string} typ Tipo que debe declarar la cabecera protegida.
 * @property {K} kind Contrato del contenido firmado.
 * @property {ErrorCode} signatureCode Código de la JWS malformada, el tipo inesperado y la firma inválida.
 * @property {FormatVersion} version Versión del sobre, que elige el contrato del contenido.
 */

const ALGORITHMS = ["ES256"];
/** Caracteres base64 que codifican un grupo completo de tres bytes. */
const BASE64_GROUP = 4;
const TOLERANT_UTF8 = new TextDecoder("utf-8", { ignoreBOM: true });
export const DELIVERY_TYP = "sealedlines-delivery+jwt";
export const RECEIPT_TYP = "sealedlines+sd-jwt";

/**
 * Cabecera protegida: cualquier fallo al leerla es un fallo de la firma.
 * @param {string} encoded
 * @param {JwsProfile} profile
 * @returns {ProtectedHeader}
 */
function protectedHeader(encoded, { validators, signatureCode }) {
  try {
    return readDocument(
      validators,
      "header",
      decodeBase64Url(encoded, MAX_HEADER_BASE64URL, signatureCode),
      { limit: MAX_HEADER_BYTES },
    );
  } catch (error) {
    throw regroup(signatureCode, error);
  }
}

/**
 * Verifica la firma con la biblioteca y exige que el contenido verificado sea el leído.
 * @param {string} compact
 * @param {Uint8Array} payload
 * @param {JwsProfile} profile
 */
async function checkSignature(compact, payload, { key, signatureCode }) {
  let result;
  try {
    result = await compactVerify(compact, key, { algorithms: ALGORITHMS });
  } catch (error) {
    throw new VerifyError(signatureCode, { cause: error });
  }
  check(sameBytes(result.payload, payload), signatureCode);
}

/**
 * Verifica una JWS compacta y devuelve su contenido. `signatureCode` cubre la JWS malformada,
 * el tipo inesperado y la firma inválida; el contenido firmado que no cumple su esquema se
 * comunica como `E_PROFILE`.
 * @template {SignedKind} K
 * @param {unknown} compact
 * @param {JwsProfile<K>} profile
 * @returns {Promise<Documents[K]>} Contenido que cumple el contrato de `profile.kind`.
 */
export async function verifyJws(compact, profile) {
  const { validators, typ, kind, signatureCode, version } = profile;
  check(typeof compact === "string", signatureCode);
  const [encodedHeader, encodedPayload, encodedSignature, ...rest] =
    compact.split(".");
  check(
    encodedHeader !== undefined &&
      encodedPayload !== undefined &&
      encodedSignature !== undefined &&
      rest.length === 0,
    signatureCode,
  );
  check(protectedHeader(encodedHeader, profile).typ === typ, signatureCode);
  const payload = decodeBase64Url(encodedPayload, MAX_FILE, signatureCode);
  const signature = decodeBase64Url(
    encodedSignature,
    SIGNATURE_BASE64URL,
    signatureCode,
  );
  check(signature.length === SIGNATURE_BYTES, signatureCode);
  await checkSignature(compact, payload, profile);
  try {
    return readDocument(validators, kind, payload, { version });
  } catch (error) {
    throw regroup("E_PROFILE", error);
  }
}

/**
 * Versión que declara el contenido de una JWS, sin verificarla. Solo sirve para comprobar que
 * coincide con la del sobre; si no se puede leer, lo comunica después el paso de la firma.
 * @param {string} compact
 * @returns {unknown}
 */
export function declaredVersion(compact) {
  const encodedPayload = compact.split(".")[1];
  if (encodedPayload === undefined) return undefined;
  try {
    // Lectura tolerante, como la que hacía `Buffer`: un carácter suelto al final no aporta
    // bytes y la marca BOM no se retira. Lo que no sea canónico lo rechaza el paso de la firma.
    const loose = encodedPayload.length % BASE64_GROUP === 1;
    const payload = base64url.decode(
      loose ? encodedPayload.slice(0, -1) : encodedPayload,
    );
    return JSON.parse(TOLERANT_UTF8.decode(payload))?.v;
  } catch {
    return undefined;
  }
}
