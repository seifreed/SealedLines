import assert from "node:assert/strict";
import { test } from "node:test";
import {
  HELD,
  SAME_VERSIONS,
  TREES,
  declared,
  mismatched,
  parseOutdated,
  pinning,
  review,
} from "./review.mjs";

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

test("el error con el que npm responde sin registro no es un paquete", () => {
  const refused = JSON.stringify({
    error: {
      code: "ECONNREFUSED",
      summary: "FetchError: request to http://127.0.0.1:9/ajv failed",
      detail: "If you are behind a proxy…",
    },
  });
  assert.throws(() => parseOutdated(refused), {
    message: "npm outdated no pudo consultar el registro (ECONNREFUSED)",
  });
  assert.throws(() => parseOutdated('{"error":{}}'), {
    message: "npm outdated no pudo consultar el registro (sin código)",
  });
  // Existe un paquete llamado `error`: con sus versiones sigue siendo un paquete.
  assert.deepEqual(
    parseOutdated(
      '{"error":{"current":"7.0.0","wanted":"7.0.0","latest":"7.2.1"}}',
    ),
    [["error", { current: "7.0.0", wanted: "7.0.0", latest: "7.2.1" }]],
  );
  // Sin la última versión publicada no hay nada con lo que comparar.
  assert.throws(() => parseOutdated('{"a":{"current":"1.0.0"}}'), {
    message: "npm outdated: entrada inesperada para a",
  });
});

test("las retenciones vigentes son las de la decisión 0016, cada una con motivo", () => {
  assert.deepEqual([...HELD.keys()], ["eslint", "@eslint/js", "typescript"]);
  for (const reason of HELD.values()) assert.ok(reason.length > 0);
});

test("solo el analizador tiene retenciones y la raíz comparte versiones con verify", () => {
  assert.deepEqual(
    TREES.map((tree) => [tree.name, tree.directory, tree.held.size]),
    [
      ["raíz", ".", 0],
      ["verify", "verify", 0],
      ["lint", "lint", 3],
    ],
  );
  assert.deepEqual(SAME_VERSIONS, ["raíz", "verify"]);
});

test("las dependencias se leen de todas las secciones del manifiesto", () => {
  assert.deepEqual(
    [
      ...declared({
        dependencies: { a: "1.0.0" },
        devDependencies: { b: "~2.0.0" },
        optionalDependencies: { c: "3.0.0-rc.1" },
        scripts: { test: "node --test" },
      }),
    ],
    [
      ["a", "1.0.0"],
      ["b", "~2.0.0"],
      ["c", "3.0.0-rc.1"],
    ],
  );
  assert.deepEqual([...declared({})], []);
  assert.throws(() => declared([]), {
    message: "package.json: no es un objeto",
  });
  assert.throws(() => declared({ dependencies: [] }), {
    message: "package.json: dependencies: no es un objeto",
  });
  assert.throws(() => declared({ dependencies: { a: 1 } }), {
    message: "package.json: versión de a sin texto",
  });
});

test("cada dependencia fija una versión exacta y las retenidas, su línea", () => {
  const versions = new Map([
    ["exacta", "1.2.3"],
    ["previa", "1.2.3-beta.1"],
    ["retenido", "~9.1.0"],
  ]);
  assert.deepEqual(pinning(versions, HELD_SAMPLE), []);
  assert.deepEqual(
    pinning(
      new Map([
        ["rango", "^1.2.3"],
        ["linea", "~1.2.3"],
        ["etiqueta", "latest"],
        ["retenido", "9.1.0"],
      ]),
      HELD_SAMPLE,
    ),
    [
      "rango: ^1.2.3 no es una versión exacta",
      "linea: ~1.2.3 no es una versión exacta",
      "etiqueta: latest no es una versión exacta",
      "retenido: retenido, debe fijar su línea con ~x.y.z",
    ],
  );
});

test("una retención sin dependencia ya no describe el manifiesto", () => {
  assert.deepEqual(pinning(new Map([["otro", "1.0.0"]]), HELD_SAMPLE), [
    "retenido: retenido sin ser una dependencia",
  ]);
});

test("dos árboles declaran en la misma versión lo que comparten", () => {
  const root = new Map([
    ["ajv", "8.20.0"],
    ["jose", "6.3.1"],
    ["vite", "8.4.5"],
  ]);
  assert.deepEqual(mismatched(root, new Map([["ajv", "8.20.0"]])), []);
  assert.deepEqual(
    mismatched(
      root,
      new Map([
        ["ajv", "8.19.0"],
        ["jose", "6.3.1"],
      ]),
    ),
    ["ajv: 8.20.0 y 8.19.0"],
  );
});

test("sin decir otra cosa, las retenciones que se aplican son las vigentes", () => {
  const listed = parseOutdated(
    '{"eslint":{"current":"9.39.5","wanted":"9.39.5","latest":"10.0.0"}}',
  );
  assert.deepEqual(review(listed), {
    failures: [],
    notices: [`eslint 9.39.5 retenido (última 10.0.0): ${HELD.get("eslint")}`],
  });
});

test("una entrada con una versión que no es texto, o que no es un objeto, se rechaza por su nombre", () => {
  for (const entry of [
    '{"current":1,"latest":"2.0.0"}',
    '{"wanted":1,"latest":"2.0.0"}',
    '{"current":"1.0.0","wanted":"1.0.0","latest":2}',
    "null",
    '"2.0.0"',
  ])
    assert.throws(
      () => parseOutdated(`{"a":${entry}}`),
      { message: "npm outdated: entrada inesperada para a" },
      entry,
    );
  // Bajo `error` solo un objeto es el fallo de npm; un código que no es texto no se cita.
  for (const entry of ["null", '"caído"', "[]"])
    assert.throws(
      () => parseOutdated(`{"error":${entry}}`),
      { message: "npm outdated: entrada inesperada para error" },
      entry,
    );
  assert.throws(() => parseOutdated('{"error":{"code":7}}'), {
    message: "npm outdated no pudo consultar el registro (sin código)",
  });
});

test("una dependencia que el otro árbol declara vacía no coincide", () => {
  assert.deepEqual(
    mismatched(new Map([["ajv", "8.20.0"]]), new Map([["ajv", ""]])),
    ["ajv: 8.20.0 y "],
  );
});
