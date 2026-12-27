// La orden `inventory.mjs` entera sobre un repositorio sintético, con `rustc`, `cargo` y `git`
// sustituidos: qué lanza, qué escribe en `artifacts/` y cómo queda el documento.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { test } from "node:test";
import {
  APP,
  HOST,
  REPOSITORY,
  REVISION,
  fixture,
  hex,
  treeDigest,
} from "./inventory-fixture.mjs";
import { inventoryOf } from "./inventory-testing.mjs";
import { POSIX } from "./testing.mjs";

const RULE = "=".repeat(72);
const NODE = `pkg:generic/node@${process.versions.node}`;
const RUST = "pkg:generic/rust@1.0.0";
const LOCAL = `${APP}#crates/local`;
const ICON = `${APP}#src-tauri/icons/source.svg`;
const OPENSSL = "pkg:cargo/openssl-src@300.1.0+3.1.0";
const SQLCIPHER = "pkg:cargo/sqlcipher-src@0.1.0+sqlcipher-4.1.0-sqlite-3.2.0";
const LAUNCHED = [
  "rustc -vV",
  "rustc --print sysroot",
  `cargo metadata --locked --format-version 1 --filter-platform ${HOST}`,
  "git rev-parse HEAD",
  "git show -s --format=%ct HEAD",
];
const PROJECT = {
  supplier: {
    name: "Ana Ficticia",
    url: [REPOSITORY],
    contact: [{ name: "Ana Ficticia", email: "ana@example.invalid" }],
  },
  authors: [{ name: "Ana Ficticia", email: "ana@example.invalid" }],
};
const TREE =
  "SHA-256 de la lista ordenada «ruta SHA-256» de los archivos del directorio de fuentes";

/**
 * @template T
 * @param {T | null | undefined} value
 * @returns {T}
 */
function must(value) {
  assert.ok(value !== null && value !== undefined);
  return value;
}

// Una sola ejecución sobre el repositorio sin alterar, para todas las pruebas de este archivo.
const staged = fixture();
const done = POSIX ? await inventoryOf(staged) : null;
const bom = () => JSON.parse(must(must(done).bom));

test(
  "inventory.mjs lanza rustc, cargo y git, y resume lo inventariado",
  { skip: !POSIX },
  () => {
    const { status, stdout, stderr, log } = must(done);
    assert.equal(stderr, "");
    assert.equal(status, 0);
    assert.equal(
      stdout,
      `Inventario ${HOST}: 22 componentes; 4 declaraciones/textos pendientes de revisión. No contiene rutas personales.\n`,
    );
    assert.deepEqual(log, LAUNCHED);
  },
);

test(
  "la revisión de licencias lista lo que no declara o no trae su texto",
  { skip: !POSIX },
  () => {
    const text = must(must(done).review);
    const review = JSON.parse(text);
    const installed =
      "declaración o texto de licencia no disponible en la instalación";
    assert.deepEqual(review, {
      target: HOST,
      components: 22,
      missing: [
        {
          name: "sin-texto",
          version: "1.0.0",
          phase: "build",
          reason: "sin texto de licencia incluido en el paquete",
        },
        {
          name: "sin-licencia",
          version: "1.0.0",
          phase: "development",
          reason: "sin expresión declarada",
        },
        { name: "c", version: "3.0.0", phase: "runtime", reason: installed },
        {
          name: "este-sistema",
          version: "1.0.0",
          phase: "runtime",
          reason: installed,
        },
      ],
    });
    assert.equal(text, `${JSON.stringify(review, null, 2)}\n`);
  },
);

