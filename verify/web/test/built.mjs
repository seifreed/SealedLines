// La página construida una sola vez para todas las pruebas, y los ejemplos con los que se prueba.
import { readFile } from "node:fs/promises";
import { buildPage } from "../../../scripts/verify-html.mjs";

export const EXAMPLES = new URL("../../../examples/", import.meta.url);

/** Página tal como se publica. */
export const html = await buildPage();

/** @param {string} name Ejemplo de `examples/`, sin extensión. */
export const example = async (name) =>
  new Uint8Array(await readFile(new URL(`${name}.slines`, EXAMPLES)));

/** Un archivo que no es un recibo: se rechaza enseguida, antes de cualquier firma. */
export const NOT_A_RECEIPT = new TextEncoder().encode("hola");
