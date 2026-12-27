// Construye `sealedlines-verify.html`: el verificador en una sola página, sin red ni instalación.
// Uso: node scripts/verify-html.mjs [--out RUTA]
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { sha256 } from "./lib/hash.mjs";
import { bundleScript } from "./verify-html/bundle.mjs";
import { assemblePage, languageNotes } from "./verify-html/page.mjs";
import { LANGUAGES, TEXTS } from "../verify/web/texts.mjs";

const WEB = new URL("../verify/web/", import.meta.url);
export const DEFAULT_OUTPUT = fileURLToPath(
  new URL("../target/verify-html/sealedlines-verify.html", import.meta.url),
);

/**
 * Página completa. Con las mismas fuentes y dependencias produce siempre los mismos bytes.
 * @returns {Promise<string>}
 */
export async function buildPage() {
  const [template, css, code] = await Promise.all([
    readFile(new URL("page.html", WEB), "utf8"),
    readFile(new URL("style.css", WEB), "utf8"),
    bundleScript(),
  ]);
  /** @param {"noscript" | "cannotRun"} key */
  const notes = (key) =>
    languageNotes(
      LANGUAGES.map((language) => [language, TEXTS[language][key]]),
    );
  return assemblePage(template, {
    css,
    code,
    noscript: notes("noscript"),
    cannotRun: notes("cannotRun"),
  });
}

/**
 * Lee los argumentos de la orden. Como los demás guiones, rechaza lo que no conoce: una opción
 * mal escrita no debe acabar escribiendo la página en la ruta por omisión.
 * @param {string[]} args
 * @returns {string} Ruta de la página que se escribe.
 * @throws {Error} Si hay una opción desconocida, repetida o sin su valor.
 */
export function outputOf(args) {
  if (args.length === 0) return DEFAULT_OUTPUT;
  const [option, output, ...rest] = args;
  if (option !== "--out" || rest.length > 0)
    throw new Error(
      `Opción desconocida: ${(option === "--out" ? rest : args).join(" ")}`,
    );
  if (!output || output.startsWith("--"))
    throw new Error("Falta la ruta de --out");
  return output;
}

/**
 * @param {string[]} args Argumentos de la línea de órdenes.
 * @returns {Promise<number>} Código de salida.
 */
export async function main(args) {
  /** @type {string} */
  let output;
  try {
    output = outputOf(args);
  } catch (error) {
    console.error(
      `${error instanceof Error ? error.message : String(error)}. Uso: verify-html.mjs [--out RUTA]`,
    );
    return 2;
  }
  const page = await buildPage();
  await mkdir(dirname(output), { recursive: true });
  await writeFile(output, page);
  console.log(`${sha256(page)}  ${output}`);
  return 0;
}

if (import.meta.main) process.exitCode = await main(process.argv.slice(2));
