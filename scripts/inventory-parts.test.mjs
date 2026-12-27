// Cada componente del documento que `inventory.mjs` escribe para el repositorio sintético:
// crates, paquetes npm, fuentes nativas, cadenas de herramientas e icono, campo a campo.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { test } from "node:test";
import {
  APP,
  CHECKSUMS,
  HOST,
  REPOSITORY,
  RUSTC,
  fixture,
  hex,
  treeDigest,
} from "./inventory-fixture.mjs";
import { inventoryOf } from "./inventory-testing.mjs";
import { POSIX } from "./testing.mjs";

const TREE = {
  name: "sealedlines:hash-scope",
  value:
    "SHA-256 de la lista ordenada «ruta SHA-256» de los archivos del directorio de fuentes",
};
const TOOL = {
  name: "sealedlines:hash-scope",
  value: "SHA-256 del ejecutable usado en esta compilación",
};
const WRAPPED = {
  name: "sealedlines:hash-scope",
  value: "SHA-256 del .crate del envoltorio que contiene estas fuentes",
};

/** @param {string} content */
const sha = (content) => [{ alg: "SHA-256", content }];
/** @param {string} value */
const phase = (value) => ({ name: "sealedlines:phase", value });
/** @param {string} name */
const download = (name, version = "1.0.0") => ({
  type: "distribution",
  url: `https://crates.io/api/v1/crates/${name}/${version}/download`,
});

/**
 * Lo común de un componente de tipo biblioteca; lo demás lo dice cada caso.
 * @param {string} ref
 * @param {string} name
 * @param {string} version
 * @param {Record<string, unknown>} rest
 */
const library = (ref, name, version, rest) => ({
  type: "library",
  "bom-ref": ref,
  name,
  version,
  purl: ref,
  ...rest,
});

const staged = fixture();
const done = POSIX ? await inventoryOf(staged) : null;
/** @returns {Record<string, unknown>[]} */
const components = () => {
  assert.ok(done?.bom, done?.stderr);
  return JSON.parse(done.bom).components;
};
/**
 * El componente con esa referencia.
 * @param {string} ref
 */
const component = (ref) => components().find((c) => c["bom-ref"] === ref);

const MIT = [{ expression: "MIT" }];
const NODE = process.versions.node;
const OPENSSL_SRC = "300.1.0+3.1.0";
const SQLCIPHER_VERSION = "0.1.0+sqlcipher-4.1.0-sqlite-3.2.0";
const PROJECT = {
  supplier: {
    name: "Ana Ficticia",
    url: [REPOSITORY],
    contact: [{ name: "Ana Ficticia", email: "ana@example.invalid" }],
  },
  authors: [{ name: "Ana Ficticia", email: "ana@example.invalid" }],
};

/**
 * Crate publicado: su huella es la de Cargo.lock.
 * @param {keyof typeof CHECKSUMS} name
 * @param {string} version
 * @param {Record<string, unknown>} rest
 */
const published = (name, version, rest) =>
  library(`pkg:cargo/${name}@${version}`, name, version, {
    scope: "required",
    hashes: sha(CHECKSUMS[name]),
    licenses: MIT,
    properties: [phase("runtime")],
    externalReferences: [download(name, version)],
    ...rest,
  });

/**
 * Paquete npm de ejecución sin más datos que su entrada de bloqueo.
 * @param {string} name
 * @param {string} version
 * @param {Record<string, unknown>} [rest]
 */
const npm = (name, version, rest = {}) => {
  const ref = `pkg:npm/${name.replace("@", "%40")}@${version}`;
  return library(ref, name, version, {
    scope: "required",
    hashes: [],
    licenses: MIT,
    properties: [phase("runtime")],
    externalReferences: [],
    ...rest,
  });
};
const DEVELOPMENT = { scope: "optional", properties: [phase("development")] };

/**
 * Biblioteca nativa: su huella es la del `.crate` del envoltorio.
 * @param {[name: string, version: string, license: string]} native
 * @param {[supplier: string, url: string]} origin
 * @param {[wrapper: keyof typeof CHECKSUMS, version: string]} wrapper
 */
const native = ([name, version, license], [supplier, url], wrapper) =>
  library(`pkg:generic/${name.toLowerCase()}@${version}`, name, version, {
    supplier: { name: supplier, url: [url] },
    scope: "required",
    hashes: sha(CHECKSUMS[wrapper[0]]),
    licenses: [{ license: { id: license } }],
    properties: [
      { name: "sealedlines:embedded-source", value: wrapper.join("@") },
      WRAPPED,
    ],
    externalReferences: [{ type: "website", url }],
  });

