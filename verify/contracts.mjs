// Contratos de `schemas/` que usa el verificador. El núcleo solo conoce sus nombres y la forma de
// un validador: quién los compila (Node al arrancar, la página al construirse) queda fuera.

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
/**
 * Decide si un valor cumple un contrato.
 * @typedef {(value: unknown) => boolean} Validate
 */
/**
 * Un validador por contrato. Lo aporta el adaptador de cada entorno.
 * @typedef {Readonly<Record<SchemaName, Validate>>} Validators
 */
