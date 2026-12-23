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

/**
 * Lee un archivo regular hasta el límite; un byte de más demuestra que lo supera.
 * @param {FileHandle} file
 * @returns {Promise<Buffer>}
 */
async function readBounded(file) {
  const stat = await file.stat();
  if (!stat.isFile()) throw new VerifyError("E_READ");
  checkFileSize(stat.size);
  const buffer = Buffer.alloc(MAX_FILE + 1);
  let used = 0;
  while (used < buffer.length) {
    const { bytesRead } = await file.read(
      buffer,
      used,
      buffer.length - used,
      used,
    );
    if (!bytesRead) break;
    used += bytesRead;
  }
  checkFileSize(used);
  return buffer.subarray(0, used);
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
