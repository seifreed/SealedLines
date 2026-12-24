// Entrada de la medida: lo único de `scripts/architecture/` que lee el disco o lanza procesos.
import { readFile } from "node:fs/promises";
import { join } from "node:path";
import { sha256 } from "../lib/hash.mjs";
import { field, parseJson, requireLists } from "../lib/json.mjs";
import { capture } from "../lib/process.mjs";
import { byCodeUnit, relativePosix, walkFiles } from "../lib/walk.mjs";
import { CONTRACT_DIRECTORIES, MANIFEST } from "./contracts.mjs";
import { IOS_SOURCES } from "./layers.mjs";

/** @import { Contracts, Dependency, Package, SwiftSource, Target } from "./types.mjs" */

const NAME = "cargo metadata";
const BUFFER = 64 * 1024 * 1024;

/**
 * @param {unknown} value
 * @returns {string[]} Los textos de una lista; lo demás se descarta.
 */
const strings = (value) =>
  Array.isArray(value) ? value.filter((item) => typeof item === "string") : [];

/**
 * Ruta de cargo relativa a la raíz del área de trabajo y con `/`. cargo escribe rutas
 * absolutas con el separador de la plataforma (`\` en Windows).
 * @param {string} root Raíz del área de trabajo, tal como la da cargo.
 * @param {string} path Ruta absoluta situada dentro.
 * @returns {string}
 */
export function insideWorkspace(root, path) {
  const base = `${root.replaceAll("\\", "/").replace(/\/$/, "")}/`;
  const posix = path.replaceAll("\\", "/");
  if (!posix.startsWith(base))
    throw new Error(`${NAME}: una ruta queda fuera del área de trabajo`);
  return posix.slice(base.length);
}

/**
 * @param {unknown} entry
 * @returns {Dependency}
 */
function dependencyOf(entry) {
  const name = field(entry, "name");
  const kind = field(entry, "kind");
  const source = field(entry, "source");
  const features = field(entry, "features");
  if (typeof name !== "string" || !Array.isArray(features))
    throw new Error(`${NAME}: dependencia sin nombre o sin características`);
  if (kind !== null && typeof kind !== "string")
    throw new Error(`${NAME}: dependencia sin clase`);
  if (source !== null && typeof source !== "string")
    throw new Error(`${NAME}: dependencia sin origen`);
  return { name, kind, source, features: strings(features) };
}

/**
 * @param {string} root
 * @param {unknown} entry
 * @returns {Target}
 */
function targetOf(root, entry) {
  const name = field(entry, "name");
  const kinds = field(entry, "kind");
  const test = field(entry, "test");
  const source = field(entry, "src_path");
  if (
    typeof name !== "string" ||
    !Array.isArray(kinds) ||
    typeof test !== "boolean" ||
    typeof source !== "string"
  )
    throw new Error(`${NAME}: objetivo sin nombre, clase, pruebas o archivo`);
  return {
    name,
    kinds: strings(kinds),
    test,
    source: insideWorkspace(root, source),
  };
}

/**
 * @param {string} root
 * @param {unknown} entry
 * @returns {Package}
 */
function packageOf(root, entry) {
  const name = field(entry, "name");
  const manifest = field(entry, "manifest_path");
  const dependencies = field(entry, "dependencies");
  const targets = field(entry, "targets");
  if (
    typeof name !== "string" ||
    typeof manifest !== "string" ||
    !Array.isArray(dependencies) ||
    !Array.isArray(targets)
  )
    throw new Error(
      `${NAME}: paquete sin nombre, manifiesto, dependencias u objetivos`,
    );
  const file = insideWorkspace(root, manifest);
  return {
    name,
    directory: file.slice(0, Math.max(0, file.lastIndexOf("/"))),
    dependencies: dependencies.map(dependencyOf),
    defaults: strings(field(entry, "features", "default")),
    targets: targets.map((target) => targetOf(root, target)),
  };
}

/**
 * @param {string} text Salida de `cargo metadata --no-deps`.
 * @returns {Package[]} Paquetes del área de trabajo.
 */
export function parsePackages(text) {
  const metadata = requireLists(parseJson(text, NAME), NAME, [["packages"]]);
  const root = metadata.workspace_root;
  if (typeof root !== "string")
    throw new Error(`${NAME}: falta la raíz del área de trabajo`);
  const packages = Array.isArray(metadata.packages) ? metadata.packages : [];
  return packages.map((entry) => packageOf(root, entry));
}

/**
 * @param {string} root
 * @returns {Package[]}
 */
export const readPackages = (root) =>
  parsePackages(
    capture(
      "cargo",
      ["metadata", "--format-version", "1", "--no-deps", "--locked"],
      { cwd: root, maxBuffer: BUFFER },
    ),
  );

/**
 * Archivos `tests/*.rs` de cada paquete: los que cargo toma por pruebas de integración si nada
 * se lo impide. Las subcarpetas de `tests/` son módulos compartidos, no pruebas.
 * @param {string} root
 * @param {Package[]} packages
 * @returns {Promise<string[]>} Rutas relativas a la raíz, con `/`.
 */
export async function readTestFiles(root, packages) {
  /** @type {string[]} */
  const found = [];
  for (const { directory } of packages) {
    const files = walkFiles(join(root, directory, "tests"), {
      compare: byCodeUnit,
      descend: () => false,
      tolerateMissing: true,
    });
    for await (const file of files)
      if (file.endsWith(".rs")) found.push(relativePosix(root, file));
  }
  return found;
}

/**
 * @param {string} root
 * @returns {Promise<Contracts>} El manifiesto versionado y la huella de cada archivo presente.
 */
export async function readContracts(root) {
  /** @type {Map<string, string>} */
  const actual = new Map();
  for (const directory of CONTRACT_DIRECTORIES) {
    const files = walkFiles(join(root, directory), { compare: byCodeUnit });
    for await (const file of files)
      actual.set(relativePosix(root, file), sha256(await readFile(file)));
  }
  return { manifest: await readFile(join(root, MANIFEST), "utf8"), actual };
}

/**
 * Fuentes Swift de la aplicación de iOS. Se leen como texto: la medida de capas no necesita
 * Xcode y corre en cualquier sistema.
 * @param {string} root
 * @returns {Promise<SwiftSource[]>}
 */
export async function readSwiftSources(root) {
  /** @type {SwiftSource[]} */
  const sources = [];
  const files = walkFiles(join(root, IOS_SOURCES), {
    compare: byCodeUnit,
    tolerateMissing: true,
  });
  for await (const file of files)
    if (file.endsWith(".swift"))
      sources.push({
        path: relativePosix(root, file),
        text: await readFile(file, "utf8"),
      });
  return sources;
}
