// Bordes de los guiones de shell pequeños que la medida por mutación dejó sin prueba: lo que un
// guion incluido deja (y no deja) en el shell de quien lo incluye, desde qué carpeta trabaja
// cada uno y qué hace con sus temporales. Con las órdenes sustituidas, sobre un repositorio
// sintético.
import assert from "node:assert/strict";
import {
  mkdir,
  mkdtemp,
  readdir,
  realpath,
  rm,
  writeFile,
} from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { run } from "./lib/process.mjs";
import {
  POSIX,
  fakeCommands,
  isolatedCommands,
  logged,
  recorded,
  stagedRepository,
} from "./testing.mjs";

const OK =
  "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 9 filtered out\n";
// `cargo test` sustituto: anota lo que ve, imprime un resultado y, si se le pide, envía TERM.
const CARGO = `${recorded("cargo", `printf 'jobs=%s tope=%s en=%s\\n' "\${CARGO_BUILD_JOBS:-}" "$(ulimit -f)" "$(pwd -P)" >>"$FAKE_LOG"`)}
printf '%s' "\${FAKE_RESULT-${OK}}"
[ -z "\${FAKE_SIGNAL:-}" ] || kill -TERM "$PPID"`;

/** @type {string} */
let directory;
/** @type {string} */
let path;
/** @type {string} */
let root;
before(async () => {
  if (!POSIX) return;
  directory = await realpath(
    await mkdtemp(join(tmpdir(), "sealedlines-edges-")),
  );
  path = await fakeCommands(join(directory, "bin"), {
    cargo: CARGO,
    node: "printf 3",
  });
  root = await stagedRepository(join(directory, "repo"));
});
after(async () => {
  if (POSIX) await rm(directory, { recursive: true });
});

/**
 * Lanza una orden de shell desde otra carpeta, con temporales propios.
 * @param {string[]} order
 * @param {Record<string, string>} [env]
 */
async function launch(order, env = {}) {
  const log = join(directory, "lanzado.log");
  const tmp = join(directory, "tmp");
  await rm(log, { force: true });
  await rm(tmp, { recursive: true, force: true });
  await mkdir(tmp);
  const result = run("sh", order, {
    cwd: directory,
    env: { PATH: path, TMPDIR: tmp, FAKE_LOG: log, ...env },
  });
  return { ...result, launched: await logged(log), left: await readdir(tmp) };
}

test(
  "ignored-test trabaja desde la raíz, con los trabajos de Cargo acotados y el tope, y no deja su temporal",
  { skip: !POSIX },
  async () => {
    const script = `${root}/scripts/ignored-test.sh`;
    const result = await launch([script, "paquete", "prueba"], {
      SEALEDLINES_FILE_LIMIT_KB: "2048",
    });
    assert.equal(result.status, 0, result.stderr);
    assert.equal(result.stdout, OK);
    const [order, seen, ...rest] = result.launched;
    assert.equal(
      order,
      "cargo test --locked -p paquete prueba -- --ignored --nocapture",
    );
    assert.deepEqual(rest, []);
    const [, jobs, limit, where] =
      /^jobs=(\d*) tope=(\d+) en=(.*)$/.exec(seen ?? "") ?? [];
    assert.equal(jobs, "3");
    assert.ok(Number(limit) > 0 && Number(limit) <= 2048, seen);
    assert.equal(where, root);
    assert.deepEqual(result.left, []);

    // Diez pruebas ejecutadas no son una, y se dice cuántas.
    const ten = await launch([script, "paquete", "prueba"], {
      FAKE_RESULT: OK.replace("1 passed", "10 passed"),
    });
    assert.equal(ten.status, 1);
    assert.equal(
      ten.stderr,
      "Se esperaba ejecutar una prueba llamada «prueba» en paquete y se ejecutaron 10.\n",
    );
    assert.deepEqual(ten.left, []);

    // Una señal lo detiene con 1, sin dar la prueba por ejecutada, y el temporal tampoco queda.
    const stopped = await launch([script, "paquete", "prueba"], {
      FAKE_SIGNAL: "1",
    });
    assert.equal(stopped.status, 1);
    assert.equal(stopped.stdout, "");
    assert.deepEqual(stopped.left, []);

    // Sin dónde escribir los resultados se detiene ahí: ni lanza cargo ni sigue a ciegas.
    const failingBin = join(directory, "sin-mktemp");
    await fakeCommands(failingBin, { mktemp: "exit 1" });
    const nowhere = await launch([script, "paquete", "prueba"], {
      PATH: `${failingBin}:${path}`,
    });
    assert.notEqual(nowhere.status, 0);
    assert.deepEqual(nowhere.launched, []);
    assert.equal(nowhere.stderr.trim().split("\n").length, 1, nowhere.stderr);
  },
);

