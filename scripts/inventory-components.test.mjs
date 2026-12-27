import assert from "node:assert/strict";
import { test } from "node:test";
import { crateComponent, crateRef } from "./inventory/cargo.mjs";
import { dependencyList } from "./inventory/graph.mjs";
import { nativeComponents } from "./inventory/native.mjs";
import {
  noticeProvider,
  npmComponent,
  npmEdges,
  resolveNpm,
  upstreamOf,
} from "./inventory/npm.mjs";
import { toolComponents } from "./inventory/toolchain.mjs";
import { at, present } from "./testing.mjs";

/** @import { Phase } from "./inventory/types.mjs" */

// Todo el material es sintético: nombres, direcciones y huellas inventados para la prueba.
const HASH = "a".repeat(64);
const REPOSITORY = "https://github.com/Ejemplo/Sintetico";
const APP = "pkg:github/ejemplo/sintetico@r1";

const published = {
  id: "id-publicado",
  name: "publicado",
  version: "2.0.0",
  source: "registry+https://example.invalid",
  manifest_path: "/ficticio/publicado/Cargo.toml",
  authors: ["Ana Ficticia"],
  repository: `${REPOSITORY}.git`,
  description: " Descripción sintética \n",
  license: "MIT/Apache-2.0",
};
const hashes = [{ alg: "SHA-256", content: HASH }];

test("la referencia de un crate distingue raíz, publicado y local", () => {
  const p = published;
  assert.equal(crateRef(p, "id-raiz", APP), "pkg:cargo/publicado@2.0.0");
  assert.equal(crateRef(p, "id-publicado", APP), APP);
  const local = {
    ...p,
    source: null,
    manifest_path: "crates/local/Cargo.toml",
  };
  assert.equal(crateRef(local, "id-raiz", APP), `${APP}#crates/local`);
});

test("un crate se describe con lo que declara y la huella que le corresponde", () => {
  const p = published;
  assert.deepEqual(
    crateComponent({
      p,
      ref: "pkg:cargo/publicado@2.0.0",
      phase: "runtime",
      hashes,
      published: true,
    }),
    {
      type: "library",
      "bom-ref": "pkg:cargo/publicado@2.0.0",
      supplier: { name: "Ana Ficticia", url: [REPOSITORY] },
      authors: [{ name: "Ana Ficticia" }],
      name: "publicado",
      version: "2.0.0",
      description: "Descripción sintética",
      purl: "pkg:cargo/publicado@2.0.0",
      scope: "required",
      hashes,
      licenses: [{ expression: "MIT OR Apache-2.0" }],
      properties: [{ name: "sealedlines:phase", value: "runtime" }],
      externalReferences: [
        { type: "vcs", url: REPOSITORY },
        {
          type: "distribution",
          url: "https://crates.io/api/v1/crates/publicado/2.0.0/download",
        },
      ],
    },
  );
  const bare = crateComponent({
    p: {
      id: "id-local",
      name: "local",
      version: "0.1.0",
      source: null,
      manifest_path: "/ficticio/local/Cargo.toml",
    },
    ref: `${APP}#crates/local`,
    phase: "build",
    hashes,
    published: false,
  });
  assert.equal(bare.scope, "optional");
  assert.deepEqual(bare.licenses, []);
  assert.deepEqual(bare.externalReferences, []);
  assert.equal(at(bare.properties, 1, "name"), "sealedlines:hash-scope");
  assert.ok(!("supplier" in bare) && !("description" in bare));
});

test("los nombres npm se resuelven subiendo por los node_modules anidados", () => {
  const packages = {
    "": {},
    "node_modules/a": {},
    "node_modules/a/node_modules/b": {},
    "node_modules/b": {},
    "node_modules/@ambito/c": {},
  };
  assert.equal(
    resolveNpm(packages, "node_modules/a", "b"),
    "node_modules/a/node_modules/b",
  );
  assert.equal(
    resolveNpm(packages, "node_modules/a/node_modules/b", "@ambito/c"),
    "node_modules/@ambito/c",
  );
  assert.equal(resolveNpm(packages, "", "b"), "node_modules/b");
  assert.equal(resolveNpm(packages, "node_modules/a", "ausente"), null);
});

