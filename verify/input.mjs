// Adaptador de Node: lectura acotada de un archivo de la línea de órdenes. No depende de
// bibliotecas externas, para poder informar de que faltan.
import { lstat, open } from "node:fs/promises";
import { constants } from "node:fs";
import { VerifyError, wrap } from "./errors.mjs";
import { MAX_FILE } from "./limits.mjs";

/** @import { FileHandle } from "node:fs/promises" */

/**
 * Solo lectura. Donde el sistema lo ofrece, además, la apertura no sigue un enlace simbólico ni
 * se bloquea en un dispositivo; Windows no tiene esos indicadores y aquí valen 0.
 */
const READ_FLAGS =
  constants.O_RDONLY |
  (constants.O_NOFOLLOW ?? 0) |
  (constants.O_NONBLOCK ?? 0);

/** Tamaño de cada lectura: la memoria que se reserva crece con el archivo, no con el límite. */
const CHUNK_BYTES = 65536;

/**
 * Lee un archivo a trozos hasta su final o hasta pasar del límite: el primer byte de más basta
 * para que el núcleo lo rechace por su tamaño, y no se lee ninguno después. El tamaño se cuenta
 * al leer, no se le pregunta al sistema: vale lo mismo si el archivo cambia mientras tanto.
 * @param {FileHandle} file
 * @returns {Promise<Buffer>}
 */
async function readBounded(file) {
  /** @type {Buffer[]} */
  const chunks = [];
  let used = 0;
  while (used <= MAX_FILE) {
    const chunk = Buffer.alloc(CHUNK_BYTES);
    const { bytesRead } = await file.read(chunk, 0, CHUNK_BYTES, used);
    if (bytesRead === 0) break;
    chunks.push(chunk.subarray(0, bytesRead));
    used += bytesRead;
  }
  return Buffer.concat(chunks);
}

/**
 * Contenido de un archivo de la línea de órdenes. Un enlace simbólico, un directorio o un
 * dispositivo se rechazan en todas las plataformas: `lstat` describe la ruta sin seguirla, y no
 * se abre nada que no sea un archivo regular. Donde existe `O_NOFOLLOW`, el sistema impide además
 * que la ruta se cambie por un enlace entre la consulta y la apertura; en Windows esa ventana
 * queda abierta.
 * @param {string} path
 * @returns {Promise<Buffer>}
 * @throws {VerifyError} `E_READ`. El mensaje del sistema lleva la ruta: queda solo en la causa.
 */
export async function readInput(path) {
  try {
    if (!(await lstat(path)).isFile()) throw new VerifyError("E_READ");
    const file = await open(path, READ_FLAGS);
    try {
      return await readBounded(file);
    } finally {
      await file.close();
    }
  } catch (error) {
    throw wrap("E_READ", error);
  }
}
