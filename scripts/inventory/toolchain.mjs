import { readFile } from "node:fs/promises";
import { join } from "node:path";
import { sha256 } from "../lib/hash.mjs";
import { capture } from "../lib/process.mjs";
import { hostOf, releaseOf } from "./parse.mjs";

/**
 * @import { Component, Edge, Toolchain } from "./types.mjs"
 */

const TOOL_SCOPE = Object.freeze({
  name: "sealedlines:hash-scope",
  value: "SHA-256 del ejecutable usado en esta compilación",
});

/**
 * Nombre de archivo de un ejecutable en una plataforma: en Windows lleva `.exe`.
 * @param {string} name Nombre de la herramienta.
 * @param {string} platform Plataforma de Node.
 * @returns {string} Nombre del archivo dentro de su carpeta `bin`.
 */
export const executableName = (name, platform) =>
  platform === "win32" ? `${name}.exe` : name;

/**
 * Cadenas de herramientas en uso: destino, versiones y huella de los ejecutables.
 * @returns {Promise<Toolchain>} Datos del Rust fijado y del Node que ejecuta este script.
 */
export async function readToolchain() {
  const verbose = capture("rustc", ["-vV"]);
  const rustc = join(
    capture("rustc", ["--print", "sysroot"]),
    "bin",
    executableName("rustc", process.platform),
  );
  return {
    host: hostOf(verbose),
    rust: {
      version: releaseOf(verbose),
      sha256: sha256(await readFile(rustc)),
    },
    node: {
      version: process.versions.node,
      sha256: sha256(await readFile(process.execPath)),
    },
  };
}

/**
 * @param {string} ref
 * @param {Toolchain} toolchain
 * @returns {Component}
 */
const rustComponent = (ref, toolchain) => ({
  type: "application",
  "bom-ref": ref,
  supplier: {
    name: "The Rust Project Developers",
    url: ["https://www.rust-lang.org/"],
  },
  name: "rust",
  version: toolchain.rust.version,
  description:
    "Compilador y biblioteca estándar con los que se compilan y enlazan todos los crates",
  purl: ref,
  scope: "required",
  hashes: [{ alg: "SHA-256", content: toolchain.rust.sha256 }],
  licenses: [{ expression: "MIT OR Apache-2.0" }],
  properties: [
    { name: "sealedlines:phase", value: "build" },
    { name: "sealedlines:target", value: toolchain.host },
    TOOL_SCOPE,
  ],
  externalReferences: [
    { type: "vcs", url: "https://github.com/rust-lang/rust" },
    { type: "website", url: "https://www.rust-lang.org/" },
  ],
});

/**
 * @param {string} ref
 * @param {Toolchain} toolchain
 * @returns {Component}
 */
const nodeComponent = (ref, toolchain) => ({
  type: "platform",
  "bom-ref": ref,
  supplier: { name: "OpenJS Foundation", url: ["https://nodejs.org/"] },
  name: "node",
  version: toolchain.node.version,
  description:
    "Entorno con el que se ejecutan las herramientas de compilación de la interfaz",
  purl: ref,
  scope: "optional",
  hashes: [{ alg: "SHA-256", content: toolchain.node.sha256 }],
  licenses: [{ expression: "MIT" }],
  properties: [{ name: "sealedlines:phase", value: "development" }, TOOL_SCOPE],
  externalReferences: [
    { type: "vcs", url: "https://github.com/nodejs/node" },
    { type: "website", url: "https://nodejs.org/" },
  ],
});

/**
 * Componentes de las dos cadenas de herramientas, que forman parte de lo que se compila:
 * cada crate se compila y enlaza con el Rust fijado y cada herramienta npm se ejecuta con
 * el Node en uso. La huella es la del ejecutable realmente utilizado.
 * @param {Toolchain} toolchain Datos de {@link readToolchain}.
 * @returns {{ refs: { rust: string, node: string }, components: Component[], edges: Edge[] }}
 *   Referencias, componentes y aristas del inventario.
 */
export function toolComponents(toolchain) {
  const refs = {
    rust: `pkg:generic/rust@${toolchain.rust.version}`,
    node: `pkg:generic/node@${toolchain.node.version}`,
  };
  return {
    refs,
    components: [
      rustComponent(refs.rust, toolchain),
      nodeComponent(refs.node, toolchain),
    ],
    edges: [[refs.rust], [refs.node]],
  };
}