test(
  "lo que se incluye no deja variables suyas en el shell de quien lo incluye",
  { skip: !POSIX },
  async () => {
    const probe =
      'printf "%s" "${cargo_jobs-libre} ${file_limit_kb-libre} ${file_limit_blocks-libre} ${file_limit_now-libre}"';
    for (const env of [
      {},
      { SEALEDLINES_FILE_LIMIT_KB: "64" },
      { SEALEDLINES_FILE_LIMIT_KB: "unlimited" },
    ]) {
      const result = await launch(
        [
          "-euc",
          `cd "${root}"; . scripts/cargo-jobs.sh; . scripts/file-limit.sh; ${probe}`,
        ],
        env,
      );
      assert.equal(result.status, 0, result.stderr);
      assert.equal(result.stdout, "libre libre libre libre");
    }
  },
);

test(
  "sin Node, cargo-jobs no fija nada y lo dice",
  { skip: !POSIX },
  async () => {
    const bare = await isolatedCommands(join(directory, "sin-node"), {}, [
      "sh",
    ]);
    const result = run(
      "sh",
      [
        "-euc",
        '. scripts/cargo-jobs.sh; printf "%s" "${CARGO_BUILD_JOBS-sin fijar}"',
      ],
      { cwd: root, env: { PATH: bare } },
    );
    assert.equal(result.status, 0, result.stderr);
    assert.equal(result.stdout, "sin fijar");
    assert.equal(
      result.stderr,
      "Sin Node no se acotan los trabajos de Cargo: fija CARGO_BUILD_JOBS.\n",
    );
    // Con la variable dada no hace falta Node ni se dice nada.
    const given = run(
      "sh",
      ["-euc", '. scripts/cargo-jobs.sh; printf "%s" "$CARGO_BUILD_JOBS"'],
      { cwd: root, env: { PATH: bare, CARGO_BUILD_JOBS: "9" } },
    );
    assert.equal(given.stdout, "9");
    assert.equal(given.stderr, "");
  },
);

test(
  "limited.sh lanza también una orden sin argumentos",
  { skip: !POSIX },
  async () => {
    const result = await launch([`${root}/scripts/limited.sh`, "pwd"]);
    assert.equal(result.status, 0, result.stderr);
    assert.equal(result.stdout, `${directory}\n`);
  },
);

test(
  "el presupuesto de disco no mide otra carpeta si la indicada no existe",
  { skip: !POSIX },
  async () => {
    const result = await launch([`${root}/scripts/disk-budget.sh`], {
      SEALEDLINES_DISK_ROOT: join(directory, "no-existe"),
    });
    assert.notEqual(result.status, 0);
    assert.equal(result.stdout, "");
    assert.doesNotMatch(result.stderr, /Disco:/);
    await writeFile(join(directory, "archivo"), "x");
    const file = await launch([`${root}/scripts/disk-budget.sh`], {
      SEALEDLINES_DISK_ROOT: join(directory, "archivo"),
    });
    assert.notEqual(file.status, 0);
    assert.equal(file.stdout, "");
  },
);
