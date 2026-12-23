// Códigos estables de diagnóstico. Cada comprobación recibe el suyo en el punto de llamada;
// ninguno se deriva de los datos leídos. La tabla comentada está en verify/README.md.
export const CODES = Object.freeze(
  /** @type {const} */ ([
    "E_USAGE",
    "E_READ",
    "E_SIZE",
    "E_ENCODING",
    "E_JSON",
    "E_SCHEMA",
    "E_KIND",
    "E_KEY",
    "E_OUTER_SIGNATURE",
    "E_RECEIPT_SIGNATURE",
    "E_PROFILE",
    "E_RECEIPT_ID",
    "E_SD_JWT",
    "E_DISCLOSURE",
    "E_POSITION",
    "E_CHAIN",
    "E_REQUEST_MISMATCH",
    "E_RECEIPT_MISMATCH",
    "E_SCHEMAS_UNAVAILABLE",
    "E_DEPENDENCIES",
    "E_INTERNAL",
  ]),
);

/**
 * Código estable de diagnóstico.
 * @typedef {(typeof CODES)[number]} ErrorCode
 */
/**
 * Posición del archivo responsable en la llamada: 1 inicial, 2 petición, 3 ampliación.
 * @typedef {1 | 2 | 3} FileIndex
 */

const MESSAGE = "Formato o contexto no válido";

/**
 * Único error que comunica el verificador. El mensaje es constante: los errores de bibliotecas
 * quedan solo en `cause` y nunca se imprimen, porque pueden incluir valores de los archivos o rutas.
 */
export class VerifyError extends Error {
  /**
   * @param {ErrorCode} code Uno de `CODES`; cualquier otro valor lanza `TypeError`.
   * @param {ErrorOptions} [options] Admite `cause` con el error original.
   */
  constructor(code, options) {
    if (!CODES.includes(code)) throw new TypeError("Código desconocido");
    super(MESSAGE, options);
    this.name = "VerifyError";
    /** @type {ErrorCode} */
    this.code = code;
    /** @type {FileIndex | null} */
    this.file = null;
  }
}

/**
 * Exige una condición o rechaza con el código de la comprobación.
 * @param {unknown} condition
 * @param {ErrorCode} code
 * @returns {asserts condition}
 */
export function check(condition, code) {
  if (!condition) throw new VerifyError(code);
}

/**
 * Frontera con bibliotecas: su excepción se conserva como causa bajo el código del paso.
 * @param {ErrorCode} code
 * @param {unknown} error
 * @returns {VerifyError}
 */
export const wrap = (code, error) =>
  error instanceof VerifyError
    ? error
    : new VerifyError(code, { cause: error });

/**
 * Agrupa bajo un código los fallos de un documento anidado (cabecera, contenido firmado, revelación).
 * @param {ErrorCode} code
 * @param {unknown} error
 * @returns {VerifyError}
 */
export const regroup = (code, error) => new VerifyError(code, { cause: error });

/**
 * Anota a cuál de los archivos corresponde el fallo, sin sobrescribir una anotación previa.
 * @param {FileIndex} file
 * @param {unknown} error
 * @returns {VerifyError}
 */
function tag(file, error) {
  const tagged = wrap("E_INTERNAL", error);
  tagged.file ??= file;
  return tagged;
}

/**
 * Ejecuta una comprobación síncrona atribuyendo sus fallos a un archivo.
 * @template T
 * @param {FileIndex} file
 * @param {() => T} action
 * @returns {T}
 */
export function inFile(file, action) {
  try {
    return action();
  } catch (error) {
    throw tag(file, error);
  }
}

/**
 * Ejecuta una comprobación asíncrona atribuyendo sus fallos a un archivo.
 * @template T
 * @param {FileIndex} file
 * @param {() => Promise<T>} action
 * @returns {Promise<T>}
 */
export async function inFileAsync(file, action) {
  try {
    return await action();
  } catch (error) {
    throw tag(file, error);
  }
}
