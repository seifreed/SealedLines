// El control completo y su etapa funcional, con todas las órdenes sustituidas: qué lanzan, en
// qué orden, con qué tope y qué pasa cuando una falla. No compila ni prueba nada de verdad.
import assert from "node:assert/strict";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { run } from "./lib/process.mjs";
import {
  POSIX,
  fakeCommands,
  logged,
  recorded,
  stagedRepository,
} from "./testing.mjs";

// Escrita aquí otra vez a propósito: es la etapa funcional, orden por orden.
const FUNCTIONAL = [
  "node scripts/cargo-jobs.mjs",
  "npm run versions",
  "npm run format",
  "npm run lint",
  "npm run build",
  "npm test",
  "npm --prefix verify run typecheck",
  "npm run typecheck:scripts",
  "npm --prefix verify run test:core",
  "npm run build:verify-html -- --out target/verify-html/sealedlines-verify.html",
  "npm run test:verify-html",
  "npm run accessibility",
  "npm run test:scripts",
  "npm --prefix lint test",
  "node scripts/ios-strings.mjs",
  "npm run architecture -- --enforce",
  "npm run inventory",
  "cargo fmt --all -- --check",
  "cargo clippy --workspace --all-targets --locked -- -D warnings",
  "cargo clippy -p sealedlines-protocol -p sealedlines-app -p sealedlines-desktop --lib --locked -- -D warnings",
  "cargo test --workspace --locked",
  "cargo test --release --locked -p sealedlines-diagnostics",
  "cargo build --workspace --locked",
  "npm run interop",
];
// Lo que cada orden recibe del entorno, anotado aparte para no mezclarlo con lo lanzado.
const SEEN = `printf '%s\\n' "$1 jobs=\${CARGO_BUILD_JOBS:-} tope=$(ulimit -f) html=\${SEALEDLINES_VERIFY_HTML:-}" >>"$FAKE_SEEN"`;
const STAGE = (/** @type {string} */ name) =>
  `#!/bin/sh\nprintf '%s\\n' "${name} tope=$(ulimit -f) en=$(pwd -P)" >>"$FAKE_LOG"\nexit "\${FAKE_${name.toUpperCase()}:-0}"\n`;

/** @type {string} */
let directory;
/** @type {string} */
let path;
before(async () => {
  directory = await mkdtemp(join(tmpdir(), "sealedlines-stages-"));
  path = await fakeCommands(join(directory, "bin"), {
    npm: recorded("npm", `shift; ${SEEN}`),
    cargo: recorded("cargo", SEEN),
    node: recorded("node", '[ "$1" != scripts/cargo-jobs.mjs ] || printf 3'),
  });
});
after(() => rm(directory, { recursive: true }));

/**
 * Lanza un guion de un repositorio sintético y devuelve, además, lo que lanzó y lo que vieron
 * sus órdenes.
 * @param {string} name Carpeta del repositorio sintético.
 * @param {string} script Guion, desde la raíz.
 * @param {{ files?: Record<string, string>, env?: Record<string, string>, cwd?: string }} [options]
 */
async function stage(name, script, { files, env = {}, cwd } = {}) {
  const root = await stagedRepository(join(directory, name), files);
  const log = join(root, "lanzado.log");
  const seen = join(root, "visto.log");
  await rm(log, { force: true });
  await rm(seen, { force: true });
  /** @type {NodeJS.ProcessEnv} */
  const all = {
    ...process.env,
    PATH: path,
    FAKE_LOG: log,
    FAKE_SEEN: seen,
    ...env,
  };
  for (const inherited of ["CARGO_BUILD_JOBS", "SEALEDLINES_FILE_LIMIT_KB"])
    if (!(inherited in env)) delete all[inherited];
  const result = run("sh", [`${root}/${script}`], {
    cwd: cwd ?? root,
    env: all,
  });
  return {
    ...result,
    root,
    launched: await logged(log),
    seen: await logged(seen),
  };
}

