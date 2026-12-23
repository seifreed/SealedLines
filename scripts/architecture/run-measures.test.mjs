// Medidas que leen lo que devuelven cargo metadata, Clippy y cargo test.
import assert from "node:assert/strict";
import { test } from "node:test";
import { readTestLog } from "./behaviour.mjs";
import { readClippy } from "./clippy.mjs";
import {
  TEST_LOG,
  failures,
  findingsOf,
  inputs,
  onlyFailure,
  packages,
  target,
  withLines,
} from "./fixture.mjs";

/** @import { Dependency, Inputs } from "./types.mjs" */

/**
 * Entradas en las que un crate gana una dependencia.
 * @param {string} crate
 * @param {Partial<Dependency> & { name: string }} dependency
 * @returns {Inputs}
 */
const depending = (crate, dependency) => ({
  ...inputs(),
  packages: packages().map((entry) =>
    entry.name === crate
      ? {
          ...entry,
          dependencies: [
            ...entry.dependencies,
            { kind: null, features: [], ...dependency },
          ],
        }
      : entry,
  ),
});

test("C1: el dominio no depende del sistema ni la aplicación del azar", () => {
  assert.deepEqual(
    onlyFailure(
      depending("sealedlines-protocol", { name: "rusqlite" }),
      "Dependencias prohibidas en el dominio",
    ),
    ["sealedlines-protocol -> rusqlite"],
  );
  assert.deepEqual(
    onlyFailure(
      depending("sealedlines-app", { name: "rand" }),
      "Dependencias prohibidas en la aplicación",
    ),
    ["sealedlines-app -> rand"],
  );
  // Las mismas dependencias solo para pruebas no entran en el binario.
  assert.deepEqual(
    failures(
      depending("sealedlines-protocol", { name: "tempfile", kind: "dev" }),
    ),
    [],
  );
  assert.deepEqual(
    failures(depending("sealedlines-store", { name: "rand" })),
    [],
  );
});

test("C2: las flechas entre crates siguen la lista y la lista sigue a los crates", () => {
  assert.deepEqual(
    onlyFailure(
      depending("sealedlines-app", { name: "sealedlines-store" }),
      "Dependencias entre crates fuera de la lista",
    ),
    ["sealedlines-app -> sealedlines-store"],
  );
  assert.deepEqual(
    failures(
      depending("sealedlines-app", { name: "sealedlines-store", kind: "dev" }),
    ),
    [],
  );
  const renamed = {
    ...inputs(),
    packages: packages().map((entry) =>
      entry.name === "sealedlines-mobile"
        ? { ...entry, name: "sealedlines-ios" }
        : entry,
    ),
  };
  assert.deepEqual(
    findingsOf(
      renamed,
      "Crates y reglas de dependencia que no se corresponden",
    ),
    ["crate sin regla: sealedlines-ios", "regla sin crate: sealedlines-mobile"],
  );
});

test("C5: la característica testing solo se activa desde dev-dependencies", () => {
  const name = "Característica testing activada fuera de dev-dependencies";
  const testing = { name: "sealedlines-protocol", features: ["testing"] };
  assert.deepEqual(
    onlyFailure(depending("sealedlines-desktop", testing), name),
    ["sealedlines-desktop -> sealedlines-protocol activa testing"],
  );
  assert.deepEqual(
    failures(depending("sealedlines-desktop", { ...testing, kind: "dev" })),
    [],
  );
});

/**
 * @param {string} code
 * @param {string} file
 * @param {number} line
 * @returns {string} Mensaje de Clippy en `--message-format=json`.
 */
const diagnostic = (code, file, line) =>
  JSON.stringify({
    reason: "compiler-message",
    message: {
      code: { code },
      spans: [
        {
          is_primary: false,
          file_name: "otro.rs",
          line_start: 1,
          column_start: 1,
        },
        {
          is_primary: true,
          file_name: file,
          line_start: line,
          column_start: 5,
        },
      ],
    },
  });

/**
 * @param {...string} messages
 * @returns {Inputs}
 */
const linted = (...messages) => ({
  ...inputs(),
  clippy: {
    failed: true,
    output: [
      "   Compiling x",
      ...messages,
      '{"reason":"build-finished","success":false}',
      "",
    ].join("\n"),
  },
});

test("C4 y C6: Clippy separa producción de pruebas y cuenta cada diagnóstico una vez", () => {
  const long = "clippy::too_many_lines";
  const given = linted(
    diagnostic(long, "crates/app/src/lib.rs", 3),
    // El mismo diagnóstico, repetido por otro objetivo y con la ruta de Windows.
    diagnostic(long, "crates\\app\\src\\lib.rs", 3),
    diagnostic(long, "crates/app/src/tests/mod.rs", 9),
    diagnostic("clippy::unwrap_used", "crates/store/src/files.rs", 2),
    diagnostic("missing_docs", "crates/store/src/lib.rs", 5),
    diagnostic("unreachable_pub", "crates/store/src/files.rs", 1),
    diagnostic("dead_code", "crates/store/src/files.rs", 7),
  );
  assert.deepEqual(
    findingsOf(given, "Funciones de más de 60 líneas (producción)"),
    ["clippy::too_many_lines crates/app/src/lib.rs:3:5"],
  );
  assert.deepEqual(
    findingsOf(given, "Funciones de más de 60 líneas (pruebas)"),
    ["clippy::too_many_lines crates/app/src/tests/mod.rs:9:5"],
  );
  assert.deepEqual(
    findingsOf(given, "Diagnósticos de los lints del criterio"),
    [
      "clippy::unwrap_used crates/store/src/files.rs:2:5",
      "missing_docs crates/store/src/lib.rs:5:5",
    ],
  );
  assert.deepEqual(findingsOf(given, "unreachable_pub"), [
    "unreachable_pub crates/store/src/files.rs:1:5",
  ]);
  assert.deepEqual(
    findingsOf(given, "El Clippy literal del control falla (-D warnings)"),
    ["cargo clippy termina con error"],
  );
});

