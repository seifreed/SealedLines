// Paridad de dependencias: la línea de órdenes se instala con `verify/package-lock.json` y la
// página publicada se construye con el `package-lock.json` de la raíz. Las dos deben resolver las
// bibliotecas del verificador, y todo lo que estas arrastran, a los mismos paquetes.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { test } from "node:test";
import { isRecord } from "../guards.mjs";
import { VERIFY_DIR } from "./support.mjs";

/**
 * Entradas `packages` de un `package-lock.json`, por ruta de instalación.
 * @typedef {Record<string, unknown>} Packages
 */

const ROOT = new URL("../", VERIFY_DIR);
/** Campos de un paquete instalado que nombran lo que necesita en ejecución. */
const REQUIRED = ["dependencies"];
const OPTIONAL = ["optionalDependencies", "peerDependencies"];

/**
 * @param {unknown} value
 * @param {string} what
 * @returns {Record<string, unknown>}
 */
function record(value, what) {
  assert.ok(isRecord(value), `${what} debe ser un objeto`);
  return value;
}

/**
 * @param {string} path Ruta de un JSON desde la raíz del repositorio.
 * @returns {Promise<Record<string, unknown>>}
 */
const json = async (path) =>
  record(JSON.parse(await readFile(new URL(path, ROOT), "utf8")), path);

/**
 * Nombres que declara un campo de dependencias; ninguno si el campo no existe.
 * @param {Record<string, unknown>} manifest
 * @param {string} field
 * @returns {Record<string, unknown>}
 */
const declared = (manifest, field) =>
  manifest[field] === undefined ? {} : record(manifest[field], field);

/**
 * Ruta en la que Node encuentra un paquete pedido desde otro: la carpeta `node_modules` más
 * cercana, subiendo desde quien lo pide.
 * @param {Packages} packages
 * @param {string} from Ruta de instalación de quien lo pide; vacía para el proyecto.
 * @param {string} name
 * @returns {string | null}
 */
function installedAt(packages, from, name) {
  for (let base = from; ;) {
    const path = `${base && `${base}/`}node_modules/${name}`;
    if (Object.hasOwn(packages, path)) return path;
    if (!base) return null;
    base = base.slice(0, base.lastIndexOf("node_modules/")).replace(/\/$/, "");
  }
}

/**
 * Paquetes que un archivo de bloqueo instala para unas dependencias directas y todo lo que
 * arrastran, como `nombre@versión integridad`. No depende de dónde quede cada uno en el árbol.
 * @param {Record<string, unknown>} lock
 * @param {string[]} names Dependencias directas.
 * @returns {string[]} Ordenados y sin repetir.
 */
function installed(lock, names) {
  const packages = record(lock.packages, "packages");
  /** @type {Set<string>} */
  const seen = new Set();
  /** @type {Set<string>} */
  const found = new Set();
  /**
   * @param {string} from
   * @param {string} name
   * @param {boolean} required
   */
  const visit = (from, name, required) => {
    const path = installedAt(packages, from, name);
    if (path === null) {
      assert.ok(!required, `${name} no está en el archivo de bloqueo`);
      return;
    }
    if (seen.has(path)) return;
    seen.add(path);
    const entry = record(packages[path], path);
    found.add(`${name}@${String(entry.version)} ${String(entry.integrity)}`);
    for (const field of REQUIRED)
      for (const child of Object.keys(declared(entry, field)))
        visit(path, child, true);
    for (const field of OPTIONAL)
      for (const child of Object.keys(declared(entry, field)))
        visit(path, child, false);
  };
  for (const name of names) visit("", name, true);
  return [...found].sort();
}

test("dependencias: la raíz declara las del verificador con la misma versión", async () => {
  const verify = declared(await json("verify/package.json"), "dependencies");
  const root = await json("package.json");
  const available = {
    ...declared(root, "devDependencies"),
    ...declared(root, "dependencies"),
  };
  assert.notDeepEqual(Object.keys(verify), []);
  for (const [name, version] of Object.entries(verify))
    assert.equal(available[name], version, `${name} en package.json`);
});

test("dependencias: los dos archivos de bloqueo instalan los mismos paquetes para el verificador", async () => {
  const names = Object.keys(
    declared(await json("verify/package.json"), "dependencies"),
  );
  const own = await json("verify/package-lock.json");
  const root = await json("package-lock.json");
  const expected = installed(own, names);
  assert.ok(expected.length >= names.length);
  assert.deepEqual(installed(root, names), expected);

  // La medida distingue: otra versión de una dependencia indirecta, aun con la misma ruta, difiere.
  const drifted = structuredClone(root);
  const packages = record(drifted.packages, "packages");
  const indirect = record(packages["node_modules/zod"], "zod");
  indirect.version = "0.0.0";
  assert.notDeepEqual(installed(drifted, names), expected);
  // Y sigue una copia anidada, que es como npm guarda dos versiones del mismo paquete.
  const nested = structuredClone(root);
  record(nested.packages, "packages")[
    "node_modules/@owf/identity-common/node_modules/zod"
  ] = indirect;
  assert.notDeepEqual(installed(nested, names), expected);
});
