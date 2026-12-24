// La página construida una sola vez para todas las pruebas, y los ejemplos con los que se prueba.
import { readFile } from "node:fs/promises";
import { buildPage } from "../../../scripts/verify-html.mjs";

export const EXAMPLES = new URL("../../../examples/", import.meta.url);

/**
 * Página que se prueba. Por omisión, una construcción nueva. Con `SEALEDLINES_VERIFY_HTML`, el
 * archivo de esa ruta: la release prueba así el HTML exacto que adjunta, y la prueba de
 * reproducibilidad lo compara byte a byte con una construcción propia.
 */
const published = process.env.SEALEDLINES_VERIFY_HTML;
export const html = published
  ? await readFile(published, "utf8")
  : await buildPage();

/** @param {string} name Ejemplo de `examples/`, sin extensión. */
export const example = async (name) =>
  new Uint8Array(await readFile(new URL(`${name}.slines`, EXAMPLES)));

/** Un archivo que no es un recibo: se rechaza enseguida, antes de cualquier firma. */
export const NOT_A_RECEIPT = new TextEncoder().encode("hola");
