// Comprueba el contraste de texto (WCAG 2.2 AA, 4,5:1) de las hojas de estilos del producto: la
// aplicación de escritorio y la página de Verify, esta en sus temas claro y oscuro. Deja el
// resultado en `artifacts/accessibility.json`. Se ejecuta desde la raíz del repositorio.
// Uso: node scripts/accessibility.mjs
import { mkdir, writeFile } from "node:fs/promises";
import { MINIMUM_RATIO } from "./accessibility/contrast.mjs";
import { parseSheet, readStylesheet } from "./accessibility/css.mjs";
import { measureSurface } from "./accessibility/pairs.mjs";
import { SURFACES } from "./accessibility/surfaces.mjs";
import { formatJson } from "./lib/json.mjs";

/** @import { Result, Surface } from "./accessibility/pairs.mjs" */

const REPORT = "artifacts/accessibility.json";
const SCOPE =
  "Contraste de texto de cada par «texto, fondo» de las hojas de estilos, en cada tema; no sustituye renderizado, lector de pantalla ni zoom nativo.";

/**
 * @param {Surface[]} [surfaces] Superficies que se miden; por omisión, las del producto.
 * @returns {Promise<Result[]>} Razón de cada par de cada superficie y tema.
 */
export async function measure(surfaces = SURFACES) {
  /** @type {Result[]} */
  const results = [];
  for (const surface of surfaces) {
    const sheet = parseSheet(await readStylesheet(surface.stylesheet));
    results.push(...measureSurface(sheet, surface));
  }
  return results;
}

/**
 * @param {string[]} args Argumentos de la línea de órdenes.
 * @returns {Promise<number>} Código de salida.
 */
export async function main(args) {
  if (args.length > 0) {
    console.error(
      `Opción desconocida: ${args.join(" ")}. Uso: accessibility.mjs`,
    );
    return 2;
  }
  const results = await measure();
  await mkdir("artifacts", { recursive: true });
  await writeFile(
    REPORT,
    formatJson({ scope: SCOPE, minimum: MINIMUM_RATIO, results }),
  );
  /** @type {Map<string, number>} */
  const counts = new Map();
  for (const { surface, theme } of results) {
    const key = `${surface} (${theme})`;
    counts.set(key, (counts.get(key) ?? 0) + 1);
  }
  for (const [key, count] of counts)
    console.log(`${key}: ${count} pares con razón ≥ 4,5:1.`);
  return 0;
}

if (import.meta.main) process.exitCode = await main(process.argv.slice(2));
