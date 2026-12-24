// Una sola versión en todo lo que se publica. La etiqueta de una release nombra la versión del
// proyecto, pero la de cada instalador sale de su propio manifiesto: la del escritorio, de
// `src-tauri/tauri.conf.json`; la del ejecutable, de `src-tauri/Cargo.toml`; la de Android, del
// `versionName` de su `build.gradle`. Esta orden exige que todos digan lo mismo y, con `--tag`,
// que la etiqueta sea esa versión con una `v` delante.
//
// Uso: node scripts/versions.mjs [--tag vX.Y.Z]. Se ejecuta desde la raíz del repositorio y solo
// usa módulos de Node: la release la ejecuta antes de compilar nada.
import { readFile } from "node:fs/promises";
import { join } from "node:path";
import { parseArgs } from "node:util";
import { field, parseJson } from "./lib/json.mjs";

/**
 * Versión que declara un archivo.
 * @typedef {object} Declared
 * @property {string} file Ruta relativa a la raíz, con `/`.
 * @property {string} version
 */

const USAGE = "Uso: versions.mjs [--tag vX.Y.Z]";
const WORKSPACE = "Cargo.toml";
const ANDROID = "mobile/android/app/build.gradle";
/** Manifiestos JSON y el camino de su versión. Los de bloqueo la repiten en su paquete raíz. */
const JSON_SOURCES = /** @type {const} */ ([
  ["package.json", ["version"]],
  ["package-lock.json", ["version"]],
  ["package-lock.json", ["packages", "", "version"]],
  ["verify/package.json", ["version"]],
  ["verify/package-lock.json", ["version"]],
  ["verify/package-lock.json", ["packages", "", "version"]],
  ["src-tauri/tauri.conf.json", ["version"]],
]);

/**
 * Valor de `clave = "texto"` en una sección de un manifiesto de Cargo. Basta para lo que aquí se
 * lee: claves simples de una sección con nombre, sin tablas en línea.
 * @param {string} text Manifiesto.
 * @param {string} section Sección, sin corchetes.
 * @param {string} key
 * @returns {string | undefined} El texto, o `undefined` si la sección no tiene esa clave.
 */
function cargoString(text, section, key) {
  let current = "";
  for (const line of text.split(/\r?\n/)) {
    const header = /^\s*\[([^\]]+)\]\s*(#.*)?$/.exec(line);
    if (header) current = header[1]?.trim() ?? "";
    if (current !== section) continue;
    const pair = /^\s*([\w.-]+)\s*=\s*"([^"]*)"\s*(#.*)?$/.exec(line);
    if (pair?.[1] === key) return pair[2];
  }
  return undefined;
}

/**
 * Versión de un crate: la de su `[package]` o, si la hereda, la de `[workspace.package]`.
 * @param {string} manifest `Cargo.toml` del crate.
 * @param {string} workspace `Cargo.toml` de la raíz.
 * @param {string} file Nombre con el que se cita en el error.
 * @returns {string}
 */
export function cargoVersion(manifest, workspace, file) {
  const own = cargoString(manifest, "package", "version");
  if (own !== undefined) return own;
  if (!/^\s*version\.workspace\s*=\s*true\s*(#.*)?$/m.test(manifest))
    throw new Error(`${file}: [package] no declara una versión`);
  const shared = cargoString(workspace, "workspace.package", "version");
  if (shared === undefined)
    throw new Error(
      `${file}: hereda la versión y el espacio de trabajo no la declara`,
    );
  return shared;
}

/**
 * Carpetas de los crates del espacio de trabajo, en el orden en que se declaran.
 * @param {string} workspace `Cargo.toml` de la raíz.
 * @returns {string[]}
 */
export function cargoMembers(workspace) {
  const list = /^members\s*=\s*\[([^\]]*)\]/m.exec(workspace)?.[1];
  if (list === undefined)
    throw new Error(`${WORKSPACE}: [workspace] no declara sus miembros`);
  return [...list.matchAll(/"([^"]+)"/g)].flatMap(([, member]) =>
    member === undefined ? [] : [member],
  );
}

/**
 * `versionName` de la aplicación de Android, si es un literal.
 * @param {string} gradle `build.gradle` de la aplicación.
 * @returns {string | undefined}
 */
