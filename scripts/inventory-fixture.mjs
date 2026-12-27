// Repositorio sintético de las pruebas del inventario; ningún script lo importa. Paquetes de
// Cargo y de npm inventados, con sus licencias, tal como los verían `cargo metadata`, los
// archivos de bloqueo y las carpetas instaladas.
import { createHash } from "node:crypto";

/**
 * SHA-256 en hexadecimal, calculado aquí y no con el módulo que se prueba.
 * @param {string | Uint8Array} data
 */
export const hex = (data) => createHash("sha256").update(data).digest("hex");

/**
 * Huella de un directorio tal como la define el inventario: SHA-256 de las líneas
 * «ruta SHA-256», en el orden dado.
 * @param {Record<string, string>} files Contenido de todos los archivos del repositorio.
 * @param {string} directory Directorio, desde la raíz.
 * @param {string[]} paths Rutas dentro del directorio, en orden de recorrido.
 */
export const treeDigest = (files, directory, paths) =>
  hex(
    paths
      .map((path) => `${path} ${hex(files[`${directory}/${path}`] ?? "")}`)
      .join("\n"),
  );

export const REVISION = "abc123ficticio";
export const APP = `pkg:github/ejemplo/sintetico@${REVISION}`;
export const REPOSITORY = "https://github.com/Ejemplo/Sintetico";
export const HOST = "x86_64-ficticio";
export const RUSTC = "binario ficticio de rustc\n";
export const SUPPLEMENT = "Aviso suplementario ficticio\n";
/** Huellas inventadas de los `.crate` publicados. */
export const CHECKSUMS = {
  publicado: "1".repeat(64),
  "sin-texto": "2".repeat(64),
  "sin-licencia": "3".repeat(64),
  "sqlcipher-src": "4".repeat(64),
  "openssl-src": "5".repeat(64),
};
const REGISTRY = "registry+https://example.invalid/index";

/**
 * @param {string} name
 * @param {string} version
 * @param {string} directory
 * @param {Record<string, unknown>} [more]
 */
const crate = (name, version, directory, more = {}) => ({
  id: `id-${name}`,
  name,
  version,
  source: REGISTRY,
  manifest_path: `${directory}/Cargo.toml`,
  authors: [],
  license: "MIT",
  ...more,
});

/**
 * @param {string} pkg
 * @param {string | null} [kind]
 */
const dep = (pkg, kind = null) => ({ pkg: `id-${pkg}`, dep_kinds: [{ kind }] });

/** Paquetes de `cargo metadata`, con rutas desde la raíz del repositorio sintético. */
const packages = () => [
  crate("sealedlines", "0.1.0", "src-tauri", {
    source: null,
    authors: ["Ana Ficticia <ana@example.invalid>"],
    repository: REPOSITORY,
    description: "Producto ficticio",
  }),
  crate("local", "0.2.0", "crates/local", { source: null }),
  crate("publicado", "2.0.0", "registry/publicado-2.0.0", {
    authors: ["Luis Ficticio <luis@example.invalid>"],
    repository: "https://github.com/cuenta/publicado.git",
    description: " Crate publicado \n",
    license: "MIT/Apache-2.0",
  }),
  // Su carpeta no está en el repositorio sintético: un paquete sin descargar no aporta avisos.
  crate("sin-texto", "1.0.0", "registry/sin-texto-1.0.0"),
  crate("sin-licencia", "1.0.0", "registry/sin-licencia-1.0.0", {
    license: null,
  }),
  crate("suplementado", "0.3.0", "git/suplementado", {
    source: "git+https://example.invalid/suplementado",
  }),
  crate(
    "sqlcipher-src",
    "0.1.0+sqlcipher-4.1.0-sqlite-3.2.0",
    "registry/sqlcipher-src-0.1.0",
    { license: "BSD-3-Clause" },
  ),
  crate("openssl-src", "300.1.0+3.1.0", "registry/openssl-src-300.1.0", {
    license: "Apache-2.0",
  }),
  crate("ajeno", "9.0.0", "registry/ajeno-9.0.0"),
];

