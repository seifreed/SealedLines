// Construye `sealedlines-verify.html`: el verificador en una sola página, sin red ni instalación.
// Uso: node scripts/verify-html.mjs [--out RUTA]
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { sha256 } from "./lib/hash.mjs";
import { bundleScript } from "./verify-html/bundle.mjs";
import { assemblePage, noscriptNotes } from "./verify-html/page.mjs";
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
  const noscript = noscriptNotes(
    LANGUAGES.map((language) => [language, TEXTS[language].noscript]),
  );
  return assemblePage(template, { css, code, noscript });
}

/** @param {string[]} args */
async function main(args) {
  const flag = args.indexOf("--out");
  const output = (flag >= 0 && args[flag + 1]) || DEFAULT_OUTPUT;
  const page = await buildPage();
  await mkdir(dirname(output), { recursive: true });
  await writeFile(output, page);
  console.log(`${sha256(page)}  ${output}`);
}

if (process.argv[1] === fileURLToPath(import.meta.url))
  await main(process.argv.slice(2));
