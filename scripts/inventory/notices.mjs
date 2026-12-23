import { readFile } from "node:fs/promises";
import { basename, join, relative } from "node:path";
import { sha256 } from "../lib/hash.mjs";
import { parseJson, requireRecord } from "../lib/json.mjs";
import { walkFiles } from "../lib/walk.mjs";

/**
 * @import { Notices, NoticeTexts } from "./types.mjs"
 */

const NOTICE =
  /^(licen[cs]e|copying|notice|third[-_]party[-_]licen[cs]e)([._-].*)?$/i;
const SUPPLEMENTS = "docs/third-party";
const MAX_DEPTH = 4;
const RULE = "=".repeat(72);
const HEADER =
  "SealedLines · Avisos y licencias de dependencias\nSe incluyen también componentes de desarrollo y compilación. Consulte el inventario de este destino.\n\n";

/**
 * Cuaderno donde se acumulan los textos de licencia de la compilación.
 * @returns {Promise<Notices>} Textos por huella y avisos suplementarios declarados en `docs/third-party/sources.json`.
 */
export async function openNotices() {
  const name = "docs/third-party/sources.json";
  const supplements = requireRecord(
    parseJson(await readFile(join(SUPPLEMENTS, "sources.json"), "utf8"), name),
    name,
  );
  for (const [ref, sources] of Object.entries(supplements)) {
    if (!Array.isArray(sources))
      throw new Error(`${name}: «${ref}» no es una lista de avisos`);
  }
  return {
    texts: new Map(),
    supplements: /** @type {Notices["supplements"]} */ (supplements),
  };
}

/**
 * @param {NoticeTexts} texts
 * @param {string} text
 * @param {string} label
 */
function record(texts, text, label) {
  const hash = sha256(text);
  const value = texts.get(hash) ?? { text, components: [] };
  value.components.push(label);
  texts.set(hash, value);
}

/**
 * Anota los avisos suplementarios de un componente, comprobando que no han cambiado.
 * @param {Notices} notices Cuaderno de avisos.
 * @param {string} ref Referencia del componente.
 * @param {string} component Etiqueta `nombre@versión`.
 * @returns {Promise<number>} Avisos anotados.
 */
export async function collectSupplemental(notices, ref, component) {
  const sources = notices.supplements[ref] ?? [];
  for (const source of sources) {
    const text = await readFile(join(SUPPLEMENTS, source.file), "utf8");
    if (sha256(text) !== source.sha256)
      throw new Error(`Aviso modificado: ${source.file}`);
    record(notices.texts, text, `${component}: ${source.url}`);
  }
  return sources.length;
}

/**
 * Anota los archivos de licencia que incluye un paquete instalado.
 * @param {Notices} notices Cuaderno de avisos.
 * @param {string} directory Carpeta del paquete; si no existe no aporta avisos.
 * @param {string} component Etiqueta del componente.
 * @param {boolean} [native] Busca también en subcarpetas, como hacen falta en los paquetes
 *   que traen fuentes nativas.
 * @returns {Promise<number>} Archivos anotados.
 */
export async function collectNotices(
  notices,
  directory,
  component,
  native = false,
) {
  let found = 0;
  const files = walkFiles(directory, {
    descend: (depth) => native && depth < MAX_DEPTH,
    tolerateMissing: true,
  });
  for await (const file of files) {
    if (!NOTICE.test(basename(file))) continue;
    record(
      notices.texts,
      await readFile(file, "utf8"),
      `${component}: ${relative(directory, file)}`,
    );
    found += 1;
  }
  return found;
}

// Un aviso sin componentes no llega a registrarse; si lo hiciera, se ordena el primero.
/** @param {string[]} components */
const firstOf = (components) => components[0] ?? "";

/**
 * Texto de `THIRD_PARTY_LICENSES.txt`: cada aviso distinto con los componentes que lo traen.
 * @param {NoticeTexts} texts Textos por huella.
 * @returns {string} Documento completo.
 */
export function renderThirdParty(texts) {
  const sections = [...texts.values()]
    .map((v) => ({
      text: v.text,
      components: [...new Set(v.components)].sort(),
    }))
    .sort((a, b) => firstOf(a.components).localeCompare(firstOf(b.components)));
  return (
    HEADER +
    sections
      .map((v) => `${RULE}\n${v.components.join("\n")}\n${RULE}\n${v.text}`)
      .join("\n\n")
  );
}
