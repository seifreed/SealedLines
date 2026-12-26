// Adaptador de Node: lectura acotada de un archivo de la línea de órdenes. No depende de
// bibliotecas externas, para poder informar de que faltan.
import { lstat, open } from "node:fs/promises";
import { constants } from "node:fs";
import { VerifyError, wrap } from "./errors.mjs";
import { checkFileSize } from "./files.mjs";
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

/**
 * Abre un archivo regular para leerlo. Un enlace simbólico, un directorio o un dispositivo se
 * rechazan en todas las plataformas: `lstat` describe la ruta sin seguirla, y no se abre nada que
 * no sea un archivo regular. Donde existe `O_NOFOLLOW`, el sistema impide además que la ruta se
 * cambie por un enlace entre la consulta y la apertura; en Windows esa ventana queda abierta.
 * @param {string} path
 * @returns {Promise<FileHandle>}
 * @throws {VerifyError} `E_READ`.
 */
async function openRegular(path) {
  try {
    if (!(await lstat(path)).isFile()) throw new VerifyError("E_READ");
    return await open(path, READ_FLAGS);
  } catch (error) {
    // El mensaje del sistema lleva la ruta: queda solo en la causa.
    throw wrap("E_READ", error);
  }
}

/** Tamaño de cada lectura: la memoria que se reserva crece con el archivo, no con el límite. */
const CHUNK_BYTES = 64 * 1024;

/**
 * Lee un archivo regular a trozos hasta su final o hasta pasar del límite: el primer byte de más
 * demuestra que lo supera, y no se lee ninguno después. El tamaño se cuenta al leer, no se le
 * pregunta al sistema: vale lo mismo si el archivo cambia mientras tanto.
 * @param {FileHandle} file
 * @returns {Promise<Buffer>}
 */
async function readBounded(file) {
  if (!(await file.stat()).isFile()) throw new VerifyError("E_READ");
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
  checkFileSize(used);
  return Buffer.concat(chunks);
}

/**
 * Contenido de un archivo de la línea de órdenes.
 * @param {string} path
 * @returns {Promise<Buffer>}
 * @throws {VerifyError} `E_READ` o `E_SIZE`.
 */
export async function readInput(path) {
  const file = await openRegular(path);
  try {
    return await readBounded(file);
  } catch (error) {
    throw wrap("E_READ", error);
  } finally {
    await file.close();
  }
}