test("npm resuelve una dependencia en el node_modules de un paquete antecesor", () => {
  const packages = {
    "node_modules/a/node_modules/b/node_modules/c": {},
    "node_modules/a/node_modules/b/node_modules/shared": {},
  };
  assert.equal(
    resolveNpm(
      packages,
      "node_modules/a/node_modules/b/node_modules/c",
      "shared",
    ),
    "node_modules/a/node_modules/b/node_modules/shared",
  );
});

test("repositorio y proveedor de avisos de un paquete npm", () => {
  assert.equal(upstreamOf({}), null);
  assert.equal(
    upstreamOf({ repository: "github:cuenta/repo" }),
    "https://github.com/cuenta/repo",
  );
  assert.equal(
    upstreamOf({ repository: "cuenta/repo" }),
    "https://github.com/cuenta/repo",
  );
  assert.equal(
    upstreamOf({ repository: { url: "git+https://example.invalid/c/r.git" } }),
    "git+https://example.invalid/c/r.git",
  );
  assert.equal(noticeProvider("@tauri-apps/cli-ficticio"), "@tauri-apps/cli");
  assert.equal(noticeProvider("@rolldown/binding-ficticio"), "rolldown");
  assert.equal(noticeProvider("rolldown"), null);
});

test("un paquete npm se describe con su manifiesto y su entrada de bloqueo", () => {
  const value = Buffer.from("00ff", "hex").toString("base64");
  const entry = {
    version: "1.2.3",
    dev: true,
    integrity: `sha512-${value}`,
    license: "MIT",
    resolved: "https://registry.example.invalid/x.tgz",
  };
  const manifest = {
    author: { name: "Ana Ficticia" },
    maintainers: ["Luis <l@example.invalid>"],
    description: " Paquete sintético ",
    repository: "cuenta/repo",
  };
  assert.deepEqual(
    npmComponent({
      name: "@ambito/x",
      ref: "pkg:npm/%40ambito/x@1.2.3",
      entry,
      manifest,
    }),
    {
      type: "library",
      "bom-ref": "pkg:npm/%40ambito/x@1.2.3",
      supplier: {
        name: "Ana Ficticia",
        url: ["https://github.com/cuenta/repo"],
      },
      authors: [{ name: "Ana Ficticia" }, { name: "Luis" }],
      name: "@ambito/x",
      version: "1.2.3",
      description: "Paquete sintético",
      purl: "pkg:npm/%40ambito/x@1.2.3",
      scope: "optional",
      hashes: [{ alg: "SHA-512", content: "00ff" }],
      licenses: [{ expression: "MIT" }],
      properties: [{ name: "sealedlines:phase", value: "development" }],
      externalReferences: [
        { type: "vcs", url: "https://github.com/cuenta/repo" },
        { type: "distribution", url: "https://registry.example.invalid/x.tgz" },
      ],
    },
  );
  const bare = npmComponent({
    name: "y",
    ref: "pkg:npm/y@1.0.0",
    entry: { version: "1.0.0" },
    manifest: {},
  });
  assert.equal(bare.scope, "required");
  assert.deepEqual(bare.properties, [
    { name: "sealedlines:phase", value: "runtime" },
  ]);
  assert.deepEqual(
    [bare.hashes, bare.licenses, bare.externalReferences],
    [[], [], []],
  );
});

test("las aristas npm parten de la aplicación y omiten lo no instalado", () => {
  const packages = {
    "": { version: "1", dependencies: { a: "1" }, devDependencies: { b: "1" } },
    "node_modules/a": {
      version: "1",
      dependencies: { b: "1" },
      optionalDependencies: { otro: "1" },
      devDependencies: { c: "1" },
    },
    "node_modules/b": { version: "1" },
    "node_modules/otro": { version: "1" },
  };
  const refs = new Map([
    ["node_modules/a", "pkg:npm/a@1"],
    ["node_modules/b", "pkg:npm/b@1"],
  ]);
  assert.deepEqual(dependencyList(npmEdges(packages, refs, APP)), [
    { ref: APP, dependsOn: ["pkg:npm/a@1", "pkg:npm/b@1"] },
    { ref: "pkg:npm/a@1", dependsOn: ["pkg:npm/b@1"] },
    { ref: "pkg:npm/b@1", dependsOn: [] },
  ]);
});

