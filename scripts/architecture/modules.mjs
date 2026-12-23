// Árbol de módulos de cada crate: qué archivos son de producción y cuáles solo existen con
// `cfg(test)` o la característica `testing`. Decide el atributo de la declaración `mod`, nunca
// el nombre del archivo: uno llamado `test_support` que se compile en producción es producción.
import { linesOf, measure } from "./scan.mjs";

/** @import { Layers, Measure, Modules, Tree } from "./types.mjs" */

const SOURCE = /^((?:crates\/[^/]+|src-tauri)\/src)\/.+\.rs$/;
const GATE = /#\[cfg\((all\()?(test|feature = "testing")/;
const DECLARED = /^(?:pub(?:\([a-z]+\))? )?mod ([a-z_0-9]+);/;
const ENTRIES = ["lib.rs", "main.rs"];
const OWN = ["mod.rs", ...ENTRIES];

/**
 * @param {Tree} tree
 * @returns {string[]} Carpetas `src` de los crates del proyecto presentes en el árbol.
 */
export const sourceRoots = (tree) =>
  [
    ...new Set(
      [...tree.keys()].flatMap((file) => SOURCE.exec(file)?.[1] ?? []),
    ),
  ].sort();

/**
 * Carpeta en la que un archivo busca los módulos que declara.
 * @param {string} file
 * @returns {string}
 */
function baseOf(file) {
  const cut = file.lastIndexOf("/");
  const directory = file.slice(0, cut);
  const name = file.slice(cut + 1);
  return OWN.includes(name)
    ? directory
    : `${directory}/${name.replace(/\.rs$/, "")}`;
}

/**
 * Módulos que declara un archivo y si su declaración lleva una puerta de pruebas.
 * @param {Tree} tree
 * @param {string} file
 * @returns {{ file: string, gated: boolean }[]}
 */
function childrenOf(tree, file) {
  const base = baseOf(file);
  /** @type {{ file: string, gated: boolean }[]} */
  const children = [];
  /** @type {string[]} */
  let attributes = [];
  for (const line of linesOf(tree, file)) {
    const text = line.trim();
    if (text.startsWith("#[")) {
      attributes.push(text);
      continue;
    }
    if (text.startsWith("//")) continue;
    const name = DECLARED.exec(text)?.[1];
    const child = [`${base}/${name}.rs`, `${base}/${name}/mod.rs`].find(
      (candidate) => name !== undefined && tree.has(candidate),
    );
    if (child)
      children.push({
        file: child,
        gated: attributes.some((a) => GATE.test(a)),
      });
    attributes = [];
  }
  return children;
}

/**
 * Clasifica los archivos Rust de cada crate siguiendo sus declaraciones `mod`.
 * @param {Tree} tree
 * @returns {Modules}
 */
export function classify(tree) {
  /** @type {Map<string, boolean>} */
  const seen = new Map();
  const pending = sourceRoots(tree)
    .flatMap((root) => ENTRIES.map((entry) => `${root}/${entry}`))
    .filter((file) => tree.has(file))
    .map((file) => ({ file, gated: false }));
  for (let next = pending.pop(); next; next = pending.pop()) {
    if (seen.has(next.file)) continue;
    seen.set(next.file, next.gated);
    for (const child of childrenOf(tree, next.file))
      pending.push({ file: child.file, gated: next.gated || child.gated });
  }
  const files = [...seen.keys()].sort();
  return {
    production: files.filter((file) => seen.get(file) === false),
    gated: files.filter((file) => seen.get(file) === true),
    orphans: [...tree.keys()]
      .filter((file) => SOURCE.test(file) && !seen.has(file))
      .sort(),
  };
}

const PREFIXES = {
  domain: "crates/protocol/src/",
  application: "crates/app/src/",
  adapters: "crates/store/src/",
  presentation: "crates/desktop/src/",
  composition: "src-tauri/src/",
};

/**
 * Reparte los archivos de producción por capas.
 * @param {string[]} production
 * @returns {Layers}
 */
export function layersOf(production) {
  /** @param {string} prefix */
  const under = (prefix) => production.filter((f) => f.startsWith(prefix));
  const domain = under(PREFIXES.domain);
  const application = under(PREFIXES.application);
  const adapters = under(PREFIXES.adapters);
  const presentation = under(PREFIXES.presentation);
  return {
    domain,
    application,
    adapters,
    presentation,
    composition: under(PREFIXES.composition),
    inner: [...domain, ...application, ...presentation],
    outer: [...application, ...adapters, ...presentation],
  };
}

/**
 * Las medidas cuentan incumplimientos en listas de archivos: una lista vacía cumpliría todo.
 * Aquí se exige que cada capa tenga producción y que no queden archivos sin declarar.
 * @param {Modules} modules
 * @returns {Measure[]}
 */
export function structure(modules) {
  const layers = layersOf(modules.production);
  const empty = Object.entries(PREFIXES)
    .filter(
      ([layer]) =>
        layers[/** @type {keyof typeof PREFIXES} */ (layer)].length === 0,
    )
    .map(([, prefix]) => `${prefix}: ningún archivo de producción`);
  return [
    measure("C2", "Capas sin archivos de producción que medir", empty),
    measure("C2", "Archivos Rust que ningún módulo declara", modules.orphans),
  ];
}