const nodes = () => [
  {
    id: "id-sealedlines",
    deps: [
      dep("local"),
      dep("sin-texto", "build"),
      dep("sin-licencia", "dev"),
      dep("suplementado"),
      dep("sqlcipher-src"),
      dep("openssl-src"),
    ],
  },
  { id: "id-local", deps: [dep("publicado")] },
  // Depende de un paquete que el destino filtra: no figura en `packages`.
  { id: "id-publicado", deps: [dep("fantasma")] },
  { id: "id-sin-texto", deps: [] },
  { id: "id-sin-licencia", deps: [dep("publicado")] },
  { id: "id-suplementado", deps: [] },
  { id: "id-sqlcipher-src", deps: [dep("openssl-src")] },
  { id: "id-openssl-src", deps: [] },
  { id: "id-ajeno", deps: [] },
];

/** Archivos de los paquetes de Cargo y del propio proyecto. */
const cargoFiles = () => ({
  LICENSE: "Licencia ficticia del proyecto\n",
  "src-tauri/Cargo.toml": "[package]\n",
  "src-tauri/icons/source.svg": "<svg/>\n",
  "src-tauri/src/main.rs": "fn main() {}\n",
  "src-tauri/target/residuo": "no cuenta\n",
  "src-tauri/gen/generado": "no cuenta\n",
  "crates/local/Cargo.toml": "[package]\n",
  "crates/local/src/lib.rs": "// local\n",
  "crates/local/target/residuo": "no cuenta\n",
  "registry/publicado-2.0.0/Cargo.toml": "[package]\n",
  "registry/publicado-2.0.0/LICENSE-MIT": "Licencia MIT ficticia\n",
  "registry/publicado-2.0.0/README.md": "No es un aviso\n",
  "registry/publicado-2.0.0/src/LICENSE": "Demasiado dentro\n",
  "registry/sin-licencia-1.0.0/Cargo.toml": "[package]\n",
  "registry/sin-licencia-1.0.0/COPYING": "Copia ficticia\n",
  "git/suplementado/Cargo.toml": "[package]\n",
  "git/suplementado/src/lib.rs": "// suplementado\n",
  "git/suplementado/target/residuo": "no cuenta\n",
  "registry/sqlcipher-src-0.1.0/Cargo.toml": "[package]\n",
  "registry/sqlcipher-src-0.1.0/a/b/c/d/LICENSE.md": "Licencia de SQLCipher\n",
  "registry/sqlcipher-src-0.1.0/a/b/c/d/e/LICENSE": "Demasiado dentro\n",
  "registry/openssl-src-300.1.0/Cargo.toml": "[package]\n",
  "registry/openssl-src-300.1.0/openssl/NOTICE": "Aviso de OpenSSL\n",
  "registry/ajeno-9.0.0/Cargo.toml": "[package]\n",
  "registry/ajeno-9.0.0/LICENSE": "No se incluye\n",
  "docs/third-party/abc-LICENSE": SUPPLEMENT,
});

/** @param {Record<string, unknown>} manifest */
const json = (manifest) => JSON.stringify(manifest);

/** Archivos de los paquetes npm instalados. */
const npmFiles = () => ({
  "node_modules/a/package.json": json({
    author: "Ana Ficticia <ana@example.invalid>",
    repository: "github:cuenta/a",
    description: " Paquete a ",
  }),
  "node_modules/a/LICENSE": "Licencia de a\n",
  "node_modules/a/node_modules/c/package.json": json({}),
  "node_modules/b/package.json": json({ maintainers: [{ name: "Luis" }] }),
  "node_modules/b/license.txt": "Licencia de b\n",
  "node_modules/presente/package.json": json({}),
  "node_modules/presente/NOTICE": "Aviso de presente\n",
  "node_modules/archivo": "no es una carpeta\n",
  "node_modules/este-sistema/package.json": json({}),
  "node_modules/este-sistema/LICENCE": "Licencia de este sistema\n",
  "node_modules/alias/package.json": json({}),
  "node_modules/alias/LICENSE": "Licencia de a\n",
  "node_modules/@rolldown/binding-ficticio/package.json": json({}),
  "node_modules/rolldown/package.json": json({ version: "5.0.0" }),
  "node_modules/rolldown/LICENSE": "Licencia de rolldown\n",
  // Un binario con aviso propio no mira el de su proveedor, que aquí es de otra versión.
  "node_modules/@tauri-apps/cli-ficticio/package.json": json({}),
  "node_modules/@tauri-apps/cli-ficticio/LICENSE": "Licencia del binario\n",
  "node_modules/@tauri-apps/cli/package.json": json({ version: "9.9.9" }),
});