test(
  "los componentes salen sin repetir y ordenados por referencia",
  { skip: !POSIX },
  () => {
    assert.deepEqual(
      components().map((c) => c["bom-ref"]),
      [
        `pkg:cargo/openssl-src@${OPENSSL_SRC}`,
        "pkg:cargo/publicado@2.0.0",
        "pkg:cargo/sin-licencia@1.0.0",
        "pkg:cargo/sin-texto@1.0.0",
        `pkg:cargo/sqlcipher-src@${SQLCIPHER_VERSION}`,
        "pkg:cargo/suplementado@0.3.0",
        `pkg:generic/node@${NODE}`,
        "pkg:generic/openssl@3.1.0",
        "pkg:generic/rust@1.0.0",
        "pkg:generic/sqlcipher@4.1.0",
        "pkg:generic/sqlite@3.2.0",
        `${APP}#crates/local`,
        `${APP}#src-tauri/icons/source.svg`,
        "pkg:npm/%40rolldown/binding-ficticio@5.0.0",
        "pkg:npm/%40tauri-apps/cli-ficticio@6.0.0",
        "pkg:npm/a@1.0.0",
        "pkg:npm/b@2.0.0",
        "pkg:npm/c@3.0.0",
        "pkg:npm/este-sistema@1.0.0",
        "pkg:npm/presente@1.0.0",
        "pkg:npm/real@4.0.0",
        "pkg:npm/rolldown@5.0.0",
      ],
    );
  },
);

test(
  "cada crate publicado lleva la huella de Cargo.lock, su fase y lo que declara",
  { skip: !POSIX },
  () => {
    assert.deepEqual(
      component("pkg:cargo/publicado@2.0.0"),
      published("publicado", "2.0.0", {
        supplier: {
          name: "Luis Ficticio",
          url: ["https://github.com/cuenta/publicado"],
        },
        authors: [{ name: "Luis Ficticio" }],
        description: "Crate publicado",
        licenses: [{ expression: "MIT OR Apache-2.0" }],
        externalReferences: [
          { type: "vcs", url: "https://github.com/cuenta/publicado" },
          download("publicado", "2.0.0"),
        ],
      }),
    );
    assert.deepEqual(
      component("pkg:cargo/sin-licencia@1.0.0"),
      published("sin-licencia", "1.0.0", {
        scope: "optional",
        licenses: [],
        properties: [phase("development")],
      }),
    );
    assert.deepEqual(
      component("pkg:cargo/sin-texto@1.0.0"),
      published("sin-texto", "1.0.0", {
        scope: "optional",
        properties: [phase("build")],
      }),
    );
    assert.deepEqual(
      component(`pkg:cargo/openssl-src@${OPENSSL_SRC}`),
      published("openssl-src", OPENSSL_SRC, {
        licenses: [{ expression: "Apache-2.0" }],
      }),
    );
    assert.deepEqual(
      component(`pkg:cargo/sqlcipher-src@${SQLCIPHER_VERSION}`),
      published("sqlcipher-src", SQLCIPHER_VERSION, {
        licenses: [{ expression: "BSD-3-Clause" }],
      }),
    );
  },
);

test(
  "un crate sin huella publicada lleva la de su directorio, sin lo compilado",
  { skip: !POSIX },
  () => {
    const sources = ["Cargo.toml", "src/lib.rs"];
    assert.deepEqual(
      component("pkg:cargo/suplementado@0.3.0"),
      library("pkg:cargo/suplementado@0.3.0", "suplementado", "0.3.0", {
        scope: "required",
        hashes: sha(treeDigest(staged.files, "git/suplementado", sources)),
        licenses: MIT,
        properties: [phase("runtime"), TREE],
        externalReferences: [download("suplementado", "0.3.0")],
      }),
    );
    // El local se identifica por su ruta dentro del producto.
    assert.deepEqual(
      component(`${APP}#crates/local`),
      library(`${APP}#crates/local`, "local", "0.2.0", {
        scope: "required",
        hashes: sha(treeDigest(staged.files, "crates/local", sources)),
        licenses: MIT,
        properties: [phase("runtime"), TREE],
        externalReferences: [],
      }),
    );
    assert.deepEqual(component(`${APP}#src-tauri/icons/source.svg`), {
      type: "file",
      "bom-ref": `${APP}#src-tauri/icons/source.svg`,
      ...PROJECT,
      name: "Icono original de SealedLines",
      version: "0.1.0",
      purl: `${APP}#src-tauri/icons/source.svg`,
      scope: "required",
      hashes: sha(hex("<svg/>\n")),
      licenses: MIT,
    });
  },
);

