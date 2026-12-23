import { importJWK } from "jose";
import { readDeliveryEnvelope, verifyDelivery } from "./delivery.mjs";
import { document } from "./document.mjs";
import { decodeBase64Url } from "./encoding.mjs";
import { VerifyError, check, inFile, inFileAsync, wrap } from "./errors.mjs";
import { COORDINATE_BASE64URL, COORDINATE_BYTES } from "./limits.mjs";
import { loadValidators } from "./schemas.mjs";

/**
 * @import { VerificationKey } from "./jws.mjs"
 * @import { ChainResult, Delivery, Envelope, Line, PublicJwk, RequestEnvelope, VerifiedDelivery } from "./types.mjs"
 */

// API pública del módulo: `verifyChain` y lo necesario para leer documentos y tratar sus errores.
export { document } from "./document.mjs";
export { CODES, VerifyError } from "./errors.mjs";
export { MAX_FILE } from "./limits.mjs";

const COORDINATES = /** @type {const} */ (["x", "y"]);

/**
 * Importa la clave del sobre inicial tras exigir coordenadas canónicas de un punto P-256.
 * @param {PublicJwk} jwk
 * @returns {Promise<VerificationKey>}
 */
async function importKey(jwk) {
  for (const coordinate of COORDINATES) {
    const bytes = decodeBase64Url(
      jwk[coordinate],
      COORDINATE_BASE64URL,
      "E_KEY",
    );
    check(bytes.length === COORDINATE_BYTES, "E_KEY");
  }
  try {
    return await importJWK(jwk, "ES256");
  } catch (error) {
    throw new VerifyError("E_KEY", { cause: error });
  }
}

/**
 * Comprueba el archivo inicial y obtiene la clave con la que se verifica el resto de la cadena.
 * @param {Uint8Array} initialBytes
 * @returns {Promise<{ key: VerificationKey, first: VerifiedDelivery }>}
 */
async function verifyInitial(initialBytes) {
  const initial = readDeliveryEnvelope(initialBytes);
  check(initial.kind === "initial", "E_KIND");
  const key = await importKey(initial.key);
  return { key, first: await verifyDelivery(initial, key) };
}

/**
 * @param {Envelope} envelope
 * @returns {RequestEnvelope}
 */
function asRequest(envelope) {
  check(envelope.kind === "request", "E_KIND");
  return envelope;
}

/**
 * Comprueba la ampliación y que transporta, literalmente, el mismo recibo que la entrega inicial.
 * @param {Envelope} grant
 * @param {VerifiedDelivery} first
 * @param {VerificationKey} key
 * @returns {Promise<VerifiedDelivery>}
 */
async function verifyGrant(grant, first, key) {
  check(grant.kind === "grant", "E_KIND");
  const second = await verifyDelivery(grant, key);
  check(
    second.receipt === first.receipt && second.receiptId === first.receiptId,
    "E_CHAIN",
  );
  return second;
}

/**
 * La ampliación responde a esa petición: mismo identificador y solo la posición solicitada.
 * @param {Delivery} outer Entrega firmada de la ampliación.
 * @param {RequestEnvelope} request
 */
function checkAnswersRequest(outer, request) {
  check(
    outer.requestId === request.requestId &&
      outer.slots.length === 1 &&
      outer.slots[0] === request.slot,
    "E_REQUEST_MISMATCH",
  );
}

/**
 * Coteja un par petición/ampliación con la entrega inicial. Cada fallo se atribuye a su archivo
 * (2 petición, 3 ampliación) y el orden de las comprobaciones decide cuál se comunica.
 * @param {VerifiedDelivery} first
 * @param {VerificationKey} key
 * @param {Uint8Array} requestBytes
 * @param {Uint8Array} grantBytes
 * @returns {Promise<Line[]>} Líneas de la entrega inicial con lo que revela la ampliación.
 */
async function verifyExtension(first, key, requestBytes, grantBytes) {
  const envelope = inFile(2, () => document("envelope", requestBytes));
  const grant = inFile(3, () => readDeliveryEnvelope(grantBytes));
  const request = inFile(2, () => asRequest(envelope));
  const second = await inFileAsync(3, () => verifyGrant(grant, first, key));
  inFile(2, () => check(request.receiptId === first.receiptId, "E_CHAIN"));
  inFile(3, () => checkAnswersRequest(second.outer, request));
  inFile(2, () =>
    check(first.lines[request.slot - 1]?.kind === "private", "E_POSITION"),
  );
  return first.lines.map((line, i) => {
    const extended = second.lines[i];
    return extended?.kind === "revealed" ? extended : line;
  });
}

/**
 * Verifica una entrega inicial y, opcionalmente, un par petición/ampliación sobre ella.
 *
 * Auditor sin persistencia: coteja un par explícito petición/respuesta; no lo convierte en
 * petición local del visor. En el formato 2 el número de posiciones es un cubo fijo y una
 * posición privada puede ser relleno sin mensaje: `lines` no dice cuántos mensajes tiene el tramo.
 * @param {Uint8Array} initialBytes Archivo inicial.
 * @param {Uint8Array | null} [requestBytes] Petición; exige también `grantBytes`.
 * @param {Uint8Array | null} [grantBytes] Ampliación; exige también `requestBytes`.
 * @param {string | null} [expectedReceipt] Referencia del recibo recibida por otro canal.
 * @returns {Promise<ChainResult>}
 * @throws {VerifyError} `code` es uno de `CODES` y `file` (1..3) indica el archivo, si procede.
 */
export async function verifyChain(
  initialBytes,
  requestBytes = null,
  grantBytes = null,
  expectedReceipt = null,
) {
  try {
    loadValidators();
    const { key, first } = await inFileAsync(1, () =>
      verifyInitial(initialBytes),
    );
    if (expectedReceipt !== null)
      inFile(1, () =>
        check(first.receiptId === expectedReceipt, "E_RECEIPT_MISMATCH"),
      );
    let lines = first.lines;
    if (requestBytes !== null || grantBytes !== null) {
      check(requestBytes !== null && grantBytes !== null, "E_USAGE");
      lines = await verifyExtension(first, key, requestBytes, grantBytes);
    }
    return {
      format: first.version,
      receipt_id: first.receiptId,
      comparison:
        expectedReceipt === null ? "pendiente" : "identificador coincidente",
      lines,
    };
  } catch (error) {
    throw wrap("E_INTERNAL", error);
  }
}