test(
  "la etapa funcional lanza cada control, en su orden y con sus opciones",
  { skip: !POSIX },
  async () => {
    const result = await stage("funcional", "scripts/functional.sh", {
      env: { SEALEDLINES_FILE_LIMIT_KB: "2048" },
    });
    assert.equal(result.status, 0, result.stderr);
    assert.deepEqual(result.launched, FUNCTIONAL);
    // El presupuesto de disco se mide antes de nada, y se ve.
    assert.match(result.stdout, /^Disco: el proyecto ocupa /);
    // Todas llevan el tope y los trabajos de Cargo acotados; la página construida, solo su prueba.
    assert.equal(result.seen.length, FUNCTIONAL.length - 2);
    const built = [];
    for (const line of result.seen) {
      const [, order, jobs, limit, html] =
        /^(\S*) jobs=(\d*) tope=(\w+) html=(.*)$/.exec(line) ?? [];
      assert.equal(jobs, "3", line);
      assert.ok(Number(limit) > 0 && Number(limit) <= 2048, line);
      if (html !== "") built.push(`${order} ${html}`);
    }
    assert.deepEqual(built, [
      "test:verify-html target/verify-html/sealedlines-verify.html",
    ]);
  },
);

test(
  "sin presupuesto de disco la etapa funcional no empieza",
  { skip: !POSIX },
  async () => {
    const result = await stage("sin-disco", "scripts/functional.sh", {
      env: { SEALEDLINES_DISK_PROJECT_KB: "0" },
    });
    assert.equal(result.status, 1);
    assert.match(result.stderr, /^Disco: la carpeta del proyecto ocupa /);
    assert.deepEqual(result.launched, []);
  },
);

test(
  "un control que falla detiene la etapa funcional en él, con su estado",
  { skip: !POSIX },
  async () => {
    // La primera orden solo consulta los trabajos de Cargo: su fallo no es el de un control.
    for (const [index, failing] of FUNCTIONAL.entries()) {
      if (index === 0) continue;
      const result = await stage("fallo", "scripts/functional.sh", {
        env: { FAKE_FAILS: failing, FAKE_STATUS: "7" },
      });
      assert.equal(result.status, 7, failing);
      assert.deepEqual(result.launched, FUNCTIONAL.slice(0, index + 1));
    }
  },
);

test(
  "el control completo lanza la etapa funcional y la de dependencias desde la raíz, con el tope",
  { skip: !POSIX },
  async () => {
    const files = {
      "scripts/functional.sh": STAGE("functional"),
      "scripts/dependencies.sh": STAGE("dependencies"),
    };
    const result = await stage("completo", "scripts/check.sh", {
      files,
      env: { SEALEDLINES_FILE_LIMIT_KB: "2048" },
      cwd: directory,
    });
    assert.equal(result.status, 0, result.stderr);
    assert.equal(
      result.stdout,
      "Etapa funcional y de recetas\nEtapa de dependencias\n",
    );
    const where = run("sh", ["-c", "pwd -P"], { cwd: result.root });
    const [functional, dependencies, ...rest] = result.launched;
    for (const [line, name] of [
      [functional, "functional"],
      [dependencies, "dependencies"],
    ]) {
      const [, limit, cwd] =
        new RegExp(`^${name} tope=(\\d+) en=(.*)$`).exec(line ?? "") ?? [];
      assert.ok(Number(limit) > 0 && Number(limit) <= 2048, line);
      assert.equal(cwd, where.stdout.trim(), line);
    }
    assert.deepEqual(rest, []);

    // Una etapa funcional que falla no llega a la de dependencias, y su estado es el del control.
    const failed = await stage("completo", "scripts/check.sh", {
      files,
      env: { FAKE_FUNCTIONAL: "5" },
    });
    assert.equal(failed.status, 5);
    assert.equal(failed.stdout, "Etapa funcional y de recetas\n");
    assert.equal(failed.launched.length, 1);
    const late = await stage("completo", "scripts/check.sh", {
      files,
      env: { FAKE_DEPENDENCIES: "6" },
    });
    assert.equal(late.status, 6);
    assert.equal(late.launched.length, 2);
  },
);