test(
  "cada paquete npm instalado lleva su entrada de bloqueo y su manifiesto",
  { skip: !POSIX },
  () => {
    assert.deepEqual(
      components().filter((c) => String(c["bom-ref"]).startsWith("pkg:npm/")),
      [
        npm("@rolldown/binding-ficticio", "5.0.0", DEVELOPMENT),
        npm("@tauri-apps/cli-ficticio", "6.0.0", DEVELOPMENT),
        npm("a", "1.0.0", {
          supplier: {
            name: "Ana Ficticia",
            url: ["https://github.com/cuenta/a"],
          },
          authors: [{ name: "Ana Ficticia" }],
          description: "Paquete a",
          hashes: [{ alg: "SHA-512", content: hex("a") }],
          externalReferences: [
            { type: "vcs", url: "https://github.com/cuenta/a" },
            {
              type: "distribution",
              url: "https://registry.example.invalid/a.tgz",
            },
          ],
        }),
        npm("b", "2.0.0", {
          ...DEVELOPMENT,
          supplier: { name: "Luis" },
          authors: [{ name: "Luis" }],
        }),
        npm("c", "3.0.0", { licenses: [{ expression: "ISC" }] }),
        npm("este-sistema", "1.0.0", { licenses: [] }),
        npm("presente", "1.0.0"),
        npm("real", "4.0.0"),
        npm("rolldown", "5.0.0", DEVELOPMENT),
      ],
    );
  },
);

test(
  "las fuentes nativas llevan proveedor, licencia y la huella de su envoltorio",
  { skip: !POSIX },
  () => {
    /** @type {["sqlcipher-src", string]} */
    const sqlcipher = ["sqlcipher-src", SQLCIPHER_VERSION];
    assert.deepEqual(
      component("pkg:generic/sqlcipher@4.1.0"),
      native(
        ["SQLCipher", "4.1.0", "BSD-3-Clause"],
        ["Zetetic LLC", "https://www.zetetic.net/sqlcipher/"],
        sqlcipher,
      ),
    );
    assert.deepEqual(
      component("pkg:generic/sqlite@3.2.0"),
      native(
        ["SQLite", "3.2.0", "blessing"],
        ["SQLite Consortium", "https://www.sqlite.org/"],
        sqlcipher,
      ),
    );
    assert.deepEqual(
      component("pkg:generic/openssl@3.1.0"),
      native(
        ["OpenSSL", "3.1.0", "Apache-2.0"],
        ["OpenSSL Software Foundation", "https://www.openssl.org/"],
        ["openssl-src", OPENSSL_SRC],
      ),
    );
  },
);

test(
  "las dos cadenas de herramientas llevan la huella del ejecutable usado",
  { skip: !POSIX },
  async () => {
    assert.deepEqual(component("pkg:generic/rust@1.0.0"), {
      type: "application",
      "bom-ref": "pkg:generic/rust@1.0.0",
      supplier: {
        name: "The Rust Project Developers",
        url: ["https://www.rust-lang.org/"],
      },
      name: "rust",
      version: "1.0.0",
      description:
        "Compilador y biblioteca estándar con los que se compilan y enlazan todos los crates",
      purl: "pkg:generic/rust@1.0.0",
      scope: "required",
      hashes: sha(hex(RUSTC)),
      licenses: [{ expression: "MIT OR Apache-2.0" }],
      properties: [
        phase("build"),
        { name: "sealedlines:target", value: HOST },
        TOOL,
      ],
      externalReferences: [
        { type: "vcs", url: "https://github.com/rust-lang/rust" },
        { type: "website", url: "https://www.rust-lang.org/" },
      ],
    });
    assert.deepEqual(component(`pkg:generic/node@${NODE}`), {
      type: "platform",
      "bom-ref": `pkg:generic/node@${NODE}`,
      supplier: { name: "OpenJS Foundation", url: ["https://nodejs.org/"] },
      name: "node",
      version: NODE,
      description:
        "Entorno con el que se ejecutan las herramientas de compilación de la interfaz",
      purl: `pkg:generic/node@${NODE}`,
      scope: "optional",
      hashes: sha(hex(await readFile(process.execPath))),
      licenses: MIT,
      properties: [phase("development"), TOOL],
      externalReferences: [
        { type: "vcs", url: "https://github.com/nodejs/node" },
        { type: "website", url: "https://nodejs.org/" },
      ],
    });
  },
);
