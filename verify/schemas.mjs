import { readFileSync } from "node:fs";
import Ajv from "ajv/dist/2020.js";
import { VerifyError } from "./errors.mjs";

/** @import { ValidateFunction } from "ajv/dist/2020.js" */

// Los cinco contratos v1 y los tres que cambian en la versión 2. Cabecera y revelación son comunes.
export const SCHEMAS = /** @type {const} */ ([
  "envelope",
  "header",
  "delivery",
  "receipt",
  "disclosure",
  "envelope-v2",
  "delivery-v2",
  "receipt-v2",
]);

/**
 * Nombre de un contrato de `schemas/`.
 * @typedef {(typeof SCHEMAS)[number]} SchemaName
 */
/** @typedef {Record<SchemaName, ValidateFunction>} Validators */

/** @type {Validators | null} */
let validators = null;

/**
 * @param {SchemaName} name
 * @returns {object}
 */
const readSchema = (name) =>
  JSON.parse(
    readFileSync(
      new URL(`../schemas/${name}.schema.json`, import.meta.url),
      "utf8",
    ),
  );

/**
 * Validadores compilados de los contratos. La carga es perezosa: un `schemas/` ausente o
 * dañado se comunica con su código, no al importar el módulo.
 * @returns {Validators}
 */
export function loadValidators() {
  if (validators) return validators;
  try {
    const ajv = new Ajv({ strict: true });
    const loaded = /** @type {Validators} */ ({});
    for (const name of SCHEMAS) loaded[name] = ajv.compile(readSchema(name));
    return (validators = loaded);
  } catch (error) {
    throw new VerifyError("E_SCHEMAS_UNAVAILABLE", { cause: error });
  }
}
