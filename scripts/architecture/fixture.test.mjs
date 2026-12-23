import assert from "node:assert/strict";
import { test } from "node:test";
import { failures, inputs } from "./fixture.mjs";
import { measureAll } from "./index.mjs";

test("el árbol de ejemplo cumple todas las medidas y las agrupa por criterio", () => {
  assert.deepEqual(failures(inputs()), []);
  const { measures, notes } = measureAll(inputs());
  const criteria = measures.map((entry) => Number(entry.criterion.slice(1)));
  assert.deepEqual(
    criteria,
    criteria.toSorted((a, b) => a - b),
  );
  assert.deepEqual([...new Set(criteria)], [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
  assert.deepEqual(notes, [
    "Archivos de producción medidos: 18",
    "Pruebas Rust en verde: 11",
  ]);
});
