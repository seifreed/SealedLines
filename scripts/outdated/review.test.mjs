import assert from "node:assert/strict";
import { test } from "node:test";
import { HELD, parseOutdated, review } from "./outdated.mjs";

const HELD_SAMPLE = new Map([["retenido", "motivo sintético"]]);

test("sin nada que listar no hay fallos ni avisos", () => {
  assert.deepEqual(parseOutdated(""), []);
  assert.deepEqual(parseOutdated("{}\n"), []);
  assert.deepEqual(review([]), { failures: [], notices: [] });
});

test("un paquete retenido en la última revisión de su línea solo se anota", () => {
  const listed = parseOutdated(
    '{"retenido":{"current":"9.1.0","wanted":"9.1.0","latest":"10.0.0"}}',
  );
  assert.deepEqual(review(listed, HELD_SAMPLE), {
    failures: [],
    notices: ["retenido 9.1.0 retenido (última 10.0.0): motivo sintético"],
  });
});

test("un paquete retenido con una revisión pendiente de su línea falla", () => {
  const listed = parseOutdated(
    '{"retenido":{"current":"9.1.0","wanted":"9.1.1","latest":"10.0.0"}}',
  );
  assert.deepEqual(review(listed, HELD_SAMPLE), {
    failures: ["retenido: instalada 9.1.0, hay 9.1.1"],
    notices: [],
  });
});

test("un paquete no retenido falla aunque su rango no admita la versión nueva", () => {
  const listed = parseOutdated(
    '{"otro":{"current":"1.0.0","wanted":"1.0.0","latest":"2.0.0"}}',
  );
  assert.deepEqual(review(listed, HELD_SAMPLE), {
    failures: ["otro: instalada 1.0.0, hay 2.0.0"],
    notices: [],
  });
});

test("los resultados conservan el orden de npm", () => {
  const listed = parseOutdated(
    JSON.stringify({
      b: { current: "1", wanted: "2", latest: "2" },
      retenido: { current: "1", wanted: "1", latest: "2" },
      a: { current: "1", wanted: "1", latest: "3" },
    }),
  );
  const { failures, notices } = review(listed, HELD_SAMPLE);
  assert.deepEqual(failures, [
    "b: instalada 1, hay 2",
    "a: instalada 1, hay 3",
  ]);
  assert.equal(notices.length, 1);
});

test("un paquete sin instalar se trata como atrasado", () => {
  const listed = parseOutdated('{"nuevo":{"wanted":"1.0.0","latest":"1.0.0"}}');
  assert.deepEqual(review(listed, HELD_SAMPLE).failures, [
    "nuevo: instalada undefined, hay 1.0.0",
  ]);
});

test("una salida que no es el listado de npm se rechaza diciendo qué falla", () => {
  assert.throws(() => parseOutdated("[]"), {
    message: "npm outdated no devolvió un objeto de paquetes",
  });
  assert.throws(() => parseOutdated('{"a":{"current":1}}'), {
    message: "npm outdated: entrada inesperada para a",
  });
  assert.throws(() => parseOutdated("no es JSON"), SyntaxError);
});

test("las retenciones vigentes son las de la decisión 0016, cada una con motivo", () => {
  assert.deepEqual([...HELD.keys()], ["eslint", "@eslint/js", "typescript"]);
  for (const reason of HELD.values()) assert.ok(reason.length > 0);
});
