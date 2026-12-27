import assert from "node:assert/strict";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { fileURLToPath } from "node:url";
import { run } from "./lib/process.mjs";
import { POSIX, fakeCommands } from "./testing.mjs";

const ROOT = fileURLToPath(new URL("..", import.meta.url));
// Cada sustituto anota cómo lo llaman y falla si es la orden indicada en FAKE_FAILS.
const RECORD = (/** @type {string} */ name) =>
  `printf '%s\\n' "${name} $*" >>"$FAKE_LOG"\n[ "${name} $*" != "\${FAKE_FAILS:-}" ]`;
const AUDITS = [
  "cargo audit",
  "cargo machete",
  "npm audit",
  "npm --prefix verify audit",
  "npm --prefix lint audit",
];

/** @type {string} */
let directory;
/** @type {string} */
let path;
before(async () => {
  directory = await mkdtemp(join(tmpdir(), "sealedlines-dependencies-"));
  path = await fakeCommands(join(directory, "bin"), {
    cargo: RECORD("cargo"),
    npm: RECORD("npm"),
    node: RECORD("node"),
  });
});
after(() => rm(directory, { recursive: true }));

/**
 * Ejecuta la etapa con las órdenes sustituidas y devuelve, además, lo que lanzó.
 * @param {Record<string, string>} [extra]
 */
async function stage(extra = {}) {
  const log = join(directory, "lanzado.log");
  await writeFile(log, "");
  /** @type {NodeJS.ProcessEnv} */
  const env = { ...process.env, PATH: path, FAKE_LOG: log, ...extra };
  if (!("SEALEDLINES_OUTDATED" in extra)) delete env.SEALEDLINES_OUTDATED;
  const result = run("sh", ["scripts/dependencies.sh"], { cwd: ROOT, env });
  const launched = (await readFile(log, "utf8")).split("\n").filter(Boolean);
  return { ...result, launched };
}

test(
  "por omisión, y con «strict», las versiones nuevas se exigen",
  { skip: !POSIX },
  async () => {
    for (const extra of [{}, { SEALEDLINES_OUTDATED: "strict" }]) {
      const result = await stage(extra);
      assert.equal(result.status, 0, result.stderr);
      assert.deepEqual(result.launched, [
        ...AUDITS,
        "node scripts/outdated.mjs",
      ]);
    }
  },
);

test(
  "con «report» las versiones nuevas se anotan sin detener",
  { skip: !POSIX },
  async () => {
    const result = await stage({ SEALEDLINES_OUTDATED: "report" });
    assert.equal(result.status, 0, result.stderr);
    assert.deepEqual(result.launched, [
      ...AUDITS,
      "node scripts/outdated.mjs --report",
    ]);
  },
);

test(
  "otro valor se rechaza con 2 antes de consultar nada",
  { skip: !POSIX },
  async () => {
    for (const wrong of ["", "REPORT", "no"]) {
      const result = await stage({ SEALEDLINES_OUTDATED: wrong });
      if (wrong === "") {
        // Vacía es como no darla: se exige.
        assert.equal(result.status, 0, result.stderr);
        continue;
      }
      assert.equal(result.status, 2, wrong);
      assert.match(result.stderr, /SEALEDLINES_OUTDATED solo admite/);
      assert.deepEqual(result.launched, []);
    }
  },
);

test(
  "un aviso de seguridad detiene la etapa en esa consulta",
  { skip: !POSIX },
  async () => {
    for (const [index, failing] of AUDITS.entries()) {
      const result = await stage({
        SEALEDLINES_OUTDATED: "report",
        FAKE_FAILS: failing,
      });
      assert.equal(result.status, 1, failing);
      assert.deepEqual(result.launched, AUDITS.slice(0, index + 1));
    }
  },
);
