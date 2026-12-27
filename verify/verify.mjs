// Entrada como biblioteca en Node: el núcleo de `chain.mjs` con los contratos de `schemas/`.
import { createVerifier } from "./chain.mjs";
import { loadValidators } from "./schemas.mjs";

/**
 * @import { DocumentName, ReadOptions } from "./document.mjs"
 * @import { ChainResult, Documents } from "./types.mjs"
 */

export { CODES, VerifyError, isVerdict } from "./errors.mjs";
export { MAX_FILE } from "./limits.mjs";

/** El núcleo con los contratos de `schemas/`, que se compilan al primer uso. */
const verifier = () => createVerifier(loadValidators());

/**
 * Verifica una entrega inicial y, opcionalmente, un par petición/ampliación sobre ella. Es el
 * `verifyChain` de `createVerifier` (`chain.mjs`), con los contratos cargados de `schemas/`.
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
  return verifier().verifyChain(
    initialBytes,
    requestBytes,
    grantBytes,
    expectedReceipt,
  );
}

/**
 * Lee un documento: tamaño, codificación, JSON estricto y contrato, en ese orden. El tope propio
 * de una petición (4096 bytes) va después del contrato, que es quien dice que el sobre lo es: una
 * petición que no lo cumple se comunica como `E_SCHEMA` aunque además pase de ese tope.
 * @template {DocumentName} N
 * @param {N} name
 * @param {Uint8Array} bytes
 * @param {ReadOptions} [options]
 * @returns {Documents[N]} Valor que cumple el contrato de `name`.
 * @throws {VerifyError} `E_SIZE`, `E_ENCODING`, `E_JSON`, `E_SCHEMA` o `E_SCHEMAS_UNAVAILABLE`.
 */
export const readDocument = (name, bytes, options) =>
  verifier().readDocument(name, bytes, options);
