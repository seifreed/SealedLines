import { compactVerify } from "jose";
import { parseDocument, readDocument } from "./document.mjs";
import { canonicalBytes, decodeBase64Url } from "./encoding.mjs";
import { VerifyError, check, regroup } from "./errors.mjs";
import { isRecord } from "./guards.mjs";
import { MAX_FILE, MAX_HEADER_BYTES } from "./limits.mjs";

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
 * @property {ErrorCode} signatureCode Código de la JWS malformada, el tipo inesperado, la parte
 *   que no es base64url canónico y la firma inválida.
 * @property {FormatVersion} version Versión del sobre, que elige el contrato del contenido.
 */

const ALGORITHMS = ["ES256"];
/** Lo que se lee de un contenido que no es base64url canónico: nada, que no es un documento. */
const NO_CONTENT = new Uint8Array();
export const DELIVERY_TYP = "sealedlines-delivery+jwt";
export const RECEIPT_TYP = "sealedlines+sd-jwt";

/**
 * Cabecera protegida: cualquier fallo al leerla es un fallo de la firma.
 * @param {string | undefined} encoded
 * @param {JwsProfile} profile
 * @returns {ProtectedHeader}
 */
function protectedHeader(encoded, { validators, signatureCode }) {
  const bytes = decodeBase64Url(encoded, signatureCode);
  try {
    return readDocument(validators, "header", bytes, {
      limit: MAX_HEADER_BYTES,
    });
  } catch (error) {
    throw regroup(signatureCode, error);
  }
}

/**
 * Hace que la biblioteca verifique la firma y devuelve el contenido que ha verificado: lo que
 * se lee después es eso mismo, no otra descodificación del texto.
 * @param {string} compact
 * @param {JwsProfile} profile
 * @returns {Promise<Uint8Array>}
 */
async function verifiedPayload(compact, { key, signatureCode }) {
  try {
    const { payload } = await compactVerify(compact, key, {
      algorithms: ALGORITHMS,
    });
    return payload;
  } catch (error) {
    throw new VerifyError(signatureCode, { cause: error });
  }
}

/**
 * Verifica una JWS compacta y devuelve su contenido. `signatureCode` cubre la JWS malformada,
 * el tipo inesperado, la parte que no es base64url canónico y la firma inválida; el contenido
 * firmado que no cumple su esquema se comunica como `E_PROFILE`. Que las partes sean tres y que
 * la firma tenga su tamaño lo decide la biblioteca al verificar.
 * @template {SignedKind} K
 * @param {string} compact
 * @param {JwsProfile<K>} profile
 * @returns {Promise<Documents[K]>} Contenido que cumple el contrato de `profile.kind`.
 */
export async function verifyJws(compact, profile) {
  const { validators, typ, kind, signatureCode, version } = profile;
  const [encodedHeader, encodedPayload, encodedSignature] = compact.split(".");
  check(protectedHeader(encodedHeader, profile).typ === typ, signatureCode);
  // La biblioteca verificaría también un contenido o una firma en base64url no canónico.
  decodeBase64Url(encodedPayload, signatureCode);
  decodeBase64Url(encodedSignature, signatureCode);
  const payload = await verifiedPayload(compact, profile);
  try {
    return readDocument(validators, kind, payload, { version });
  } catch (error) {
    throw regroup("E_PROFILE", error);
  }
}

/**
 * Versión que declara el contenido de una JWS, sin verificarla. Solo sirve para comprobar que
 * coincide con la del sobre. El contenido se lee con las mismas reglas que cualquier documento
 * (base64url canónico, tope de un archivo, UTF-8 sin marca BOM y JSON estricto); si no las
 * cumple no declara nada, y lo rechaza después el paso de la firma con su propio código.
 * @param {string} compact
 * @returns {unknown} `undefined` si el contenido no se puede leer o no es un objeto.
 */
export function declaredVersion(compact) {
  const [, encodedPayload] = compact.split(".");
  let value;
  try {
    value = parseDocument(
      canonicalBytes(encodedPayload) ?? NO_CONTENT,
      MAX_FILE,
    );
  } catch {
    // No es un documento: no declara nada.
  }
  return isRecord(value) ? value.v : undefined;
}
