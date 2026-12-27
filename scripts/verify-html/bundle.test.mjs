// Módulo generado de validadores: lo que la página recibe en lugar de compilar contratos.
import assert from "node:assert/strict";
import { test } from "node:test";
import { SCHEMAS } from "../../verify/contracts.mjs";
import { validatorsModule } from "./bundle.mjs";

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
