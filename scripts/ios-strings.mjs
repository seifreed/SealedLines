// Los textos de SealedLines Verify para iOS son los de Android: mismas claves (los nombres de
// `strings.xml`), mismos plurales y mismos marcadores, en los siete idiomas. Esta orden deriva de
// los recursos de Android los dos catálogos de iOS (`Localizable.xcstrings` e
// `InfoPlist.xcstrings`) y falla si los que hay en el repositorio no son esos: una clave que falta
// o sobra, un plural sin una de sus formas, un marcador distinto o un texto cambiado.
//
// Uso: node scripts/ios-strings.mjs [--write]. Sin opciones compara; con `--write` escribe los
// catálogos con el formato de Xcode. Se ejecuta desde la raíz del repositorio y solo usa módulos
// de Node. La decisión 0040 explica los identificadores de idioma.
import { readdir, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { parseArgs } from "node:util";
import { parseJson } from "./lib/json.mjs";
import { androidResources } from "./ios-strings-android.mjs";
import {
  differences,
  formatCatalog,
  infoPlist,
  LANGUAGES,
  localizable,
  REFERENCE,
} from "./ios-strings-catalog.mjs";

/** @import { Language } from "./ios-strings-android.mjs" */

const USAGE = "Uso: ios-strings.mjs [--write]";
const ANDROID = "mobile/android/app/src/main/res";
const IOS = "mobile/ios/SealedLinesVerify/Resources/Localization";
const STRINGS = "strings.xml";
export const LOCALIZABLE = "Localizable.xcstrings";
export const INFO_PLIST = "InfoPlist.xcstrings";

/**
 * Lee de Android los siete idiomas.
 * @param {string} root Raíz del repositorio.
 * @returns {Promise<Map<string, Language>>} Por identificador de iOS.
 * @throws {Error} Si Android publica un idioma que iOS no ofrece, o al revés.
 */
export async function readLanguages(root) {
  const entries = await readdir(join(root, ...ANDROID.split("/")), {
    recursive: true,
  });
  const published = entries
    .map((entry) => entry.split(/[\\/]/))
    .flatMap(([folder = "", file]) => (file === STRINGS ? [folder] : []))
    .sort();
  const offered = Object.values(LANGUAGES).sort();
  if (published.join() !== offered.join())
    throw new Error(
      `Android publica ${published.join(", ")} e iOS espera ${offered.join(", ")}.`,
    );
  /** @type {Map<string, Language>} */
  const languages = new Map();
  for (const [id, folder] of Object.entries(LANGUAGES)) {
    const file = `${ANDROID}/${folder}/${STRINGS}`;
    const xml = await readFile(join(root, ...file.split("/")), "utf8");
    languages.set(id, { file, resources: androidResources(xml, file) });
  }
  return languages;
}

/**
 * @param {string[]} args
 * @returns {boolean | null} Si se pide escribir; `null` si los argumentos no son válidos.
 */
function writes(args) {
  try {
    const { values } = parseArgs({
      args,
      options: { write: { type: "boolean" } },
    });
    return values.write === true;
  } catch {
    return null;
  }
}

/**
 * Deriva los catálogos y los escribe o los compara con los del repositorio.
 * @param {string} root Raíz del repositorio.
 * @param {boolean} write
 * @returns {Promise<{ keys: number, reasons: string[] }>} Claves de Android y lo que no coincide.
 */
async function derive(root, write) {
  const languages = await readLanguages(root);
  /** @type {string[]} */
  const reasons = [];
  for (const [name, catalog] of /** @type {const} */ ([
    [LOCALIZABLE, localizable(languages)],
    [INFO_PLIST, infoPlist(languages)],
  ])) {
    const file = join(root, ...IOS.split("/"), name);
    if (write) {
      await writeFile(file, formatCatalog(catalog));
      continue;
    }
    const text = await readFile(file, "utf8").catch(() => undefined);
    reasons.push(
      ...(text === undefined
        ? [`${IOS}/${name}: no existe`]
        : differences(catalog, parseJson(text, name)).map(
            (reason) => `${name}: ${reason}`,
          )),
    );
  }
  return { keys: languages.get(REFERENCE)?.resources.size ?? 0, reasons };
}

/**
 * @param {string[]} args Argumentos de la línea de órdenes.
 * @param {string} [root] Raíz del repositorio.
 * @returns {Promise<number>} Código de salida.
 */
export async function main(args, root = process.cwd()) {
  const write = writes(args);
  if (write === null) {
    console.error(USAGE);
    return 2;
  }
  const { keys, reasons } = await derive(root, write).catch(
    (/** @type {unknown} */ error) => ({
      keys: 0,
      reasons: [error instanceof Error ? error.message : String(error)],
    }),
  );
  for (const reason of reasons) console.error(reason);
  if (reasons.length > 0) {
    console.error(
      "Idiomas de iOS: no coinciden con los de Android. `node scripts/ios-strings.mjs --write` los deriva de nuevo.",
    );
    return 1;
  }
  const count = Object.keys(LANGUAGES).length;
  const how = write ? "escritos a partir de" : "iguales que en";
  console.log(
    `Idiomas de iOS: ${count} idiomas y ${keys} claves, ${how} Android`,
  );
  return 0;
}

if (import.meta.main) process.exitCode = await main(process.argv.slice(2));