/** @param {string} name */
const integrity = (name) =>
  `sha512-${Buffer.from(hex(name), "hex").toString("base64")}`;

/** Sección `packages` de `package-lock.json`. */
const lockPackages = () => ({
  "": {
    name: "raiz",
    version: "1.0.0",
    dependencies: { a: "1" },
    devDependencies: { b: "2", "@rolldown/binding-ficticio": "5" },
  },
  "node_modules/a": {
    version: "1.0.0",
    license: "MIT",
    integrity: integrity("a"),
    resolved: "https://registry.example.invalid/a.tgz",
    dependencies: { c: "3" },
    optionalDependencies: { ausente: "1", presente: "1", "otro-sistema": "1" },
    devDependencies: { b: "2" },
  },
  "node_modules/a/node_modules/c": { version: "3.0.0", license: "ISC" },
  "node_modules/b": {
    version: "2.0.0",
    dev: true,
    license: "MIT",
    dependencies: { c: "0" },
  },
  "node_modules/c": { version: "0.0.1", os: ["plan9"], license: "MIT" },
  "node_modules/ausente": { version: "1.0.0", optional: true, license: "MIT" },
  "node_modules/presente": { version: "1.0.0", optional: true, license: "MIT" },
  "node_modules/archivo": { version: "1.0.0", optional: true, license: "MIT" },
  "node_modules/otro-sistema": { version: "1.0.0", os: ["plan9"] },
  "node_modules/otra-cpu": { version: "1.0.0", cpu: ["z80"] },
  "node_modules/este-sistema": {
    version: "1.0.0",
    os: ["plan9", process.platform],
    cpu: ["z80", process.arch],
  },
  "node_modules/alias": { name: "real", version: "4.0.0", license: "MIT" },
  "node_modules/@rolldown/binding-ficticio": {
    version: "5.0.0",
    dev: true,
    license: "MIT",
  },
  "node_modules/rolldown": { version: "5.0.0", dev: true, license: "MIT" },
  "node_modules/@tauri-apps/cli-ficticio": {
    version: "6.0.0",
    dev: true,
    license: "MIT",
  },
});

/**
 * Repositorio sintético completo, alterable antes de montarlo.
 * @returns {{ files: Record<string, string>, packages: ReturnType<typeof packages>, nodes: ReturnType<typeof nodes>, lock: Record<string, unknown>, sources: Record<string, unknown>, checksums: Record<string, string> }}
 */
export const fixture = () => ({
  files: { ...cargoFiles(), ...npmFiles() },
  packages: packages(),
  nodes: nodes(),
  lock: { lockfileVersion: 3, packages: lockPackages() },
  sources: {
    // Un aviso en el paquete y otro suplementario: cuentan los dos.
    "pkg:cargo/publicado@2.0.0": [
      {
        file: "abc-LICENSE",
        url: "https://example.invalid/publicado/NOTICE",
        sha256: hex(SUPPLEMENT),
      },
    ],
    "pkg:cargo/suplementado@0.3.0": [
      {
        file: "abc-LICENSE",
        url: "https://example.invalid/suplementado/LICENSE",
        sha256: hex(SUPPLEMENT),
      },
    ],
  },
  checksums: { ...CHECKSUMS },
});

/** @typedef {ReturnType<typeof fixture>} Fixture */
