import assert from "node:assert/strict";
import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import {
  buildBom,
  iconComponent,
  licenseReview,
  serialNumber,
} from "./inventory/document.mjs";
import {
  buildPhases,
  dependencyList,
  uniqueComponents,
} from "./inventory/graph.mjs";
import { renderThirdParty } from "./inventory/notices.mjs";
import {
  firstGroup,
  hostOf,
  parseCrateChecksums,
  releaseOf,
  repositorySlug,
  spdx,
  sri,
} from "./inventory/parse.mjs";
import {
  hostOwner,
  person,
  projectIdentity,
  provenance,
  web,
} from "./inventory/provenance.mjs";
import { present } from "./testing.mjs";
import { treeHash } from "./inventory/tree.mjs";

// Todo el material es sintético: nombres, direcciones y huellas inventados para la prueba.
const HASH = "a".repeat(64);
const REPOSITORY = "https://github.com/Ejemplo/Sintetico";
const APP = "pkg:github/ejemplo/sintetico@r1";
const product = {
  app: APP,
  project: projectIdentity({
    authors: ["Ana Ficticia <ana@example.invalid>"],
    repository: REPOSITORY,
  }),
  version: "0.0.1",
  license: "MIT",
  repository: REPOSITORY,
  hashes: [{ alg: "SHA-256", content: HASH }],
};
/**
 * @param {string} pkg
 * @param {...(string | null)} kinds
 */
const dep = (pkg, ...kinds) => ({
  pkg,
  dep_kinds: kinds.map((kind) => ({ kind })),
});

test("firstGroup devuelve la captura o explica qué falta", () => {
  assert.equal(firstGroup(/v(\d+)/, "v12", "la versión"), "12");
  assert.throws(() => firstGroup(/v(\d+)/, "nada", "la versión"), {
    message: "No se encontró la versión",
  });
});

test("destino, versión y repositorio se leen de sus fuentes o se rechazan", () => {
  const verbose = "rustc 1.0.0\nhost: x86_64-ficticio\nrelease: 1.0.0";
  assert.equal(hostOf(verbose), "x86_64-ficticio");
  assert.equal(releaseOf(verbose), "1.0.0");
  assert.throws(() => hostOf("rustc 1.0.0"), /No se encontró el destino/);
  assert.throws(() => releaseOf("host: x"), /No se encontró la versión/);
  assert.equal(repositorySlug(`${REPOSITORY}.git`), "Ejemplo/Sintetico");
  assert.throws(
    () => repositorySlug("https://example.invalid/a/b"),
    /No se encontró el repositorio de GitHub/,
  );
});

test("Cargo.lock aporta la huella publicada y ninguna para los paquetes locales", () => {
  const lock = `version = 4\n\n[[package]]\nname = "local"\nversion = "0.1.0"\n\n[[package]]\nname = "publicado"\nversion = "2.0.0"\nsource = "registry+https://example.invalid"\nchecksum = "${HASH}"\n`;
  assert.deepEqual(
    [...parseCrateChecksums(lock)],
    [
      ["local@0.1.0", undefined],
      ["publicado@2.0.0", HASH],
    ],
  );
  assert.throws(
    () => parseCrateChecksums('[[package]]\nname = "roto"\n'),
    /No se encontró version de roto en Cargo.lock/,
  );
});

test("la integridad SRI se pasa a huellas hexadecimales y las licencias a SPDX", () => {
  const value = Buffer.from("00ff10", "hex").toString("base64");
  assert.deepEqual(sri(`sha512-${value} sha1-${value} md5-${value}`), [
    { alg: "SHA-512", content: "00ff10" },
    { alg: "SHA-1", content: "00ff10" },
  ]);
  assert.deepEqual(sri(undefined), []);
  assert.equal(spdx("MIT/Apache-2.0"), "MIT OR Apache-2.0");
  assert.equal(spdx("MIT OR Apache-2.0"), "MIT OR Apache-2.0");
});

