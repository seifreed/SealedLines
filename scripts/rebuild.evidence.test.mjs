// Reglas puras de `scripts/rebuild.mjs`: qué se retira de un motivo, qué hace válida la
// evidencia de un clon y cuándo dos compilaciones coinciden. No clona ni compila nada.
import assert from "node:assert/strict";
import { test } from "node:test";
import { checkReport, cleaner, compare } from "./rebuild.mjs";
import { present } from "./testing.mjs";

/** @import { Attempt, BuildReport, Job, Result } from "./rebuild.mjs" */

const REVISION = "1".repeat(40);
/** @type {Job} */
const JOB = {
  root: "/ensayo/repo",
  workspace: "/ensayo/tmp/clones",
  revision: REVISION,
  platform: "ensayo-arm64",
  npm: "/ensayo/npm.js",
  clean: String,
};
/** @returns {Required<BuildReport>} */
const good = () => ({
  revision: REVISION,
  revisionAtEnd: REVISION,
  dirty: false,
  sourceChangedDuringBuild: false,
  platform: "ensayo-arm64",
  executable: { sha256: "a".repeat(64) },
  web: [
    { path: "index.html", sha256: "b".repeat(64) },
    { path: "assets/app.js", sha256: "c".repeat(64) },
  ],
});

test("de un motivo solo queda la primera línea, sin los prefijos dados y con 200 caracteres como mucho", () => {
  const clean = cleaner(["/private/ensayo/tmp", "/ensayo/tmp", "/casa/repo"]);
  assert.equal(
    clean(
      "falló /private/ensayo/tmp/A/target y /casa/repo/src, otra vez /casa/repo\nsegunda línea\ntercera",
    ),
    "falló …/A/target y …/src, otra vez …",
  );
  assert.equal(clean(""), "");
  assert.equal(clean("\nsolo la segunda"), "");
  assert.equal(clean(undefined), "undefined");
  assert.equal(clean(42), "42");
  assert.equal(clean(`b${"a".repeat(249)}`), `b${"a".repeat(199)}`);
  assert.equal(clean("a".repeat(200)), "a".repeat(200));
  assert.equal(cleaner([])("/casa/repo/src"), "/casa/repo/src");
});

test("una evidencia completa de la revisión y la plataforma previstas es válida", () => {
  assert.doesNotThrow(() => checkReport(good(), JOB));
  assert.doesNotThrow(() =>
    checkReport(
      { ...good(), web: [{ path: "x", sha256: "0".repeat(64) }] },
      JOB,
    ),
  );
});

test("cada campo que no cuadra invalida la evidencia y se nombra sin volcar su valor", () => {
  /** @type {[change: Record<string, unknown>, message: string][]} */
  const broken = [
    [{ revision: "2".repeat(40) }, "revision distinta de la prevista"],
    [{ revision: undefined }, "revision distinta de la prevista"],
    [
      { revisionAtEnd: "2".repeat(40) },
      "revisionAtEnd distinta de la prevista",
    ],
    [{ dirty: true }, "dirty: árbol con cambios"],
    [{ dirty: undefined }, "dirty: árbol con cambios"],
    [
      { sourceChangedDuringBuild: true },
      "sourceChangedDuringBuild: el código cambió al compilar",
    ],
    [
      { sourceChangedDuringBuild: undefined },
      "sourceChangedDuringBuild: el código cambió al compilar",
    ],
    [{ platform: "ensayo-x64" }, "platform distinta"],
    [{ executable: undefined }, "executable.sha256 ausente o mal formado"],
    [{ executable: {} }, "executable.sha256 ausente o mal formado"],
    [
      { executable: { sha256: "A".repeat(64) } },
      "executable.sha256 ausente o mal formado",
    ],
    [
      { executable: { sha256: "a".repeat(65) } },
      "executable.sha256 ausente o mal formado",
    ],
    [{ web: undefined }, "web: manifiesto vacío"],
    [{ web: [] }, "web: manifiesto vacío"],
    [{ web: "index.html" }, "web: manifiesto vacío"],
    [{ web: [null] }, "web: entrada sin path"],
    [{ web: [{ sha256: "b".repeat(64) }] }, "web: entrada sin path"],
    [{ web: [{ path: "", sha256: "b".repeat(64) }] }, "web: entrada sin path"],
    [{ web: [{ path: "index.html" }] }, "web: sha256 ausente o mal formado"],
    [
      { web: [...good().web, { path: "x", sha256: "b".repeat(63) }] },
      "web: sha256 ausente o mal formado",
    ],
  ];
  // Node añade a algunos mensajes la comparación de valores: el motivo es la primera línea.
  const reason = (/** @type {BuildReport} */ report) => {
    try {
      checkReport(report, JOB);
    } catch (error) {
      assert.ok(error instanceof assert.AssertionError);
      return error.message.split("\n")[0];
    }
    return "válida";
  };
  for (const [change, message] of broken)
    assert.equal(
      reason({ ...good(), ...change }),
      message,
      JSON.stringify(change),
    );
  // El primer campo que falla es el que se nombra: la revisión, antes que lo demás.
  assert.equal(reason({}), "revision distinta de la prevista");
});