export const androidVersionName = (gradle) =>
  /^\s*versionName\s*=?\s*['"]([^'"]+)['"]\s*$/m.exec(gradle)?.[1];

/**
 * Lee la versión de cada archivo que la declara. La primera es la del proyecto.
 * @param {string} root Raíz del repositorio.
 * @returns {Promise<Declared[]>}
 * @throws {Error} Si un archivo falta o no declara su versión de forma legible: nunca se da por
 *   buena una versión que no se ha podido leer.
 */
export async function readVersions(root) {
  const read = (/** @type {string} */ file) =>
    readFile(join(root, ...file.split("/")), "utf8");
  /** @type {Declared[]} */
  const versions = [];
  for (const [file, path] of JSON_SOURCES) {
    const version = field(parseJson(await read(file), file), ...path);
    if (typeof version !== "string")
      throw new Error(`${file}: no declara «${path.join(".")}»`);
    if (
      !versions.some((seen) => seen.file === file && seen.version === version)
    )
      versions.push({ file, version });
  }
  const workspace = await read(WORKSPACE);
  // El instalador primero: es el crate cuya versión llega al usuario.
  const members = cargoMembers(workspace).sort(
    (a, b) => Number(b === "src-tauri") - Number(a === "src-tauri"),
  );
  for (const member of members) {
    const file = `${member}/Cargo.toml`;
    versions.push({
      file,
      version: cargoVersion(await read(file), workspace, file),
    });
  }
  const versionName = androidVersionName(await read(ANDROID));
  if (versionName === undefined)
    throw new Error(`${ANDROID}: no declara un versionName literal`);
  versions.push({ file: ANDROID, version: versionName });
  return versions;
}

/**
 * Archivos cuya versión no es la del proyecto, que es la del primero de la lista.
 * @param {Declared[]} versions
 * @returns {string[]} Una línea por archivo que no coincide.
 */
export function disagreements(versions) {
  const [project, ...others] = versions;
  if (!project) return [];
  return others
    .filter(({ version }) => version !== project.version)
    .map(
      ({ file, version }) =>
        `${file} declara ${version} y ${project.file}, ${project.version}.`,
    );
}

/**
 * @param {string[]} args
 * @returns {string | undefined | null} Etiqueta pedida; `undefined` si no hay; `null` si los
 *   argumentos no son válidos.
 */
function tagOf(args) {
  try {
    return parseArgs({ args, options: { tag: { type: "string" } } }).values.tag;
  } catch {
    return null;
  }
}

/**
 * Lo que impide publicar con estas versiones y esta etiqueta.
 * @param {Declared[]} versions
 * @param {string} [tag] Etiqueta de la release, si se coteja.
 * @returns {string[]} Motivos; vacío si todo coincide.
 */
export function objections(versions, tag) {
  const differing = disagreements(versions);
  if (differing.length > 0) {
    const count =
      differing.length === 1
        ? "1 archivo no coincide"
        : `${differing.length} archivos no coinciden`;
    return [...differing, `Versiones: ${count} con la versión del proyecto.`];
  }
  const version = versions[0]?.version ?? "";
  if (tag === undefined || tag === `v${version}`) return [];
  return [
    `La etiqueta ${tag} no corresponde a la versión ${version} (se esperaba v${version}).`,
  ];
}

/**
 * @param {string[]} args Argumentos de la línea de órdenes.
 * @param {string} [root] Raíz del repositorio.
 * @returns {Promise<number>} Código de salida.
 */
export async function main(args, root = process.cwd()) {
  const tag = tagOf(args);
  if (tag === null) {
    console.error(USAGE);
    return 2;
  }
  /** @type {string[]} */
  let found;
  let summary = "";
  try {
    const versions = await readVersions(root);
    found = objections(versions, tag);
    summary = `Versión ${versions[0]?.version} en ${versions.length} archivos.`;
  } catch (error) {
    found = [error instanceof Error ? error.message : String(error)];
  }
  for (const line of found) console.error(line);
  if (found.length > 0) return 1;
  console.log(summary);
  return 0;
}

if (import.meta.main) process.exitCode = await main(process.argv.slice(2));
