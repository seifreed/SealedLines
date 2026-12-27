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
    render(measures, ["Crates medidos: 3"]),
    [
      `     ${"Medida".padEnd(58)}    Valor  Estado`,
      `C1   ${"Corta".padEnd(58)}        0  cumple`,
      `C10  ${"Otra".padEnd(58)}        2  INCUMPLE`,
      "       · a.rs:1: uno",
      "       · b.rs:2: dos",
      "",
      "Crates medidos: 3",
      "Medidas que incumplen: 1",
      "",
    ].join("\n"),
  );
  // Un nombre más largo que la columna la ensancha entera, cabecera incluida.
  const wide = "x".repeat(70);
  assert.equal(
    render([
      { criterion: "C2", name: wide, findings: [] },
      { criterion: "C1", name: "Corta", findings: [] },
    ]),
    [
      `     ${"Medida".padEnd(70)}    Valor  Estado`,
      `C2   ${wide}        0  cumple`,
      `C1   ${"Corta".padEnd(70)}        0  cumple`,
      "",
      "Medidas que incumplen: 0",
      "",
    ].join("\n"),
  );
});

test("una línea que el manifiesto no entiende se dice entera", () => {
  assert.deepEqual(
    compareContracts({
      manifest: `${A} una-sola-separacion\n${MANIFEST}`,
      actual: ACTUAL,
    }),
    [`línea no válida en el manifiesto: ${A} una-sola-separacion`],
  );
});

test("--add completa la última línea si le falta el salto y añade una por archivo", () => {
  const actual = new Map([
    ["schemas/z.json", B],
    ["examples/interop/caso.slines", A],
    ["schemas/b.json", A],
  ]);
  const manifest = `${A}  examples/interop/caso.slines`;
  assert.deepEqual(extendManifest({ manifest, actual }), {
    text: `${manifest}\n${A}  schemas/b.json\n${B}  schemas/z.json\n`,
    added: ["schemas/b.json", "schemas/z.json"],
  });
  assert.deepEqual(extendManifest({ manifest: "", actual: ACTUAL }), {
    text: `${A}  examples/interop/caso.slines\n${B}  schemas/receipt.schema.json\n`,
    added: ["examples/interop/caso.slines", "schemas/receipt.schema.json"],
  });
  // Sin archivos nuevos, un manifiesto vacío sigue vacío: no gana una línea en blanco.
  assert.deepEqual(extendManifest({ manifest: "", actual: new Map() }), {
    text: "",
    added: [],
  });
});
