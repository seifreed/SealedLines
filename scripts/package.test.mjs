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
import { buildEnvironment, bundleArguments } from "./package.mjs";

test("sin argumentos se pide el paquete habitual de la plataforma, y una sin él se rechaza por su nombre", () => {
  assert.deepEqual(bundleArguments([], "darwin"), ["--bundles", "app"]);
  assert.deepEqual(bundleArguments([], "win32"), ["--bundles", "nsis"]);
  assert.deepEqual(bundleArguments([], "linux"), ["--bundles", "deb"]);
  assert.deepEqual(bundleArguments(["--no-bundle"], "freebsd"), [
    "--no-bundle",
  ]);
  // En lugar de pasar «undefined» a Tauri.
  assert.throws(() => bundleArguments([], "freebsd"), {
    message:
      "No hay paquete habitual para la plataforma freebsd: indícalo con --bundles o usa --no-bundle.",
  });
  // Un nombre heredado de Object.prototype tampoco es una plataforma.
  assert.throws(() => bundleArguments([], "constructor"), /constructor/);
});

test("el enlace MSVC fija la fecha PE y la ruta PDB", () => {
  const flags =
    buildEnvironment(
      "/clon",
      "revisión",
      "win32",
    ).CARGO_ENCODED_RUSTFLAGS?.split("\x1f") ?? [];
  assert.ok(flags.includes("-Clink-arg=/Brepro"));
  assert.ok(flags.includes("-Clink-arg=/PDBALTPATH:%_PDB%"));
});

const directory = await mkdtemp(join(tmpdir(), "sealedlines-package-test-"));
const env = { ...process.env };
delete env.SEALEDLINES_REVISION;
delete env.SEALEDLINES_SOURCE_DIRTY;
/**
 * @param {string} name
 * @param {string[]} args
 * @param {NodeJS.ProcessEnv} [extra]
 */
function run(name, args, extra = {}) {
  return spawnSync(name, args, {
    cwd: directory,
    env: { ...env, ...extra },
    encoding: "utf8",
  });
}
/** Ejecuta la receta sin empaquetar, con el sustituto de Tauri en el modo indicado. */
const recipe = (/** @type {NodeJS.ProcessEnv} */ extra = {}) =>
  run(process.execPath, ["scripts/package.mjs", "--no-bundle"], extra);
const report = async () =>
  JSON.parse(await readFile(join(directory, "artifacts/build.json"), "utf8"));

// Los casos comparten un repositorio de ensayo y van en orden: cada uno parte de lo que dejó el
// anterior, como las compilaciones sucesivas de un mismo clon.
before(async () => {
  await mkdir(join(directory, "scripts"));
  await mkdir(join(directory, "node_modules/@tauri-apps/cli"), {
    recursive: true,
  });
  await copyFile("scripts/package.mjs", join(directory, "scripts/package.mjs"));
  await cp("scripts/lib", join(directory, "scripts/lib"), { recursive: true });
  await writeFile(
    join(directory, ".gitignore"),
    "node_modules/\ntarget/\nui/dist/\nartifacts/\n",
  );
  // El sustituto comprueba la receta de procedencia, no pretende compilar una aplicación.
  await writeFile(
    join(directory, "node_modules/@tauri-apps/cli/tauri.js"),
    `
const fs = require('node:fs');
fs.mkdirSync('target/release', {recursive:true});
fs.mkdirSync('ui/dist', {recursive:true});
fs.writeFileSync('target/release/' + (process.platform === 'win32' ? 'sealedlines.exe' : 'sealedlines'), 'EJECUTABLE FICTICIO');
fs.writeFileSync('ui/dist/index.html', 'INTERFAZ FICTICIA');
if (process.env.SEALEDLINES_TEST_MUTATE === 'exit') { console.error('FALLO FICTICIO'); process.exit(3); }
if (process.env.SEALEDLINES_TEST_MUTATE === 'signal') process.kill(process.pid, 'SIGKILL');
if (process.env.SEALEDLINES_TEST_MUTATE === 'yes') {
  const result = require('node:child_process').spawnSync('git', ['commit', '--quiet', '--allow-empty', '-m', 'Cambio durante compilación']);
  if (result.status !== 0) process.exit(1);
}
`,
  );
  for (const args of [
    ["init", "--quiet"],
    ["config", "user.name", "Ensayo sintético"],
    ["config", "user.email", "ensayo@example.invalid"],
    ["add", "."],
    ["commit", "--quiet", "-m", "Snapshot de ensayo"],
  ])
    assert.equal(run("git", args).status, 0);
});
after(() => rm(directory, { recursive: true }));

test("un snapshot limpio se anota sin cambios", async () => {
  assert.equal(recipe().status, 0);
  assert.equal((await report()).dirty, false);
  assert.equal((await report()).sourceChangedDuringBuild, false);
});

test("un commit durante la compilación detiene la receta y queda anotado", async () => {
  assert.equal(recipe({ SEALEDLINES_TEST_MUTATE: "yes" }).status, 1);
  assert.equal((await report()).sourceChangedDuringBuild, true);
  assert.equal((await report()).dirty, true);
});

test("un archivo sin seguimiento no es un cambio del código; uno preparado para confirmar, sí", async () => {
  // Las salidas de compilación de un clon limpio son archivos sin seguimiento.
  await writeFile(join(directory, "cambio-sin-confirmar"), "ficticio");
  assert.equal(recipe().status, 0);
  assert.equal((await report()).dirty, false);
  assert.equal(run("git", ["add", "cambio-sin-confirmar"]).status, 0);
  assert.equal(recipe().status, 0);
  assert.equal((await report()).dirty, true);
});

test("una compilación que termina mal conserva su estado de salida", () => {
  const exited = recipe({ SEALEDLINES_TEST_MUTATE: "exit" });
  assert.equal(exited.status, 3);
  assert.match(
    exited.stderr,
    /La compilación de Tauri no se completó \(estado 3\)\./,
  );
});

test(
  "una compilación detenida por una señal la nombra",
  { skip: process.platform === "win32" && "Windows no tiene señales" },
  () => {
    const killed = recipe({ SEALEDLINES_TEST_MUTATE: "signal" });
    assert.equal(killed.status, 1);
    assert.match(
      killed.stderr,
      /La compilación de Tauri no se completó \(señal SIGKILL\)\./,
    );
  },
);

test("fuera de un repositorio falla la orden de git, sin rutas en el mensaje", () => {
  const noRepository = recipe({
    GIT_DIR: join(directory, "no-es-repositorio"),
  });
  assert.notEqual(noRepository.status, 0);
  assert.match(noRepository.stderr, /Falló git rev-parse \(estado 128\)/);
  assert.ok(!noRepository.stderr.includes("no-es-repositorio"));
});