test("el proveedor sale del primer autor o de la cuenta del repositorio, nunca inventado", () => {
  assert.equal(
    person("Ana Ficticia <ana@example.invalid> (https://example.invalid)"),
    "Ana Ficticia",
  );
  assert.equal(person({ name: " Equipo " }), "Equipo");
  assert.equal(person(undefined), "");
  assert.equal(hostOwner("git+https://github.com/cuenta/repo.git"), "cuenta");
  assert.equal(hostOwner("ssh://git@example.invalid/cuenta/repo"), "cuenta");
  assert.equal(hostOwner("https://example.invalid/cuenta"), "cuenta");
  assert.equal(hostOwner(null), undefined);
  assert.equal(web(undefined), "");
  assert.equal(
    web("git+ssh://git@example.invalid/c/r.git"),
    "https://example.invalid/c/r",
  );
  assert.equal(web("git://example.invalid/c/r"), "https://example.invalid/c/r");
  assert.deepEqual(
    provenance(["Ana <a@example.invalid>", "Luis"], `${REPOSITORY}.git`),
    {
      supplier: { name: "Ana", url: [REPOSITORY] },
      authors: [{ name: "Ana" }, { name: "Luis" }],
    },
  );
  assert.deepEqual(provenance([], REPOSITORY), {
    supplier: { name: "Ejemplo", url: [REPOSITORY] },
  });
  assert.deepEqual(provenance(["Ana"], "sin-esquema"), {
    supplier: { name: "Ana" },
    authors: [{ name: "Ana" }],
  });
  assert.deepEqual(provenance([], null), {});
});

test("el proyecto declara el correo de contacto de su primer autor", () => {
  assert.deepEqual(product.project, {
    supplier: {
      name: "Ana Ficticia",
      url: [REPOSITORY],
      contact: [{ name: "Ana Ficticia", email: "ana@example.invalid" }],
    },
    authors: [{ name: "Ana Ficticia", email: "ana@example.invalid" }],
  });
  assert.deepEqual(
    projectIdentity({ authors: ["Ana"], repository: REPOSITORY }),
    provenance(["Ana"], REPOSITORY),
  );
});

test("añadir el contacto conserva a los coautores del producto", () => {
  assert.deepEqual(
    projectIdentity({
      authors: [
        "Ana Ficticia <ana@example.invalid>",
        "Luis Sintético <luis@example.invalid>",
        "Equipo Prueba",
      ],
      repository: REPOSITORY,
    }).authors,
    [
      { name: "Ana Ficticia", email: "ana@example.invalid" },
      { name: "Luis Sintético" },
      { name: "Equipo Prueba" },
    ],
  );
});

test("projectIdentity no inventa proveedor ni autor de contacto incompletos", () => {
  assert.deepEqual(
    projectIdentity({
      authors: ["<ana@example.invalid>"],
      repository: "sin-esquema",
    }),
    {},
  );
  assert.deepEqual(
    projectIdentity({
      authors: ["<ana@example.invalid>"],
      repository: REPOSITORY,
    }),
    { supplier: { name: "Ejemplo", url: [REPOSITORY] } },
  );
});

