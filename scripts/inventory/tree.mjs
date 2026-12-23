import { readFile } from "node:fs/promises";
import { sha256 } from "../lib/hash.mjs";
import { byCodeUnit, relativePosix, walkFiles } from "../lib/walk.mjs";

/** Propiedad que explica el alcance de la huella de un directorio de fuentes. */
export const TREE_SCOPE = Object.freeze({
  name: "sealedlines:hash-scope",
  value:
    "SHA-256 de la lista ordenada «ruta SHA-256» de los archivos del directorio de fuentes",
});

/**
 * Huella de un componente que no se distribuye como paquete: SHA-256 sobre la lista
 * ordenada de «ruta relativa, SHA-256 del archivo» de su directorio.
 * @param {string} directory Directorio de fuentes.
 * @param {(name: string) => boolean} [skip] Nombres de archivo o carpeta que no cuentan.
 * @returns {Promise<{ alg: string, content: string }[]>} Huella CycloneDX.
 */
export async function treeHash(directory, skip = () => false) {
  const lines = [];
  for await (const file of walkFiles(directory, { compare: byCodeUnit, skip }))
    lines.push(
      `${relativePosix(directory, file)} ${sha256(await readFile(file))}`,
    );
  return [{ alg: "SHA-256", content: sha256(lines.join("\n")) }];
}
