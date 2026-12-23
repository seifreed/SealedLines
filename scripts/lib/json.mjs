/**
 * Texto de un documento JSON tal como lo escriben los scripts en `artifacts/`: sangría de dos
 * espacios y salto de línea final.
 * @param {unknown} value Valor serializable.
 * @returns {string} Documento listo para escribirse.
 */
export const formatJson = (value) => JSON.stringify(value, null, 2) + "\n";

/**
 * Lee un documento JSON sin dar por supuesta su forma. Si el texto no es JSON, el error nombra
 * el documento y no vuelca su contenido ni ninguna ruta.
 * @param {string} text Texto del documento.
 * @param {string} name Nombre con el que se cita en el error (p. ej. `package-lock.json`).
 * @returns {unknown} Valor leído; quien llama comprueba su forma.
 */
export function parseJson(text, name) {
  try {
    /** @type {unknown} */
    const value = JSON.parse(text);
    return value;
  } catch {
    throw new Error(`${name}: JSON no válido`);
  }
}

/**
 * @param {unknown} value
 * @returns {value is Record<string, unknown>} Si es un objeto con claves (ni `null` ni lista).
 */
export const isRecord = (value) =>
  typeof value === "object" && value !== null && !Array.isArray(value);

/**
 * Sigue unas claves en un dato sin tipo; el camino se corta en cuanto algo no es un objeto.
 * @param {unknown} value Dato de partida.
 * @param {...string} path Claves, en orden.
 * @returns {unknown} Lo que hay al final del camino, o `undefined` si no se llega.
 */
export function field(value, ...path) {
  let current = value;
  for (const key of path) {
    if (!isRecord(current)) return undefined;
    current = current[key];
  }
  return current;
}

/**
 * @param {unknown} value Documento leído.
 * @param {string} name Nombre con el que se cita en el error.
 * @returns {Record<string, unknown>} El mismo documento, ya comprobado como objeto.
 */
export function requireRecord(value, name) {
  if (!isRecord(value)) throw new Error(`${name}: no es un objeto`);
  return value;
}

/**
 * Exige que un documento leído tenga las listas indicadas; así un documento con otra forma
 * falla nombrando lo que falta en lugar de romper más adelante.
 * @param {unknown} value Documento leído.
 * @param {string} name Nombre con el que se cita en el error.
 * @param {string[][]} lists Camino de cada lista obligatoria.
 * @returns {Record<string, unknown>} El mismo documento, ya comprobado como objeto.
 */
export function requireLists(value, name, lists) {
  const record = requireRecord(value, name);
  for (const path of lists) {
    if (!Array.isArray(field(record, ...path)))
      throw new Error(`${name}: falta la lista «${path.join(".")}»`);
  }
  return record;
}