test("C6: una salida de Clippy sin cierre no cuenta como limpia", () => {
  const silent = { ...inputs(), clippy: { failed: false, output: "" } };
  assert.deepEqual(
    onlyFailure(silent, "El Clippy literal del control falla (-D warnings)"),
    ["cargo clippy no llegó a cerrar la compilación"],
  );
  assert.throws(() => readClippy("{no es json\n"), {
    message: "Salida de Clippy: JSON no válido",
  });
  assert.deepEqual(readClippy('{"reason":"compiler-artifact"}\n[1]\n'), {
    diagnostics: [],
    finished: false,
  });
});

/**
 * @param {string} log
 * @param {boolean} [failed]
 * @returns {Inputs}
 */
const tested = (log, failed = false) => ({
  ...inputs(),
  tests: { failed, log },
});

test("C10: una ejecución rota, sin objetivos o sin resultado incumple", () => {
  const name = "La ejecución de las pruebas falla";
  assert.deepEqual(findingsOf(tested("", true), name), [
    "cargo test termina con error o no dejó registro",
    "ningún objetivo de prueba ejecutado",
  ]);
  assert.deepEqual(
    onlyFailure(
      tested(
        `${TEST_LOG}error[E0432]: unresolved import\nerror: could not compile\n`,
      ),
      name,
    ),
    ["error[E0432]: unresolved import", "error: could not compile"],
  );
  const cut = `${TEST_LOG}     Running tests/contracts.rs (target/debug/deps/contracts-0a1b)\n`;
  assert.deepEqual(onlyFailure(tested(cut), name), [
    "tests/contracts.rs: sin resultado",
  ]);
});

test("C10: las pruebas que fallan se nombran", () => {
  const log = [
    TEST_LOG,
    "     Running unittests src/lib.rs (target/debug/deps/sealedlines_app-0a1b)",
    "test cases::tests::lists ... ok",
    "test cases::tests::deletes ... FAILED",
    "test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s",
    "",
  ].join("\n");
  assert.deepEqual(findingsOf(tested(log), "Pruebas que fallan"), [
    "test cases::tests::deletes ... FAILED",
    "sealedlines_app (src/lib.rs): 1 pruebas fallan",
  ]);
});

test("C10: una prueba que deja de ejecutarse no pasa inadvertida", () => {
  const without = (/** @type {string} */ binary) =>
    TEST_LOG.split("\n     Running ")
      .filter((block) => !block.includes(binary))
      .join("\n     Running ");
  assert.deepEqual(
    onlyFailure(
      tested(without("sealedlines_store")),
      "Crates con pruebas declaradas que no se ejecutan",
    ),
    ["crates/store: sus pruebas unitarias no constan en verde"],
  );
  assert.deepEqual(
    onlyFailure(
      tested(without("ipc_golden-")),
      "Pruebas de integración que no se ejecutan",
    ),
    ["crates/desktop/tests/ipc_golden.rs"],
  );
  const empty =
    TEST_LOG +
    target("tests/contracts.rs (target/debug/deps/contracts-0a1b)", 0).join(
      "\n",
    );
  assert.deepEqual(
    onlyFailure(
      tested(empty),
      "Objetivos de prueba que no ejecutan ninguna prueba",
    ),
    ["tests/contracts.rs"],
  );
  // Un crate que declara pruebas nuevas debe verse en el registro.
  const declared = withLines(
    "crates/app/src/lib.rs",
    "#[cfg(test)]",
    "mod tests;",
  );
  const given = {
    ...declared,
    tree: new Map([...declared.tree, ["crates/app/src/tests.rs", ""]]),
  };
  assert.deepEqual(
    onlyFailure(given, "Crates con pruebas declaradas que no se ejecutan"),
    ["crates/app: sus pruebas unitarias no constan en verde"],
  );
});

test("C10: el registro de Windows (barras invertidas y .exe) se lee igual", () => {
  const windows = TEST_LOG.replaceAll("/", "\\").replaceAll(
    "0a1b2c3d4e5f6071)",
    "0a1b2c3d4e5f6071.exe)\r",
  );
  assert.deepEqual(failures(tested(windows)), []);
  assert.deepEqual(
    readTestLog(windows).targets.map((entry) => [
      entry.unit,
      entry.source,
      entry.binary,
    ]),
    [
      [true, "src/lib.rs", "sealedlines_protocol"],
      [true, "src/lib.rs", "sealedlines_store"],
      [false, "tests/ipc_golden.rs", "ipc_golden"],
      [false, "tests/ipc_golden_views.rs", "ipc_golden_views"],
    ],
  );
  // El ejecutable de un binario lleva guiones; el de las pruebas de documentación no cuenta.
  const main = readTestLog(
    target(
      "unittests src/main.rs (target/debug/deps/sealed-lines-0a1b)",
      2,
    ).join("\n"),
  );
  assert.deepEqual(main.targets[0]?.binary, "sealed_lines");
  assert.equal(readTestLog(TEST_LOG).passed, 11);
});
