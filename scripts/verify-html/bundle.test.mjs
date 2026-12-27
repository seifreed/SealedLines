// Módulo generado de validadores: lo que la página recibe en lugar de compilar contratos.
import assert from "node:assert/strict";
import { test } from "node:test";
import { SCHEMAS } from "../../verify/contracts.mjs";
import { singleScript, validatorsModule } from "./bundle.mjs";

const CONTRACTS = [
  "envelope",
  "envelope-v2",
  "delivery",
  "delivery-v2",
  "receipt",
  "receipt-v2",
  "header",
  "disclosure",
];

test("validadores generados: uno por contrato, bajo su nombre, sin direcciones ni código que se compile al ejecutarse", async () => {
  const code = await validatorsModule();
  assert.deepEqual([...SCHEMAS].sort(), [...CONTRACTS].sort());
  // La última línea reúne los ocho bajo el nombre que el núcleo pide, en el orden de `SCHEMAS`.
  const entries = SCHEMAS.map(
    (name) => `${JSON.stringify(name)}: ${name.replace("-v", "V")}`,
  );
  assert.ok(
    code.endsWith(`\nexport const validators = { ${entries.join(", ")} };\n`),
  );
  for (const name of CONTRACTS)
    assert.match(
      code,
      new RegExp(`export const ${name.replace("-v", "V")} = validate\\d+;`),
      name,
    );
  // El dialecto de cada contrato es una dirección que no hace falta en la página: no llega.
  assert.doesNotMatch(code, /https?:|\$schema/);
  // La política de contenido de la página prohíbe compilar texto.
  assert.doesNotMatch(code, /\beval\b|new Function|\bFunction\(/);
});

test("validadores generados: la misma salida cada vez", async () => {
  assert.equal(await validatorsModule(), await validatorsModule());
});

test("empaquetado: se toma el guion solo si hay un único resultado con un único archivo de código", () => {
  const chunk = { type: "chunk", code: "run();" };
  // Un resultado suelto o una lista de uno, como los devuelve Vite con un solo formato.
  assert.equal(singleScript({ output: [chunk] }), "run();");
  assert.equal(singleScript([{ output: [chunk] }]), "run();");
  assert.equal(singleScript({ output: [{ code: "" }] }), "");
  const none = { message: "El empaquetado debe producir un único guion" };
  /** @type {[why: string, result: unknown][]} */
  const rejected = [
    ["ningún resultado", []],
    ["dos resultados", [{ output: [chunk] }, { output: [chunk] }]],
    ["dos, el segundo sin archivos", [{ output: [chunk] }, {}]],
    ["ningún archivo", { output: [] }],
    ["dos archivos", { output: [chunk, chunk] }],
    [
      "un archivo que no es código",
      { output: [{ type: "asset", source: "x" }] },
    ],
    ["un código que no es texto", { output: [{ code: 1 }] }],
    ["un archivo que no es un objeto", { output: ["run();"] }],
    ["un archivo nulo", { output: [null] }],
    ["archivos que no son una lista", { output: { 0: chunk, length: 1 } }],
    ["un resultado sin archivos", { on() {} }],
    ["un resultado que no es un objeto", "run();"],
    ["una lista con un resultado nulo", [null]],
    ["nada", undefined],
  ];
  for (const [why, result] of rejected)
    assert.throws(() => singleScript(result), none, why);
});
