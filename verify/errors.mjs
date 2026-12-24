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
 * @typedef {(typeof FILE_INDEXES)[number]} FileIndex
 */
/** Los tres archivos de una cadena, en orden. */
export const FILE_INDEXES = /** @type {const} */ ([1, 2, 3]);

/**
 * Qué comunica un código: `rejected`, que lo aportado no supera la comprobación; `unchecked`, que
 * la comprobación no llegó a hacerse y no hay resultado sobre el recibo.
 * @typedef {"rejected" | "unchecked"} CodeMeaning
 */

/**
 * Significado de cada código. El tipo exige una entrada por código: uno nuevo sin clasificar no
 * supera la comprobación de tipos.
 * @type {Readonly<Record<ErrorCode, CodeMeaning>>}
 */
const MEANINGS = Object.freeze({
  E_USAGE: "unchecked",
  E_READ: "unchecked",
  E_SIZE: "rejected",
  E_ENCODING: "rejected",
  E_JSON: "rejected",
  E_SCHEMA: "rejected",
  E_KIND: "rejected",
  E_KEY: "rejected",
  E_OUTER_SIGNATURE: "rejected",
  E_RECEIPT_SIGNATURE: "rejected",
  E_PROFILE: "rejected",
  E_RECEIPT_ID: "rejected",
  E_SD_JWT: "rejected",
  E_DISCLOSURE: "rejected",
  E_POSITION: "rejected",
  E_CHAIN: "rejected",
  E_REQUEST_MISMATCH: "rejected",
  E_RECEIPT_MISMATCH: "rejected",
  E_SCHEMAS_UNAVAILABLE: "unchecked",
  E_DEPENDENCIES: "unchecked",
  E_INTERNAL: "unchecked",
});

/**
 * El código es un veredicto sobre lo aportado. Si no, la comprobación no llegó a hacerse: faltó
 * un archivo, no se pudo leer o falló la propia herramienta.
 * @param {ErrorCode} code
 * @returns {boolean}
 */
export const isVerdict = (code) => MEANINGS[code] === "rejected";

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

/**
 * Código y archivo que se comunican por un fallo. Solo un `VerifyError` con código conocido se
 * muestra tal cual; cualquier otra cosa es un fallo interno sin archivo.
 * @param {unknown} error
 * @returns {{ code: ErrorCode, file: FileIndex | null }}
 */
export const diagnosis = (error) =>
  error instanceof VerifyError && CODES.includes(error.code)
    ? { code: error.code, file: error.file }
    : { code: "E_INTERNAL", file: null };
