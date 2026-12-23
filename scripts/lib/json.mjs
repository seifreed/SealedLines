/**
 * Texto de un documento JSON tal como lo escriben los scripts en `artifacts/`: sangría de dos
 * espacios y salto de línea final.
 * @param {unknown} value Valor serializable.
 * @returns {string} Documento listo para escribirse.
 */
export const formatJson = (value) => JSON.stringify(value, null, 2) + "\n";
