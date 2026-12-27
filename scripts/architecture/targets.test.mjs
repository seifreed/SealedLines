// Medidas sobre lo que `cargo test` compila y ejecuta.
import assert from "node:assert/strict";
import { test } from "node:test";
import { changing, failures, inputs, onlyFailure, target } from "./fixture.mjs";

const TEST_FILE = "crates/desktop/tests/ipc_golden.rs";

/**
 * Entradas en las que la presentación tiene un objetivo más.
 * @param {import("./types.mjs").Target} added
 */
const withTarget = (added) =>
  changing("sealedlines-desktop", (entry) => ({
    ...entry,
    targets: [...entry.targets, added],
  }));

test("C10: una prueba de integración que cargo ejecuta cumple", () => {
  assert.deepEqual(
    failures({
      ...withTarget(target(TEST_FILE, { kinds: ["test"] })),
      testFiles: [TEST_FILE],
    }),
    {},
  );
});

test("C10: un archivo de tests/ que no es un objetivo de prueba incumple", () => {
  assert.deepEqual(
    onlyFailure(
      { ...inputs(), testFiles: [TEST_FILE] },
      "Archivos de tests/ que cargo test no ejecuta",
    ),
    [TEST_FILE],
  );
});

test("C10: desactivar las pruebas de un objetivo incumple", () => {
  const name = "Objetivos con las pruebas desactivadas";
  assert.deepEqual(
    onlyFailure(
      {
        ...withTarget(target(TEST_FILE, { kinds: ["test"], test: false })),
        testFiles: [],
      },
      name,
    ),
    [`sealedlines-desktop: ${TEST_FILE} (test = false)`],
  );
  assert.deepEqual(
    onlyFailure(
      changing("sealedlines-app", (entry) => ({
        ...entry,
        targets: entry.targets.map((t) => ({ ...t, test: false })),
      })),
      name,
    ),
    ["sealedlines-app: crates/app/src/lib.rs (test = false)"],
  );
});

test("C10: los ejemplos y el guion de compilación no son pruebas desactivadas", () => {
  for (const kind of ["example", "bench", "custom-build"])
    assert.deepEqual(
      failures(
        withTarget(
          target("crates/desktop/examples/demo.rs", {
            kinds: [kind],
            test: false,
          }),
        ),
      ),
      {},
    );
});

test("C10: un archivo de tests/ solo se ejecuta si es un objetivo de prueba y con las pruebas activas", () => {
  const name = "Archivos de tests/ que cargo test no ejecuta";
  /** @param {Partial<import("./types.mjs").Target>} overrides */
  const unbuilt = (overrides) =>
    failures({
      ...withTarget(target(TEST_FILE, overrides)),
      testFiles: [TEST_FILE],
    })[name];
  // Es una prueba de integración, pero con `test = false`: existe y no se ejecuta.
  assert.deepEqual(unbuilt({ kinds: ["test"], test: false }), [TEST_FILE]);
  // Otro objetivo apunta al archivo: se compila, pero no como prueba de integración.
  assert.deepEqual(unbuilt({ kinds: ["example"], test: true }), [TEST_FILE]);
  assert.deepEqual(unbuilt({ kinds: ["example"], test: false }), [TEST_FILE]);
  assert.equal(unbuilt({ kinds: ["test"], test: true }), undefined);
});

test("C10: los archivos de tests/ sin ejecutar salen ordenados", () => {
  assert.deepEqual(
    onlyFailure(
      {
        ...inputs(),
        testFiles: ["crates/store/tests/b.rs", "crates/app/tests/z.rs"],
      },
      "Archivos de tests/ que cargo test no ejecuta",
    ),
    ["crates/app/tests/z.rs", "crates/store/tests/b.rs"],
  );
});
