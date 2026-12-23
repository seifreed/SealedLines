import assert from "node:assert/strict";
import { test } from "node:test";
import { classify, layersOf, sourceRoots, structure } from "./modules.mjs";

/** @param {Record<string, string>} files */
const treeOf = (files) => new Map(Object.entries(files));

const CRATE = {
  "crates/app/src/lib.rs": [
    "//! Aplicación.",
    "mod cases;",
    "pub(crate) mod ports;",
    "// mod comentado;",
    '#[cfg(feature = "testing")]',
    "pub mod test_support;",
    "#[cfg(test)]",
    "mod tests;",
    "",
  ].join("\n"),
  "crates/app/src/cases.rs": "mod detail;\n",
  "crates/app/src/cases/detail.rs": "",
  "crates/app/src/ports/mod.rs": "mod clock;\n",
  "crates/app/src/ports/clock.rs": "",
  "crates/app/src/test_support.rs": "mod helpers;\n",
  "crates/app/src/test_support/helpers.rs": "",
  "crates/app/src/tests/mod.rs": "",
  "crates/app/src/comentado.rs": "",
  "crates/app/Cargo.toml": "",
};

test("el árbol de módulos separa producción, pruebas y archivos sin declarar", () => {
  const modules = classify(treeOf(CRATE));
  assert.deepEqual(modules.production, [
    "crates/app/src/cases.rs",
    "crates/app/src/cases/detail.rs",
    "crates/app/src/lib.rs",
    "crates/app/src/ports/clock.rs",
    "crates/app/src/ports/mod.rs",
  ]);
  // La puerta se hereda: lo que declara el soporte de pruebas tampoco es producción.
  assert.deepEqual(modules.gated, [
    "crates/app/src/test_support.rs",
    "crates/app/src/test_support/helpers.rs",
    "crates/app/src/tests/mod.rs",
  ]);
  assert.deepEqual(modules.orphans, ["crates/app/src/comentado.rs"]);
});

test("decide la declaración y no el nombre: un test_support sin puerta es producción", () => {
  const modules = classify(
    treeOf({
      "crates/app/src/lib.rs": "pub mod test_support;\n",
      "crates/app/src/test_support.rs": "",
    }),
  );
  assert.deepEqual(modules.gated, []);
  assert.ok(modules.production.includes("crates/app/src/test_support.rs"));
});

test("un atributo solo cubre la declaración que le sigue", () => {
  const modules = classify(
    treeOf({
      "src-tauri/src/main.rs": "#[cfg(test)]\nmod tests;\nmod setup;\n",
      "src-tauri/src/tests.rs": "",
      "src-tauri/src/setup.rs": "",
    }),
  );
  assert.deepEqual(modules.production, [
    "src-tauri/src/main.rs",
    "src-tauri/src/setup.rs",
  ]);
  assert.deepEqual(sourceRoots(treeOf(CRATE)), ["crates/app/src"]);
});

test("las capas se reparten por crate y una capa vacía es un incumplimiento", () => {
  const production = [
    "crates/protocol/src/lib.rs",
    "crates/app/src/lib.rs",
    "crates/store/src/lib.rs",
    "crates/desktop/src/lib.rs",
    "src-tauri/src/main.rs",
  ];
  const layers = layersOf(production);
  assert.deepEqual(layers.inner, [
    "crates/protocol/src/lib.rs",
    "crates/app/src/lib.rs",
    "crates/desktop/src/lib.rs",
  ]);
  assert.deepEqual(layers.outer, [
    "crates/app/src/lib.rs",
    "crates/store/src/lib.rs",
    "crates/desktop/src/lib.rs",
  ]);
  const complete = structure({ production, gated: [], orphans: [] });
  assert.deepEqual(
    complete.map((m) => m.findings),
    [[], []],
  );

  const [empty, orphans] = structure({
    production: production.filter((file) => !file.startsWith("crates/store")),
    gated: [],
    orphans: ["crates/app/src/suelto.rs"],
  });
  assert.deepEqual(empty?.findings, [
    "crates/store/src/: ningún archivo de producción",
  ]);
  assert.deepEqual(orphans?.findings, ["crates/app/src/suelto.rs"]);
});
