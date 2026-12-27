// El presupuesto de disco con sus topes de verdad (80, 50 y 15 GiB). Ninguna prueba puede
// llenar tanto disco: aquí `du` es un sustituto que contesta los tamaños que se le indican, y lo
// que se prueba es qué decide el guion con ellos. Las medidas reales están en
// `disk-budget.test.mjs`, con topes pequeños.
import assert from "node:assert/strict";
import { mkdtemp, realpath, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { run } from "./lib/process.mjs";
import { POSIX, fakeCommands, logged, stagedRepository } from "./testing.mjs";

const GIB = 1024 * 1024;
const DU = `printf '%s\\n' "$* en $(pwd -P)" >>"$FAKE_LOG"
cat "$FAKE_DU"
exit "\${FAKE_DU_STATUS:-0}"`;
const KINDS = [
  "target",
  "target/ios/DerivedData",
  "node_modules",
  "verify/node_modules",
  "lint/node_modules",
  "mobile/android/app/build",
  "mobile/android/build",
  "mobile/android/.gradle",
];

/** @type {string} */
let directory;
/** @type {string} */
let path;
/** @type {string} */
let root;
before(async () => {
  // La ruta real: el guion dice desde dónde parten sus rutas, y un temporal puede ser un enlace.
  directory = await realpath(
    await mkdtemp(join(tmpdir(), "sealedlines-disk-defaults-")),
  );
  path = await fakeCommands(join(directory, "bin"), { du: DU });
  root = await stagedRepository(join(directory, "proyecto"));
  await stagedRepository(join(root, ".claude/worktrees/rama"));
});
after(() => rm(directory, { recursive: true }));

/**
 * Lanza el guion con los topes por omisión sobre lo que `du` diría de estas carpetas.
 * @param {Record<string, number>} sizes Tamaño en KiB por ruta; «.» es la carpeta entera.
 * @param {{ script?: string, env?: Record<string, string> }} [options]
 */
async function budget(sizes, { script = root, env = {} } = {}) {
  const listing = join(directory, "du.txt");
  const log = join(directory, "du.log");
  await writeFile(
    listing,
    Object.entries(sizes)
      .map(([folder, kb]) => `${kb}\t${folder === "." ? "." : `./${folder}`}\n`)
      .join(""),
  );
  await rm(log, { force: true });
  /** @type {NodeJS.ProcessEnv} */
  const all = {
    ...process.env,
    PATH: path,
    FAKE_DU: listing,
    FAKE_LOG: log,
    ...env,
  };
  for (const name of Object.keys(all))
    if (name.startsWith("SEALEDLINES_DISK_") && !(name in env))
      delete all[name];
  const result = run("sh", [`${script}/scripts/disk-budget.sh`], {
    cwd: directory,
    env: all,
  });
  return { ...result, measured: await logged(log) };
}
const here = () => run("sh", ["-c", "pwd -P"], { cwd: root }).stdout.trim();
const FROM = () => `Las rutas y las órdenes parten de ${here()}\n`;

test(
  "sin variables, los topes son 80 GiB para el proyecto, 50 por carpeta de compilación y 15 de aviso",
  { skip: !POSIX },
  async () => {
    const full = await budget({
      target: 15 * GIB,
      node_modules: 50 * GIB,
      crates: 3,
      ".": 80 * GIB,
    });
    assert.equal(full.status, 0, full.stderr);
    assert.equal(full.stderr, "");
    assert.equal(
      full.stdout,
      "Disco: el proyecto ocupa 80.0 GiB de 80.0 GiB; la mayor carpeta de compilación, node_modules, 50.0 GiB de 50.0 GiB.\n",
    );
    // Un solo recorrido, en KiB, de la carpeta del proyecto.
    assert.deepEqual(full.measured, [`-k . en ${here()}`]);

    const project = await budget({ target: GIB, ".": 80 * GIB + 1 });
    assert.equal(project.status, 1);
    assert.equal(project.stdout, "");
    assert.equal(
      project.stderr,
      "Disco: la carpeta del proyecto ocupa 80.0 GiB y su tope es 80.0 GiB. Sus carpetas de compilación:\n" +
        "  1.0 GiB  target  ->  sh scripts/target-clean.sh (lo acumulado del proyecto) o rm -rf target (todo)\n" +
        FROM(),
    );

    const warned = await budget({ target: 15 * GIB + 1, ".": 20 * GIB });
    assert.equal(warned.status, 0);
    assert.equal(
      warned.stderr,
      "Aviso de disco: target ocupa 15.0 GiB, más de 15.0 GiB: es acumulación de compilaciones anteriores. Límpiala con: sh scripts/target-clean.sh (lo acumulado del proyecto) o rm -rf target (todo)\n" +
        FROM(),
    );
    assert.equal(
      warned.stdout,
      "Disco: el proyecto ocupa 20.0 GiB de 80.0 GiB; la mayor carpeta de compilación, target, 15.0 GiB de 50.0 GiB.\n",
    );
  },
);

test(
  "cada carpeta de compilación tiene su tope de 50 GiB y su orden de limpieza",
  { skip: !POSIX },
  async () => {
    for (const kind of KINDS) {
      const result = await budget({ [kind]: 50 * GIB + 1, ".": 60 * GIB });
      assert.equal(result.status, 1, kind);
      const clean = {
        target:
          "sh scripts/target-clean.sh (lo acumulado del proyecto) o rm -rf target (todo)",
        node_modules: "rm -rf node_modules (vuelve con npm ci)",
        "verify/node_modules": "rm -rf verify/node_modules (vuelve con npm ci)",
        "lint/node_modules": "rm -rf lint/node_modules (vuelve con npm ci)",
      }[kind];
      assert.equal(
        result.stderr,
        `Disco: ${kind} ocupa 50.0 GiB y el tope de una carpeta de compilación es 50.0 GiB. Límpiala con: ${clean ?? `rm -rf ${kind}`}\n${FROM()}`,
        kind,
      );
      assert.equal(result.stdout, "", kind);
      // En un worktree cuenta igual, y la orden es la de ese worktree.
      const inside = `.claude/worktrees/rama/${kind}`;
      const nested = await budget({ [inside]: 50 * GIB + 1, ".": 60 * GIB });
      assert.equal(nested.status, 1, inside);
      assert.match(
        nested.stderr,
        new RegExp(
          `^Disco: \\.claude/worktrees/rama/${kind.replace(".", "\\.")} ocupa 50\\.0 GiB .*; si el worktree ya está integrado, git worktree remove \\.claude/worktrees/rama\n`,
        ),
        inside,
      );
    }
    // Lo demás solo cuenta en el total, por grande que sea, y el aviso es solo de `target`.
    const other = await budget({
      "crates/target": 60 * GIB,
      "node_modules/target": 60 * GIB,
      "target/debug": 60 * GIB,
      "mobile/android/app": 60 * GIB,
      ".claude/worktrees": 60 * GIB,
      node_modules: 20 * GIB,
      target: 2 * GIB,
      ".": 70 * GIB,
    });
    assert.equal(other.status, 0, other.stderr);
    assert.equal(other.stderr, "");
    assert.equal(
      other.stdout,
      "Disco: el proyecto ocupa 70.0 GiB de 80.0 GiB; la mayor carpeta de compilación, node_modules, 20.0 GiB de 50.0 GiB.\n",
    );
  },
);

test(
  "el proyecto por encima de su tope lista todas sus carpetas de compilación, y cada fallo se dice",
  { skip: !POSIX },
  async () => {
    const result = await budget({
      target: 51 * GIB,
      "lint/node_modules": GIB / 2,
      ".claude/worktrees/rama/target": 16 * GIB,
      ".": 81 * GIB,
    });
    assert.equal(result.status, 1);
    assert.equal(
      result.stderr,
      [
        "Disco: target ocupa 51.0 GiB y el tope de una carpeta de compilación es 50.0 GiB. Límpiala con: sh scripts/target-clean.sh (lo acumulado del proyecto) o rm -rf target (todo)",
        "Aviso de disco: .claude/worktrees/rama/target ocupa 16.0 GiB, más de 15.0 GiB: es acumulación de compilaciones anteriores. Límpiala con: sh .claude/worktrees/rama/scripts/target-clean.sh (lo acumulado del proyecto) o rm -rf .claude/worktrees/rama/target (todo); si el worktree ya está integrado, git worktree remove .claude/worktrees/rama",
        "Disco: la carpeta del proyecto ocupa 81.0 GiB y su tope es 80.0 GiB. Sus carpetas de compilación:",
        "  51.0 GiB  target  ->  sh scripts/target-clean.sh (lo acumulado del proyecto) o rm -rf target (todo)",
        "  0.5 GiB  lint/node_modules  ->  rm -rf lint/node_modules (vuelve con npm ci)",
        "  16.0 GiB  .claude/worktrees/rama/target  ->  sh .claude/worktrees/rama/scripts/target-clean.sh (lo acumulado del proyecto) o rm -rf .claude/worktrees/rama/target (todo); si el worktree ya está integrado, git worktree remove .claude/worktrees/rama",
        FROM(),
      ].join("\n"),
    );
    // Sin ninguna carpeta de compilación no hay «la mayor».
    const bare = await budget({ crates: 5, ".": GIB });
    assert.equal(
      bare.stdout,
      "Disco: el proyecto ocupa 1.0 GiB de 80.0 GiB.\n",
    );
  },
);

test(
  "lanzado desde un worktree mide el proyecto que lo contiene; con otra raíz, esa",
  { skip: !POSIX },
  async () => {
    const inside = await budget(
      { ".": GIB },
      { script: `${root}/.claude/worktrees/rama` },
    );
    assert.equal(inside.status, 0, inside.stderr);
    assert.deepEqual(inside.measured, [`-k . en ${here()}`]);
    const elsewhere = run("sh", ["-c", "pwd -P"], { cwd: directory });
    const given = await budget(
      { ".": GIB },
      { env: { SEALEDLINES_DISK_ROOT: directory } },
    );
    assert.deepEqual(given.measured, [`-k . en ${elsewhere.stdout.trim()}`]);
  },
);

test(
  "si du no llega al total no se da nada por medido, y si falla habiendo llegado, vale",
  { skip: !POSIX },
  async () => {
    const cut = await budget({ target: GIB });
    assert.equal(cut.status, 2);
    assert.equal(cut.stdout, "");
    assert.equal(
      cut.stderr,
      "No se pudo medir la carpeta del proyecto con du.\n",
    );
    // Otra compilación borró un archivo durante el recorrido: du avisa, pero midió.
    const raced = await budget(
      { target: GIB, ".": 2 * GIB },
      { env: { FAKE_DU_STATUS: "1" } },
    );
    assert.equal(raced.status, 0, raced.stderr);
    assert.match(raced.stdout, /^Disco: el proyecto ocupa 2\.0 GiB /);
    // Cada tope se comprueba antes de medir.
    for (const name of ["PROJECT_KB", "BUILD_KB", "TARGET_WARN_KB"])
      for (const wrong of ["1.5", "-1", "1 2", "x"]) {
        const result = await budget(
          { ".": 1 },
          { env: { [`SEALEDLINES_DISK_${name}`]: wrong } },
        );
        assert.equal(result.status, 2, `${name}=${wrong}`);
        assert.equal(
          result.stderr,
          `Los topes de disco son números enteros de KiB; se recibió «${wrong}».\n`,
        );
        assert.deepEqual(result.measured, []);
      }
  },
);