test(
  "los avisos de terceros agrupan cada texto con los componentes que lo traen",
  { skip: !POSIX },
  () => {
    /** @type {[components: string[], text: string][]} */
    const sections = [
      [
        [
          "@rolldown/binding-ficticio@5.0.0 (avisos del proveedor rolldown): LICENSE",
          "rolldown@5.0.0: LICENSE",
        ],
        "Licencia de rolldown\n",
      ],
      [["@tauri-apps/cli-ficticio@6.0.0: LICENSE"], "Licencia del binario\n"],
      [["a@1.0.0: LICENSE", "real@4.0.0: LICENSE"], "Licencia de a\n"],
      [["b@2.0.0: license.txt"], "Licencia de b\n"],
      [["este-sistema@1.0.0: LICENCE"], "Licencia de este sistema\n"],
      [
        ["local@0.2.0: LICENSE", "sealedlines@0.1.0: LICENSE"],
        "Licencia ficticia del proyecto\n",
      ],
      [["openssl-src@300.1.0+3.1.0: openssl/NOTICE"], "Aviso de OpenSSL\n"],
      [["presente@1.0.0: NOTICE"], "Aviso de presente\n"],
      // El orden es el alfabético de la configuración regional: «https» va antes que «LICENSE».
      [
        [
          "publicado@2.0.0: https://example.invalid/publicado/NOTICE",
          "suplementado@0.3.0: https://example.invalid/suplementado/LICENSE",
        ],
        "Aviso suplementario ficticio\n",
      ],
      [["publicado@2.0.0: LICENSE-MIT"], "Licencia MIT ficticia\n"],
      [["sin-licencia@1.0.0: COPYING"], "Copia ficticia\n"],
      [
        [
          "sqlcipher-src@0.1.0+sqlcipher-4.1.0-sqlite-3.2.0: a/b/c/d/LICENSE.md",
        ],
        "Licencia de SQLCipher\n",
      ],
    ];
    assert.equal(
      must(done).licenses,
      "SealedLines · Avisos y licencias de dependencias\nSe incluyen también componentes de desarrollo y compilación. Consulte el inventario de este destino.\n\n" +
        sections
          .map(
            ([components, text]) =>
              `${RULE}\n${components.join("\n")}\n${RULE}\n${text}`,
          )
          .join("\n\n"),
    );
  },
);

test(
  "el documento es CycloneDX 1.6, con dos espacios de sangría y salto final",
  { skip: !POSIX },
  () => {
    const document = bom();
    assert.equal(must(done).bom, `${JSON.stringify(document, null, 2)}\n`);
    const { metadata, components, dependencies, ...rest } = document;
    assert.equal(typeof metadata, "object");
    assert.equal(components.length, 22);
    assert.equal(dependencies.length, 23);
    assert.deepEqual(rest, {
      bomFormat: "CycloneDX",
      specVersion: "1.6",
      serialNumber: document.serialNumber,
      version: 1,
      compositions: [{ aggregate: "incomplete", assemblies: [APP] }],
    });
    const serial = hex(`${REVISION} ${HOST}`);
    assert.equal(
      document.serialNumber,
      `urn:uuid:${serial.slice(0, 8)}-${serial.slice(8, 12)}-5${serial.slice(13, 16)}-8${serial.slice(17, 20)}-${serial.slice(20, 32)}`,
    );
  },
);

test(
  "los metadatos describen el producto en la revisión compilada y la herramienta",
  { skip: !POSIX },
  () => {
    const product = {
      type: "application",
      "bom-ref": APP,
      ...PROJECT,
      name: "SealedLines",
      version: "0.1.0",
      purl: APP,
      hashes: [
        {
          alg: "SHA-256",
          content: treeDigest(staged.files, "src-tauri", [
            "Cargo.toml",
            "icons/source.svg",
            "src/main.rs",
          ]),
        },
      ],
      licenses: [{ expression: "MIT" }],
      properties: [
        {
          name: "sealedlines:hash-scope",
          value: `${TREE} (src-tauri, sin lo generado)`,
        },
      ],
      externalReferences: [
        { type: "vcs", url: REPOSITORY },
        { type: "security-contact", url: `${REPOSITORY}/security/policy` },
        { type: "advisories", url: `${REPOSITORY}/security/advisories` },
      ],
    };
    assert.deepEqual(bom().metadata, {
      timestamp: "1970-01-02T00:00:00.000Z",
      lifecycles: [{ phase: "build" }],
      tools: {
        components: [
          {
            type: "application",
            ...PROJECT,
            name: "sealedlines-inventory",
            version: "0.1.0",
            description:
              "scripts/inventory.mjs: inventario a partir de cargo metadata, Cargo.lock y package-lock.json",
          },
        ],
      },
      ...PROJECT,
      manufacturer: PROJECT.supplier,
      component: product,
      properties: [
        { name: "sealedlines:revision", value: REVISION },
        { name: "sealedlines:target", value: HOST },
        {
          name: "sealedlines:scope",
          value:
            "Grafo de compilación de este destino, incluidos desarrollo y construcción; no prueba de redistribución de cada componente",
        },
      ],
    });
  },
);

