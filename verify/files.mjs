// Archivos de una cadena tal como los aporta cada entorno: rutas en la línea de órdenes, archivos
// elegidos en la página. La regla es una sola: se leen en orden, con el mismo límite de tamaño, y
// cada fallo de lectura queda atribuido a la posición de su archivo.
import { FILE_INDEXES, VerifyError, check, inFileAsync } from "./errors.mjs";
import { MAX_FILE } from "./limits.mjs";

/**
 * Bytes de los archivos de una cadena.
 * @typedef {object} ChainFiles
 * @property {Uint8Array} initial
 * @property {Uint8Array | null} request
 * @property {Uint8Array | null} grant
 */

/**
 * Un archivo de intercambio no supera el tamaño máximo. Lo comprueba quien lo lee, antes de
 * cargar su contenido.
 * @param {number} size Tamaño en bytes.
 * @throws {VerifyError} `E_SIZE`.
 */
export function checkFileSize(size) {
  check(size <= MAX_FILE, "E_SIZE");
}

/**
 * Lee los archivos de una cadena, uno tras otro: se comunica el fallo del primero que no se
 * pueda leer, no el del que antes termine.
 * @template S
 * @param {readonly (S | null | undefined)[]} sources Inicial, petición y ampliación, como los
 *   nombra el entorno; los que no se aportan faltan o son `null`.
 * @param {(source: S) => Promise<Uint8Array>} read Lectura de un archivo en ese entorno.
 * @returns {Promise<ChainFiles>}
 * @throws {VerifyError} `E_USAGE` si no hay archivo inicial; lo que rechace `read`, con `file`.
 */
export async function readChainFiles(sources, read) {
  /** @type {(Uint8Array | null)[]} */
  const bytes = [];
  for (const index of FILE_INDEXES) {
    const source = sources[index - 1];
    bytes.push(
      source === null || source === undefined
        ? null
        : await inFileAsync(index, () => read(source)),
    );
  }
  const [initial = null, request = null, grant = null] = bytes;
  if (initial === null) throw new VerifyError("E_USAGE");
  return { initial, request, grant };
}
