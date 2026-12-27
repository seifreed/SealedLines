// Núcleo del verificador: comprueba una cadena inicial/petición/ampliación. No depende de Node
// ni del navegador; los contratos compilados los inyecta el adaptador de cada entorno.
import { importJWK } from "jose";
import { readEnvelopeForDelivery, verifyDelivery } from "./delivery.mjs";
import { readDocument } from "./document.mjs";
import { decodeBase64Url } from "./encoding.mjs";
import { VerifyError, check, inFile, inFileAsync } from "./errors.mjs";

/**
 * @import { Validators } from "./contracts.mjs"
 * @import { DocumentName, ReadOptions } from "./document.mjs"
 * @import { Trust, VerificationKey } from "./jws.mjs"
 * @import { ChainResult, Comparison, Delivery, Documents, Envelope, Line, PublicJwk, RequestEnvelope, VerifiedDelivery } from "./types.mjs"
 */

/**
 * Archivos de una comprobación y referencia con la que cotejar el recibo.
 * @typedef {object} ChainInput
 * @property {Uint8Array} initialBytes
 * @property {Uint8Array | null} requestBytes
 * @property {Uint8Array | null} grantBytes
 * @property {string | null} expectedReceipt
 */

const COORDINATES = /** @type {const} */ (["x", "y"]);

/**
 * Importa la clave del sobre inicial tras exigir coordenadas canónicas de un punto P-256.
 * @param {PublicJwk} jwk
 * @returns {Promise<VerificationKey>}
 */
async function importKey(jwk) {
  // Que las coordenadas sean un punto de la curva lo decide la biblioteca; que estén escritas
  // en su forma canónica, que ella no mira, se exige aquí.
  for (const coordinate of COORDINATES)
    decodeBase64Url(jwk[coordinate], "E_KEY");
  try {
    return await importJWK(jwk, "ES256");
  } catch (error) {
    throw new VerifyError("E_KEY", { cause: error });
  }
}

/**
 * Comprueba el archivo inicial y obtiene la clave con la que se verifica el resto de la cadena.
 * @param {Validators} validators
 * @param {Uint8Array} initialBytes
 * @returns {Promise<{ trust: Trust, first: VerifiedDelivery }>}
 */
async function verifyInitial(validators, initialBytes) {
  const initial = readEnvelopeForDelivery(validators, initialBytes);
  check(initial.kind === "initial", "E_KIND");
  const trust = { key: await importKey(initial.key), validators };
  return { trust, first: await verifyDelivery(initial, trust) };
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
 * Con el mismo recibo la referencia también coincide: `verifyDelivery` ya ha exigido en las dos
 * entregas que sea el resumen del recibo que llevan.
 * @param {Envelope} grant
 * @param {VerifiedDelivery} first
 * @param {Trust} trust
 * @returns {Promise<VerifiedDelivery>}
 */
async function verifyGrant(grant, first, trust) {
  check(grant.kind === "grant", "E_KIND");
  const second = await verifyDelivery(grant, trust);
  check(second.receipt === first.receipt, "E_CHAIN");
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
 * @param {Trust} trust
 * @param {VerifiedDelivery} first
 * @param {Uint8Array} requestBytes
 * @param {Uint8Array} grantBytes
 * @returns {Promise<Line[]>} Líneas de la entrega inicial con lo que revela la ampliación.
 */
async function verifyExtension(trust, first, requestBytes, grantBytes) {
  const { validators } = trust;
  const envelope = inFile(2, () =>
    readDocument(validators, "envelope", requestBytes),
  );
  const grant = inFile(3, () =>
    readEnvelopeForDelivery(validators, grantBytes),
  );
  const request = inFile(2, () => asRequest(envelope));
  const second = await inFileAsync(3, () => verifyGrant(grant, first, trust));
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
 * Coteja la referencia del recibo con la recibida por otro canal, si se aportó. Se compara sin los
 * blancos que la rodean, que suele traer al copiarla; es la misma regla para todos los entornos.
 * @param {string} receiptId Referencia del recibo comprobado.
 * @param {string | null} expected Referencia recibida por otro canal.
 * @returns {Comparison}
 */
function compare(receiptId, expected) {
  if (expected === null) return "pending";
  check(receiptId === expected.trim(), "E_RECEIPT_MISMATCH");
  return "matched";
}

/**
 * Comprueba la cadena con unos contratos dados.
 * @param {Validators} validators
 * @param {ChainInput} input
 * @returns {Promise<ChainResult>}
 */
async function verifyWith(validators, input) {
  const { initialBytes, requestBytes, grantBytes, expectedReceipt } = input;
  const { trust, first } = await inFileAsync(1, () =>
    verifyInitial(validators, initialBytes),
  );
  const comparison = inFile(1, () => compare(first.receiptId, expectedReceipt));
  let lines = first.lines;
  if (requestBytes !== null || grantBytes !== null) {
    check(requestBytes !== null && grantBytes !== null, "E_USAGE");
    lines = await verifyExtension(trust, first, requestBytes, grantBytes);
  }
  return {
    format: first.version,
    receipt_id: first.receiptId,
    comparison,
    lines,
  };
}

/**
 * Verificador sobre unos contratos ya compilados. Cada entorno aporta los suyos: Node los compila
 * de `schemas/` (`schemas.mjs`) y la página los trae generados al construirse.
 * @param {Validators} validators
 */
export function createVerifier(validators) {
  return {
    /**
     * Verifica una entrega inicial y, opcionalmente, un par petición/ampliación sobre ella.
     *
     * Auditor sin persistencia: coteja un par explícito petición/respuesta; no lo convierte en
     * petición local del visor. En el formato 2 el número de posiciones es un cubo fijo y una
     * posición privada puede ser relleno sin mensaje: `lines` no dice cuántos mensajes tiene el tramo.
     * @param {Uint8Array} initialBytes Archivo inicial.
     * @param {Uint8Array | null} [requestBytes] Petición; exige también `grantBytes`.
     * @param {Uint8Array | null} [grantBytes] Ampliación; exige también `requestBytes`.
     * @param {string | null} [expectedReceipt] Referencia del recibo recibida por otro canal; se
     *   coteja sin los blancos que la rodean.
     * @returns {Promise<ChainResult>}
     * @throws {VerifyError} `code` es uno de `CODES` y `file` (1..3) indica el archivo, si procede.
     *   Cada paso se ejecuta atribuido a su archivo, y ahí un fallo inesperado pasa a ser
     *   `E_INTERNAL`: ninguno sale sin código.
     */
    verifyChain: (
      initialBytes,
      requestBytes = null,
      grantBytes = null,
      expectedReceipt = null,
    ) =>
      verifyWith(validators, {
        initialBytes,
        requestBytes,
        grantBytes,
        expectedReceipt,
      }),
    /**
     * Lee un documento con esos contratos: tamaño, codificación, JSON estricto y contrato, en
     * ese orden; el tope propio de una petición se comprueba después del contrato.
     * @template {DocumentName} N
     * @param {N} name
     * @param {Uint8Array} bytes
     * @param {ReadOptions} [options]
     * @returns {Documents[N]}
     * @throws {VerifyError} `E_SIZE`, `E_ENCODING`, `E_JSON` o `E_SCHEMA`.
     */
    readDocument: (name, bytes, options) =>
      readDocument(validators, name, bytes, options),
  };
}