test(
  "las dependencias unen crates, fuentes nativas, paquetes npm, herramientas e icono",
  { skip: !POSIX },
  () => {
    /** @type {[ref: string, dependsOn: string[]][]} */
    const expected = [
      [OPENSSL, ["pkg:generic/openssl@3.1.0", RUST]],
      ["pkg:cargo/publicado@2.0.0", [RUST]],
      ["pkg:cargo/sin-licencia@1.0.0", ["pkg:cargo/publicado@2.0.0", RUST]],
      ["pkg:cargo/sin-texto@1.0.0", [RUST]],
      [
        SQLCIPHER,
        [
          OPENSSL,
          RUST,
          "pkg:generic/sqlcipher@4.1.0",
          "pkg:generic/sqlite@3.2.0",
        ],
      ],
      ["pkg:cargo/suplementado@0.3.0", [RUST]],
      [NODE, []],
      ["pkg:generic/openssl@3.1.0", []],
      [RUST, []],
      [
        "pkg:generic/sqlcipher@4.1.0",
        ["pkg:generic/openssl@3.1.0", "pkg:generic/sqlite@3.2.0"],
      ],
      ["pkg:generic/sqlite@3.2.0", []],
      [
        APP,
        [
          OPENSSL,
          "pkg:cargo/sin-licencia@1.0.0",
          "pkg:cargo/sin-texto@1.0.0",
          SQLCIPHER,
          "pkg:cargo/suplementado@0.3.0",
          RUST,
          LOCAL,
          ICON,
          "pkg:npm/%40rolldown/binding-ficticio@5.0.0",
          "pkg:npm/a@1.0.0",
          "pkg:npm/b@2.0.0",
        ],
      ],
      [LOCAL, ["pkg:cargo/publicado@2.0.0", RUST]],
      [ICON, []],
      ["pkg:npm/%40rolldown/binding-ficticio@5.0.0", [NODE]],
      ["pkg:npm/%40tauri-apps/cli-ficticio@6.0.0", [NODE]],
      ["pkg:npm/a@1.0.0", ["pkg:npm/c@3.0.0", "pkg:npm/presente@1.0.0"]],
      ["pkg:npm/b@2.0.0", [NODE]],
      ["pkg:npm/c@3.0.0", []],
      ["pkg:npm/este-sistema@1.0.0", []],
      ["pkg:npm/presente@1.0.0", []],
      ["pkg:npm/real@4.0.0", []],
      ["pkg:npm/rolldown@5.0.0", [NODE]],
    ];
    assert.deepEqual(
      bom().dependencies,
      expected.map(([ref, dependsOn]) => ({ ref, dependsOn })),
    );
  },
);

test(
  "la revisión y la fecha se toman del entorno si vienen dadas, sin preguntar a git",
  { skip: !POSIX },
  async () => {
    const given = await inventoryOf(fixture(), [], {
      SEALEDLINES_REVISION: "otra-revision",
      SOURCE_DATE_EPOCH: "172800",
    });
    assert.equal(given.status, 0, given.stderr);
    assert.deepEqual(given.log, LAUNCHED.slice(0, 3));
    const document = JSON.parse(must(given.bom));
    assert.equal(document.metadata.timestamp, "1970-01-03T00:00:00.000Z");
    assert.equal(
      document.metadata.component["bom-ref"],
      "pkg:github/ejemplo/sintetico@otra-revision",
    );
    assert.deepEqual(document.metadata.properties[0], {
      name: "sealedlines:revision",
      value: "otra-revision",
    });
    // Declaradas vacías cuentan como no declaradas: se pregunta a git.
    const empty = await inventoryOf(fixture(), [], {
      SEALEDLINES_REVISION: "",
      SOURCE_DATE_EPOCH: "",
    });
    assert.deepEqual(empty.log, LAUNCHED);
    assert.equal(empty.bom, must(done).bom);
  },
);

test(
  "inventory.mjs no admite argumentos: con uno desconocido no lanza ni escribe nada",
  { skip: !POSIX },
  async () => {
    const unknown = await inventoryOf(fixture(), ["--todo"]);
    assert.equal(unknown.status, 2);
    assert.equal(unknown.stdout, "");
    assert.equal(
      unknown.stderr,
      "Opción desconocida: --todo. Uso: inventory.mjs\n",
    );
    assert.deepEqual(unknown.log, []);
    assert.deepEqual(
      [unknown.bom, unknown.review, unknown.licenses],
      [null, null, null],
    );
  },
);

test(
  "el ejecutable de Node inventariado es el que ejecuta la orden",
  { skip: !POSIX },
  async () => {
    const node = bom().components.find(
      (/** @type {{ "bom-ref": string }} */ c) => c["bom-ref"] === NODE,
    );
    assert.deepEqual(node.hashes, [
      { alg: "SHA-256", content: hex(await readFile(process.execPath)) },
    ]);
  },
);