/** @type {Attempt[]} */
const COMPLETED = [
  { name: "A", status: "completed", valid: true },
  { name: "B", status: "completed", valid: true },
];
/**
 * @param {BuildReport[]} builds
 * @param {Attempt[]} [attempts]
 * @returns {Result}
 */
const result = (builds, attempts = COMPLETED) => ({
  platform: "ensayo-arm64",
  revision: REVISION,
  executableEqual: false,
  webEqual: false,
  valid: false,
  attempts,
  builds,
});
/**
 * Lo que `compare` decide, sin lo que deja igual.
 * @param {BuildReport[]} builds
 * @param {Attempt[]} [attempts]
 */
function verdict(builds, attempts) {
  const given = result(builds, attempts);
  const compared = compare(given);
  assert.deepEqual(
    { ...compared, executableEqual: false, webEqual: false, valid: false },
    given,
  );
  return [compared.executableEqual, compared.webEqual, compared.valid];
}

/**
 * Un informe válido al que le falta un campo.
 * @param {"executable" | "web"} field
 */
function without(field) {
  /** @type {BuildReport} */
  const report = good();
  delete report[field];
  return report;
}

test("dos compilaciones válidas con el mismo ejecutable y la misma web coinciden", () => {
  assert.deepEqual(verdict([good(), good()]), [true, true, true]);
});

test("un ejecutable o una web distintos, o ausentes en una de las dos, no coinciden", () => {
  const other = { sha256: "d".repeat(64) };
  assert.deepEqual(verdict([good(), { ...good(), executable: other }]), [
    false,
    true,
    false,
  ]);
  assert.deepEqual(verdict([without("executable"), good()]), [
    false,
    true,
    false,
  ]);
  assert.deepEqual(verdict([good(), without("executable")]), [
    false,
    true,
    false,
  ]);
  const [first, second] = good().web;
  assert.deepEqual(
    verdict([
      good(),
      { ...good(), web: [{ ...first, sha256: "d".repeat(64) }] },
    ]),
    [true, false, false],
  );
  // El orden del manifiesto también cuenta.
  assert.deepEqual(
    verdict([good(), { ...good(), web: [second ?? {}, first ?? {}] }]),
    [true, false, false],
  );
  assert.deepEqual(verdict([good(), without("web")]), [true, false, false]);
});

test("sin exactamente dos informes no hay nada que comparar", () => {
  assert.deepEqual(verdict([]), [false, false, false]);
  assert.deepEqual(verdict([good()]), [false, false, false]);
  assert.deepEqual(verdict([good(), good(), good()]), [false, false, false]);
});

test("un intento fallido o con evidencia no válida impide validar aunque todo coincida", () => {
  /** @type {Attempt} */
  const failed = { name: "B", status: "failed", valid: true };
  /** @type {Attempt} */
  const invalid = { name: "B", status: "completed", valid: false };
  for (const attempt of [failed, invalid]) {
    assert.deepEqual(
      verdict([good(), good()], [present(COMPLETED[0]), attempt]),
      [true, true, false],
    );
    assert.deepEqual(
      verdict([good(), good()], [attempt, present(COMPLETED[1])]),
      [true, true, false],
    );
  }
  assert.deepEqual(verdict([good(), good()], []), [true, true, true]);
});
