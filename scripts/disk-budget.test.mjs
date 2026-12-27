import assert from "node:assert/strict";
import { randomBytes } from "node:crypto";
import { chmod, mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { after, before, test } from "node:test";
import { fileURLToPath } from "node:url";
import { run } from "./lib/process.mjs";

const SCRIPT = fileURLToPath(new URL("disk-budget.sh", import.meta.url));
const MIB = 1024;
/** Topes que ninguna carpeta de prueba alcanza, en KiB. */
const AMPLE = {
  SEALEDLINES_DISK_PROJECT_KB: String(1024 * MIB),
  SEALEDLINES_DISK_BUILD_KB: String(1024 * MIB),
  SEALEDLINES_DISK_TARGET_WARN_KB: String(1024 * MIB),
};

/** @type {string} */
let directory;
before(async () => {
  directory = await mkdtemp(join(tmpdir(), "sealedlines-disk-budget-"));
});
after(() => rm(directory, { recursive: true }));

/**
 * Proyecto sintético con archivos de tamaño conocido. El contenido es aleatorio para que un
 * sistema de archivos que comprime no lo deje en nada.
 * @param {string} name
 * @param {Record<string, number>} files Tamaño en MiB por ruta.
 * @returns {Promise<string>} Raíz del proyecto.
 */
async function project(name, files) {
  const root = join(directory, name);
  for (const [file, size] of Object.entries(files)) {
    await mkdir(dirname(join(root, file)), { recursive: true });
    await writeFile(join(root, file), randomBytes(size * MIB * 1024));
  }
  return root;
}

/**
 * Ejecuta el guion sobre una carpeta con los topes dados.
 * @param {string} root
 * @param {Record<string, string>} [limits] Topes que cambian respecto a `AMPLE`.
 */
const budget = (root, limits = {}) =>
  run("sh", [SCRIPT], {
    env: { ...process.env, ...AMPLE, ...limits, SEALEDLINES_DISK_ROOT: root },
  });

/** Proporciona tamaños KiB controlados sin crear archivos grandes.
 * @param {string} root
 * @param {string} output
 */
async function budgetWithDu(root, output) {
  const bin = join(directory, "fake-du-bin");
  await mkdir(bin, { recursive: true });
  const du = join(bin, "du");
  await writeFile(du, `#!/bin/sh\nprintf '%b\\n' '${output}'\n`);
  await chmod(du, 0o755);
  return run("sh", [SCRIPT], {
    env: {
      ...process.env,
      ...AMPLE,
      PATH: `${bin}:${process.env.PATH}`,
      SEALEDLINES_DISK_ROOT: root,
    },
  });
}

/** Carpeta raíz de 4 MiB de `target`, 1 de `node_modules` y 1 de `target` en un worktree. */
const usual = () =>
  project("usual", {
    "target/debug/unit.rlib": 4,
    "node_modules/package/index.js": 1,
    ".claude/worktrees/one/target/debug/unit.rlib": 1,
    "crates/core/lib.rs": 1,
  });

test("dentro del presupuesto termina con 0 y dice lo que ocupa", async () => {
  const result = budget(await usual());
  assert.equal(result.status, 0, result.stderr);
  assert.equal(result.stderr, "");
  assert.match(
    result.stdout,
    /^Disco: el proyecto ocupa \d+\.\d GiB de 1\.0 GiB; la mayor carpeta de compilación, target, /,
  );
});

test("informa la carpeta de compilación más grande con su tamaño real", async () => {
  const root = join(directory, "controlled-du");
  await mkdir(root, { recursive: true });
  const result = await budgetWithDu(
    root,
    "100000\\t.\\n52429\\t./target\\n40000\\t./node_modules",
  );
  assert.equal(result.status, 0, result.stderr);
  assert.match(
    result.stdout,
    /la mayor carpeta de compilación, target, 0\.1 GiB de 1\.0 GiB/,
  );
});

test("una raíz vacía es una medición válida de cero", async () => {
  const root = join(directory, "empty");
  await mkdir(root, { recursive: true });
  const result = await budget(root);
  assert.equal(result.status, 0, result.stderr);
  assert.equal(result.stdout, "Disco: el proyecto ocupa 0.0 GiB de 1.0 GiB.\n");
});

test("una carpeta de compilación por encima de su tope falla y nombra solo esa", async () => {
  const result = budget(await usual(), {
    SEALEDLINES_DISK_BUILD_KB: String(2 * MIB),
  });
  assert.equal(result.status, 1);
  const lines = result.stderr.trim().split("\n");
  assert.equal(lines.length, 2, result.stderr);
  assert.match(lines[1] ?? "", /^Las rutas y las órdenes parten de .*usual$/);
  assert.match(
    lines[0] ?? "",
    /^Disco: target ocupa .* Límpiala con: sh scripts\/target-clean\.sh /,
  );
});

test("el target de un worktree cuenta y su orden de limpieza es la de ese worktree", async () => {
  const result = budget(await usual(), {
    SEALEDLINES_DISK_BUILD_KB: "512",
  });
  assert.equal(result.status, 1);
  assert.match(
    result.stderr,
    /^Disco: node_modules ocupa .* rm -rf node_modules /m,
  );
  assert.match(
    result.stderr,
    /^Disco: \.claude\/worktrees\/one\/target ocupa .* sh \.claude\/worktrees\/one\/scripts\/target-clean\.sh .* git worktree remove \.claude\/worktrees\/one$/m,
  );
});

test("la carpeta entera por encima de su tope falla y lista sus carpetas de compilación", async () => {
  const result = budget(await usual(), {
    SEALEDLINES_DISK_PROJECT_KB: String(6 * MIB),
  });
  assert.equal(result.status, 1);
  assert.match(result.stderr, /^Disco: la carpeta del proyecto ocupa /);
  assert.equal(result.stderr.trim().split("\n").length, 5, result.stderr);
  for (const folder of [
    "target",
    "node_modules",
    ".claude/worktrees/one/target",
  ])
    assert.ok(
      result.stderr.includes(`  ${folder}  ->  `),
      `Falta ${folder} en la lista`,
    );
});

test("un target por encima del aviso se avisa sin fallar", async () => {
  const result = budget(await usual(), {
    SEALEDLINES_DISK_TARGET_WARN_KB: String(2 * MIB),
  });
  assert.equal(result.status, 0, result.stderr);
  const lines = result.stderr.trim().split("\n");
  assert.equal(lines.length, 2, result.stderr);
  assert.match(lines[0] ?? "", /^Aviso de disco: target ocupa /);
  assert.match(lines[1] ?? "", /^Las rutas y las órdenes parten de /);
  assert.match(result.stdout, /^Disco: el proyecto ocupa /);
});

test("el aviso es solo de target: otra carpeta de compilación no avisa", async () => {
  const root = await project("modules", { "verify/node_modules/a/a.js": 3 });
  const result = budget(root, {
    SEALEDLINES_DISK_TARGET_WARN_KB: String(MIB),
  });
  assert.equal(result.status, 0, result.stderr);
  assert.equal(result.stderr, "");
  assert.match(result.stdout, /verify\/node_modules/);
});

test("una carpeta con nombre de compilación en otro sitio solo cuenta en el total", async () => {
  const root = await project("nested", { "crates/core/target/unit.rlib": 3 });
  const within = budget(root, { SEALEDLINES_DISK_BUILD_KB: String(MIB) });
  assert.equal(within.status, 0, within.stderr);
  assert.match(within.stdout, /^Disco: el proyecto ocupa [^;]*\.\n$/);
  const over = budget(root, { SEALEDLINES_DISK_PROJECT_KB: String(MIB) });
  assert.equal(over.status, 1);
});

test("un tope que no es un número se rechaza con 2", async () => {
  const result = budget(await usual(), { SEALEDLINES_DISK_BUILD_KB: "50G" });
  assert.equal(result.status, 2);
  assert.match(result.stderr, /«50G»/);
});

test("un argumento se rechaza con 2", () => {
  const result = run("sh", [SCRIPT, "--clean"]);
  assert.equal(result.status, 2);
  assert.match(result.stderr, /^Uso: /);
});