test("la huella del árbol no depende del orden de creación de los archivos", async () => {
  const root = await mkdtemp(join(tmpdir(), "inventory-tree-test-"));
  try {
    const first = join(root, "first");
    const second = join(root, "second");
    await mkdir(first);
    await mkdir(second);
    /** @type {[string, string[]][]} */
    const files = [
      [first, ["z.txt", "a.txt", "middle.txt"]],
      [second, ["middle.txt", "a.txt", "z.txt"]],
    ];
    for (const [directory, names] of files)
      for (const name of names)
        await writeFile(join(directory, name), `contenido ${name}\n`);

    assert.deepEqual(await treeHash(first), await treeHash(second));
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});

test("cada paquete queda en la fase más temprana en la que interviene", () => {
  const nodes = [
    { id: "raiz", deps: [dep("a", null), dep("b", "build"), dep("c", "dev")] },
    { id: "a", deps: [dep("compartido", null)] },
    { id: "b", deps: [dep("compartido", null), dep("solo-build", "build")] },
    { id: "c", deps: [dep("compartido", null), dep("solo-dev", "build")] },
    { id: "compartido", deps: [] },
    { id: "solo-build", deps: [] },
    { id: "solo-dev", deps: [] },
    { id: "ajeno", deps: [] },
  ];
  assert.deepEqual(Object.fromEntries(buildPhases(nodes, "raiz")), {
    raiz: "runtime",
    a: "runtime",
    compartido: "runtime",
    b: "build",
    "solo-build": "build",
    c: "development",
    "solo-dev": "development",
  });
});

test("las dependencias y los componentes salen ordenados y sin repetir", () => {
  assert.deepEqual(
    dependencyList([
      ["b", "z"],
      ["a"],
      ["b", "c"],
      ["b", "z"],
      ["b", "b"],
      ["b", undefined],
    ]),
    [
      { ref: "a", dependsOn: [] },
      { ref: "b", dependsOn: ["c", "z"] },
    ],
  );
  assert.deepEqual(
    uniqueComponents([
      { "bom-ref": "b", scope: "required" },
      { "bom-ref": "a" },
      { "bom-ref": "b", scope: "optional" },
    ]),
    [{ "bom-ref": "a" }, { "bom-ref": "b", scope: "optional" }],
  );
});

test("el documento es estable para una misma revisión, destino y fecha", () => {
  const build = { revision: "r1", host: "x86_64-ficticio", epoch: "86400" };
  const serial = serialNumber(build.revision, build.host);
  assert.match(
    serial,
    /^urn:uuid:[0-9a-f]{8}-[0-9a-f]{4}-5[0-9a-f]{3}-8[0-9a-f]{3}-[0-9a-f]{12}$/,
  );
  assert.notEqual(serial, serialNumber("r2", build.host));
  const icon = iconComponent(product, HASH);
  const components = [icon];
  const dependencies = dependencyList([[APP, icon["bom-ref"]]]);
  const bom = buildBom({ product, build, components, dependencies });
  assert.deepEqual(bom, buildBom({ product, build, components, dependencies }));
  assert.deepEqual(Object.keys(bom), [
    "bomFormat",
    "specVersion",
    "serialNumber",
    "version",
    "metadata",
    "components",
    "dependencies",
    "compositions",
  ]);
  assert.equal(bom.specVersion, "1.6");
  assert.equal(bom.serialNumber, serial);
  assert.equal(bom.metadata.timestamp, "1970-01-02T00:00:00.000Z");
  assert.deepEqual(bom.metadata.manufacturer, product.project.supplier);
  assert.equal(bom.metadata.component["bom-ref"], APP);
  assert.equal(
    bom.metadata.component.externalReferences[1]?.url,
    `${REPOSITORY}/security/policy`,
  );
  assert.deepEqual(bom.metadata.properties.slice(0, 2), [
    { name: "sealedlines:revision", value: "r1" },
    { name: "sealedlines:target", value: "x86_64-ficticio" },
  ]);
  assert.deepEqual(bom.compositions, [
    { aggregate: "incomplete", assemblies: [APP] },
  ]);
  assert.equal(icon["bom-ref"], `${APP}#src-tauri/icons/source.svg`);
  assert.deepEqual(icon.authors, product.project.authors);
  assert.deepEqual(licenseReview(build.host, components, []), {
    target: "x86_64-ficticio",
    components: 1,
    missing: [],
  });
});

test("los avisos se agrupan por texto con sus componentes ordenados", () => {
  const texts = new Map([
    ["h1", { text: "Licencia Z", components: ["z@1: LICENSE"] }],
    [
      "h2",
      {
        text: "Licencia A",
        components: ["b@1: LICENSE", "a@1: LICENSE", "b@1: LICENSE"],
      },
    ],
  ]);
  const rule = "=".repeat(72);
  const [header, ...sections] = renderThirdParty(texts).split(`${rule}\n`);
  assert.match(
    present(header),
    /^SealedLines · Avisos y licencias de dependencias\n.+\n\n$/,
  );
  assert.deepEqual(sections, [
    "a@1: LICENSE\nb@1: LICENSE\n",
    "Licencia A\n\n",
    "z@1: LICENSE\n",
    "Licencia Z",
  ]);
});
