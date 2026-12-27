// Lo que detiene a `inventory.mjs`: cada entrada que no tiene la forma esperada falla nombrando
// qué falta, sin escribir ningún documento a medias.
import assert from "node:assert/strict";
import { test } from "node:test";
import { fixture } from "./inventory-fixture.mjs";
import { inventoryOf } from "./inventory-testing.mjs";
import { POSIX, present } from "./testing.mjs";

/** @import { Fixture } from "./inventory-fixture.mjs" */

/**
 * La orden termina con ese error y no deja nada escrito.
 * @param {(staged: Fixture) => void} alter Qué se estropea en el repositorio sintético.
 * @param {string} message Texto exacto del error.
 * @param {Record<string, string>} [env]
 */
async function stops(alter, message, env) {
  const staged = fixture();
  alter(staged);
  const result = await inventoryOf(staged, [], env);
  assert.ok(result.stderr.includes(`\nError: ${message}\n`), result.stderr);
  assert.equal(result.status, 1);
  assert.equal(result.stdout, "");
  assert.deepEqual(
    [result.bom, result.review, result.licenses],
    [null, null, null],
  );
}

/**
 * @param {Fixture} staged
 * @param {string} name
 */
const packageOf = (staged, name) =>
  present(staged.packages.find((p) => p.name === name));

test(
  "un package-lock.json ilegible o sin sus paquetes se rechaza por su nombre",
  { skip: !POSIX },
  async () => {
    await stops((staged) => {
      staged.files["package-lock.json"] = "<html>";
    }, "package-lock.json: JSON no válido");
    await stops((staged) => {
      staged.lock = { lockfileVersion: 3 };
    }, "package-lock.json: falta la sección «packages»");
    await stops((staged) => {
      staged.lock = { packages: [] };
    }, "package-lock.json: falta la sección «packages»");
  },
);

test(
  "una salida de cargo metadata que falla o no trae sus listas se rechaza",
  { skip: !POSIX },
  async () => {
    await stops(
      () => {},
      "Falló cargo metadata (estado 101): error: sin red en <ruta>",
      { FAKE_CARGO_FAILS: "1" },
    );
    await stops((staged) => {
      staged.files[".prueba/metadata.json"] = "error: no es JSON";
    }, "cargo metadata: JSON no válido");
    await stops((staged) => {
      staged.files[".prueba/metadata.json"] = JSON.stringify({ packages: [] });
    }, "cargo metadata: falta la lista «resolve.nodes»");
    await stops((staged) => {
      staged.files[".prueba/metadata.json"] = JSON.stringify({
        resolve: { nodes: [] },
      });
    }, "cargo metadata: falta la lista «packages»");
  },
);

test(
  "sin el paquete del producto, o sin su repositorio de GitHub, no hay inventario",
  { skip: !POSIX },
  async () => {
    await stops((staged) => {
      packageOf(staged, "sealedlines").name = "otro-producto";
    }, "No se encontró el paquete sealedlines");
    await stops((staged) => {
      Object.assign(packageOf(staged, "sealedlines"), {
        repository: "https://example.invalid/cuenta/repo",
      });
    }, "No se encontró el repositorio de GitHub del proyecto");
  },
);

test(
  "un paquete del grafo sin su nodo, o un Cargo.lock sin nombre, es un fallo",
  { skip: !POSIX },
  async () => {
    await stops((staged) => {
      staged.nodes = staged.nodes.filter((node) => node.id !== "id-local");
    }, "Falta id-local");
    await stops((staged) => {
      staged.files["Cargo.lock"] =
        'version = 4\n\n[[package]]\nversion = "1"\n';
    }, "No se encontró name en Cargo.lock");
  },
);

test(
  "las fuentes nativas exigen su envoltorio en el grafo y una versión reconocible",
  { skip: !POSIX },
  async () => {
    await stops((staged) => {
      staged.nodes = staged.nodes.map((node) => ({
        ...node,
        deps: node.deps.filter((dep) => dep.pkg !== "id-sqlcipher-src"),
      }));
    }, "Revisa la versión nativa de sqlcipher-src");
    await stops((staged) => {
      packageOf(staged, "sqlcipher-src").version = "0.1.0+sqlcipher-4.1.0";
    }, "Revisa la versión nativa de sqlcipher-src");
    await stops((staged) => {
      packageOf(staged, "openssl-src").version = "300.1.0";
    }, "Revisa la versión nativa de openssl-src");
  },
);

test(
  "los avisos suplementarios se declaran como listas y no pueden haber cambiado",
  { skip: !POSIX },
  async () => {
    const name = "docs/third-party/sources.json";
    await stops((staged) => {
      staged.files[name] = "{";
    }, `${name}: JSON no válido`);
    await stops((staged) => {
      staged.files[name] = "[]";
    }, `${name}: no es un objeto`);
    await stops((staged) => {
      staged.sources = { "pkg:cargo/x@1": { file: "abc-LICENSE" } };
    }, `${name}: «pkg:cargo/x@1» no es una lista de avisos`);
    await stops((staged) => {
      staged.files["docs/third-party/abc-LICENSE"] = "Aviso retocado\n";
    }, "Aviso modificado: abc-LICENSE");
  },
);

test(
  "un paquete npm instalado necesita su manifiesto, y un binario los avisos de su misma versión",
  { skip: !POSIX },
  async () => {
    await stops((staged) => {
      staged.files["node_modules/a/package.json"] = "{";
    }, "node_modules/a/package.json: JSON no válido");
    await stops((staged) => {
      staged.files["node_modules/b/package.json"] = "[]";
    }, "node_modules/b/package.json: no es un objeto");
    await stops((staged) => {
      staged.files["node_modules/rolldown/package.json"] =
        '{"version":"5.0.1"}';
    }, "Versión de avisos distinta: @rolldown/binding-ficticio");
  },
);
