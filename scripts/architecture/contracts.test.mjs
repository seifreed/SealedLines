import assert from "node:assert/strict";
import { test } from "node:test";
import {
  compareContracts,
  extendManifest,
  parseManifest,
} from "./contracts.mjs";
import { inputs, onlyFailure } from "./fixture.mjs";
import { failing, render } from "./report.mjs";

const A = "a".repeat(64);
const B = "b".repeat(64);
const MANIFEST = `# Contratos congelados.\n${A}  examples/interop/caso.slines\n${B}  schemas/receipt.schema.json\n`;
const ACTUAL = new Map([
  ["examples/interop/caso.slines", A],
  ["schemas/receipt.schema.json", B],
]);

test("los contratos que coinciden con el manifiesto cumplen", () => {
  assert.deepEqual(
    compareContracts({ manifest: MANIFEST, actual: ACTUAL }),
    [],
  );
  // Un manifiesto con finales de línea de Windows se lee igual.
  assert.deepEqual(
    compareContracts({
      manifest: MANIFEST.replaceAll("\n", "\r\n"),
      actual: ACTUAL,
    }),
    [],
  );
});

test("un contrato que difiere, falta o sobra incumple", () => {
  const actual = new Map([
    ["examples/interop/caso.slines", B],
    ["examples/interop/nuevo.slines", A],
  ]);
  assert.deepEqual(compareContracts({ manifest: MANIFEST, actual }), [
    "difiere: examples/interop/caso.slines",
    "falta: schemas/receipt.schema.json",
    "sobra (no consta en el manifiesto): examples/interop/nuevo.slines",
  ]);
});

test("un manifiesto vacío o ilegible no pasa en vacío", () => {
  assert.deepEqual(
    compareContracts({ manifest: "# nada\n", actual: new Map() }),
    ["el manifiesto no lista ningún archivo"],
  );
  const { entries, malformed } = parseManifest(
    `${A} una-sola-separacion\n${MANIFEST}${A}  schemas/receipt.schema.json\n`,
  );
  assert.equal(entries.size, 2);
  assert.deepEqual(malformed, [
    `${A} una-sola-separacion`,
    `${A}  schemas/receipt.schema.json`,
  ]);
});

test("--add solo añade archivos nuevos: lo que difiere o falta sigue incumpliendo", () => {
  const actual = new Map([
    ["examples/interop/caso.slines", B],
    ["examples/interop/nuevo.slines", A],
  ]);
  const { text, added } = extendManifest({ manifest: MANIFEST, actual });
  assert.deepEqual(added, ["examples/interop/nuevo.slines"]);
  assert.equal(text, `${MANIFEST}${A}  examples/interop/nuevo.slines\n`);
  assert.deepEqual(compareContracts({ manifest: text, actual }), [
    "difiere: examples/interop/caso.slines",
    "falta: schemas/receipt.schema.json",
  ]);
  assert.equal(
    extendManifest({ manifest: "", actual: ACTUAL }).text.split("\n").length,
    3,
  );
});

test("la medida C10 de contratos y el informe", () => {
  const given = {
    ...inputs(),
    contracts: { manifest: MANIFEST, actual: new Map() },
  };
  const name = "Archivos de examples/ y schemas/ distintos del manifiesto";
  assert.equal(onlyFailure(given, name).length, 2);

  const measures = [
    { criterion: "C1", name: "Corta", findings: [] },
    {
      criterion: "C10",
      name: "Otra",
      findings: ["a.rs:1: uno", "b.rs:2: dos"],
    },
  ];
  assert.equal(failing(measures), 1);
  assert.equal(
    render(measures, ["Pruebas Rust en verde: 3"]),
    [
      `     ${"Medida".padEnd(58)}    Valor  Estado`,
      `C1   ${"Corta".padEnd(58)}        0  cumple`,
      `C10  ${"Otra".padEnd(58)}        2  INCUMPLE`,
      "       · a.rs:1: uno",
      "       · b.rs:2: dos",
      "",
      "Pruebas Rust en verde: 3",
      "Medidas que incumplen: 1",
      "",
    ].join("\n"),
  );
  const wide = "x".repeat(70);
  assert.ok(
    render([{ criterion: "C2", name: wide, findings: [] }]).includes(
      `C2   ${wide}        0  cumple`,
    ),
  );
});
