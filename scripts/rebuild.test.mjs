import assert from "node:assert/strict";
import {
  mkdtemp,
  mkdir,
  writeFile,
  copyFile,
  cp,
  readFile,
  rm,
} from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { spawnSync } from "node:child_process";
import { after, before, test } from "node:test";

/**
 * Lo que debe quedar anotado de un intento fallido.
 * @typedef {{ step?: string, reason?: string, evidence?: string }} Failure
 */

const MODES = /** @type {const} */ ([
  "good",
  "different",
  "revision",
  "failed",
  "absent",
]);
/** @type {Record<(typeof MODES)[number], [a: Failure, b: Failure]>} */
const EXPECTED = {
  good: [{}, {}],
  different: [{}, {}],
  revision: [
    { evidence: "revision distinta de la prevista" },
    { evidence: "revision distinta de la prevista" },
  ],
  failed: [{}, { step: "package", reason: "estado 1" }],
  absent: [{}, { evidence: "artifacts/build.json: ENOENT" }],
};
const root = await mkdtemp(join(tmpdir(), "sealedlines-rebuild-test-"));
/**
 * @param {[command: string, ...args: string[]]} command
 * @param {NodeJS.ProcessEnv} [env]
 */
const run = ([command, ...args], env = {}) =>
  spawnSync(command, args, {
    cwd: root,
    env: { ...process.env, ...env },
    encoding: "utf8",
  });
/** Revisión del repositorio de ensayo, que cada informe debe citar. */
let revision = "";
before(async () => {
  await mkdir(join(root, "scripts"));
  await copyFile("scripts/rebuild.mjs", join(root, "scripts/rebuild.mjs"));
  await cp("scripts/lib", join(root, "scripts/lib"), { recursive: true });
  await writeFile(join(root, ".gitignore"), "artifacts/\n");
  await writeFile(
    join(root, "scripts/package.mjs"),
    `
 import {mkdir,writeFile} from 'node:fs/promises';
 import {spawnSync} from 'node:child_process';
 import {basename,dirname} from 'node:path';
 const rev=spawnSync('git',['rev-parse','HEAD'],{encoding:'utf8'}).stdout.trim();
 const b=basename(process.cwd()) === 'B', mode=process.env.SL_REBUILD_TEST;
 if(b && mode==='absent') process.exit(0);
 await mkdir('artifacts',{recursive:true});
 await writeFile('artifacts/build.json',JSON.stringify({revision:mode==='revision'?'0'.repeat(40):rev,revisionAtEnd:rev,dirty:false,sourceChangedDuringBuild:false,platform:process.platform+'-'+process.arch,executable:{sha256:(b && mode==='different'?'b':'a').repeat(64)},web:[{path:'index.html',sha256:'c'.repeat(64)}],testTarget:process.env.CARGO_TARGET_DIR,testInheritedRevision:process.env.SEALEDLINES_REVISION??null}));
 if(b && mode==='failed') process.exit(1);
 `,
  );
  // El sustituto evita compilar y comprueba solo aislamiento, revisión y evidencia de la receta.
  await writeFile(join(root, "npm-fixture.mjs"), "process.exit(0);\n");
  for (const args of [
    ["init", "--quiet"],
    ["config", "user.name", "Ensayo sintético"],
    ["config", "user.email", "ensayo@example.invalid"],
    ["add", "."],
    ["commit", "--quiet", "-m", "Receta sintética"],
  ])
    assert.equal(run(["git", ...args]).status, 0);
  revision = run(["git", "rev-parse", "HEAD"]).stdout.trim();
});
after(() => rm(root, { recursive: true }));

/** Qué se comprueba en cada modo del sustituto de `package.mjs`. */
const TITLES = {
  good: "dos reconstrucciones iguales validan, aisladas y sin heredar revisión ni destino",
  different: "dos ejecutables distintos no validan",
  revision:
    "una revisión distinta de la prevista queda como evidencia de los dos intentos",
  failed: "un empaquetado que falla anota el paso y el motivo",
  absent: "un informe ausente se anota sin rutas",
};

for (const mode of MODES)
  test(`reconstrucción: ${TITLES[mode]}`, async () => {
    const p = run([process.execPath, "scripts/rebuild.mjs"], {
      npm_execpath: join(root, "npm-fixture.mjs"),
      CARGO_TARGET_DIR: join(root, "target-heredado"),
      SEALEDLINES_REVISION: "revisión heredada incorrecta",
      SL_REBUILD_TEST: mode,
    });
    assert.equal(p.status, mode === "good" ? 0 : 1, p.stderr);
    const report = JSON.parse(
      await readFile(join(root, "artifacts/rebuild.json"), "utf8"),
    );
    assert.equal(report.revision, revision);
    assert.equal(report.valid, mode === "good");
    assert.equal(report.attempts.length, 2);
    // Cada intento fallido conserva el paso y el motivo, sin rutas del temporal ni del ensayo.
    const [first, second] = report.attempts;
    const expected = EXPECTED[mode];
    for (const [attempt, want] of [
      [first, expected[0]],
      [second, expected[1]],
    ]) {
      assert.equal(attempt.step, want.step);
      assert.equal(attempt.reason, want.reason);
      assert.equal(attempt.evidence, want.evidence);
    }
    if (mode === "failed")
      assert.match(
        p.stderr,
        /Reconstrucción B: falló el paso «package» \(estado 1\)\./,
      );
    if (mode === "absent")
      assert.match(
        p.stderr,
        /Reconstrucción B: evidencia no válida \(artifacts\/build\.json: ENOENT\)\./,
      );
    const recorded = JSON.stringify(report.attempts);
    assert.ok(!recorded.includes(root));
    assert.ok(!recorded.includes("sealedlines-rebuild-"));
    const a = JSON.parse(
      await readFile(join(root, "artifacts/rebuild-A.json"), "utf8"),
    );
    assert.equal(a.testInheritedRevision, null);
    assert.equal(a.testTarget.endsWith(join("A", "target")), true);
    if (mode !== "absent") {
      const b = JSON.parse(
        await readFile(join(root, "artifacts/rebuild-B.json"), "utf8"),
      );
      assert.notEqual(a.testTarget, b.testTarget);
      assert.equal(b.testTarget.endsWith(join("B", "target")), true);
    }
    if (mode === "absent")
      await assert.rejects(readFile(join(root, "artifacts/rebuild-B.json")));
    // La receta conserva el temporal fallido; el ensayo elimina únicamente su propio workspace.
    const kept = p.stderr.match(/se conserva (.+)/)?.[1];
    if (kept) await rm(kept.trim(), { recursive: true });
  });