// Envoltorios sintéticos de las fuentes nativas, con la huella del primero.
function nativeFixture() {
  const sqlcipher = {
    id: "s",
    name: "sqlcipher-src",
    version: "0.1.0+sqlcipher-4.1.0-sqlite-3.2.0",
  };
  const packages = [
    sqlcipher,
    { id: "o", name: "openssl-src", version: "300.1.0+3.1.0" },
  ];
  /** @type {Map<string, Phase>} */
  const phases = new Map([
    ["s", "runtime"],
    ["o", "runtime"],
  ]);
  const context = {
    packages,
    phases,
    refs: new Map([
      ["s", "pkg:cargo/s"],
      ["o", "pkg:cargo/o"],
    ]),
    checksums: new Map([[`sqlcipher-src@${sqlcipher.version}`, HASH]]),
  };
  return { sqlcipher, phases, context };
}

test("las fuentes nativas toman versión y huella de su envoltorio", () => {
  const { sqlcipher, phases, context } = nativeFixture();
  const { components, edges } = nativeComponents(context);
  assert.deepEqual(
    components.map((c) => c["bom-ref"]),
    [
      "pkg:generic/sqlcipher@4.1.0",
      "pkg:generic/sqlite@3.2.0",
      "pkg:generic/openssl@3.1.0",
    ],
  );
  assert.deepEqual(at(components, 1, "licenses"), [
    { license: { id: "blessing" } },
  ]);
  assert.deepEqual(at(components, 0, "hashes"), [
    { alg: "SHA-256", content: HASH },
  ]);
  assert.equal(
    at(components, 0, "properties", 0, "value"),
    `sqlcipher-src@${sqlcipher.version}`,
  );
  assert.deepEqual(dependencyList(edges), [
    { ref: "pkg:cargo/o", dependsOn: ["pkg:generic/openssl@3.1.0"] },
    {
      ref: "pkg:cargo/s",
      dependsOn: ["pkg:generic/sqlcipher@4.1.0", "pkg:generic/sqlite@3.2.0"],
    },
    { ref: "pkg:generic/openssl@3.1.0", dependsOn: [] },
    {
      ref: "pkg:generic/sqlcipher@4.1.0",
      dependsOn: ["pkg:generic/openssl@3.1.0", "pkg:generic/sqlite@3.2.0"],
    },
    { ref: "pkg:generic/sqlite@3.2.0", dependsOn: [] },
  ]);
  assert.throws(
    () =>
      nativeComponents({
        ...context,
        phases: new Map([["o", present(phases.get("o"))]]),
      }),
    { message: "Revisa la versión nativa de sqlcipher-src" },
  );
});

test("un envoltorio nativo sin las versiones declaradas se rechaza", () => {
  const { context } = nativeFixture();
  assert.throws(
    () =>
      nativeComponents({
        ...context,
        packages: context.packages.map((pkg) =>
          pkg.name === "sqlcipher-src"
            ? { ...pkg, version: "0.1.0+sqlcipher-4.1.0-sin-sqlite" }
            : pkg,
        ),
      }),
    { message: "Revisa la versión nativa de sqlcipher-src" },
  );
});

test("las cadenas de herramientas se listan con la huella de su ejecutable", () => {
  const { refs, components, edges } = toolComponents({
    host: "x86_64-ficticio",
    rust: { version: "1.0.0", sha256: HASH },
    node: { version: "2.0.0", sha256: "b".repeat(64) },
  });
  assert.deepEqual(refs, {
    rust: "pkg:generic/rust@1.0.0",
    node: "pkg:generic/node@2.0.0",
  });
  assert.deepEqual(edges, [[refs.rust], [refs.node]]);
  assert.deepEqual(
    components.map((c) => [c.type, c.scope, at(c.hashes, 0, "content")]),
    [
      ["application", "required", HASH],
      ["platform", "optional", "b".repeat(64)],
    ],
  );
  assert.deepEqual(at(components, 0, "properties", 1), {
    name: "sealedlines:target",
    value: "x86_64-ficticio",
  });
});
