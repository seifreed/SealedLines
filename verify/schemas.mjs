// Adaptador de Node de los contratos: lee `schemas/` y los compila con Ajv al primer uso.
import { readFileSync } from "node:fs";
import Ajv from "ajv/dist/2020.js";
import { SCHEMAS } from "./contracts.mjs";
import { VerifyError } from "./errors.mjs";

/** @import { SchemaName, Validate, Validators } from "./contracts.mjs" */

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
    const loaded = /** @type {Record<SchemaName, Validate>} */ ({});
    for (const name of SCHEMAS) loaded[name] = ajv.compile(readSchema(name));
    return (validators = loaded);
  } catch (error) {
    throw new VerifyError("E_SCHEMAS_UNAVAILABLE", { cause: error });
  }
}
