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
import { bundleArguments } from "./package.mjs";

// Sin argumentos se pide el paquete habitual de la plataforma; una plataforma sin él se
// rechaza con su nombre en lugar de pasar «undefined» a Tauri.
assert.deepEqual(bundleArguments([], "darwin"), ["--bundles", "app"]);
assert.deepEqual(bundleArguments([], "win32"), ["--bundles", "nsis"]);
assert.deepEqual(bundleArguments([], "linux"), ["--bundles", "deb"]);
assert.deepEqual(bundleArguments(["--no-bundle"], "freebsd"), ["--no-bundle"]);
assert.throws(() => bundleArguments([], "freebsd"), {
  message:
    "No hay paquete habitual para la plataforma freebsd: indícalo con --bundles o usa --no-bundle.",
});
// Un nombre heredado de Object.prototype tampoco es una plataforma.
assert.throws(() => bundleArguments([], "constructor"), /constructor/);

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
try {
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
  const report = async () =>
    JSON.parse(await readFile(join(directory, "artifacts/build.json"), "utf8"));
  assert.equal(
    run(process.execPath, ["scripts/package.mjs", "--no-bundle"]).status,
    0,
  );
  assert.equal((await report()).dirty, false);
  assert.equal((await report()).sourceChangedDuringBuild, false);
  assert.equal(
    run(process.execPath, ["scripts/package.mjs", "--no-bundle"], {
      SEALEDLINES_TEST_MUTATE: "yes",
    }).status,
    1,
  );
  assert.equal((await report()).sourceChangedDuringBuild, true);
  assert.equal((await report()).dirty, true);
  // Un archivo sin seguimiento no es un cambio del código: las salidas de
  // compilación de un clon limpio lo son. Uno preparado para confirmar, sí.
  await writeFile(join(directory, "cambio-sin-confirmar"), "ficticio");
  assert.equal(
    run(process.execPath, ["scripts/package.mjs", "--no-bundle"]).status,
    0,
  );
  assert.equal((await report()).dirty, false);
  assert.equal(run("git", ["add", "cambio-sin-confirmar"]).status, 0);
  assert.equal(
    run(process.execPath, ["scripts/package.mjs", "--no-bundle"]).status,
    0,
  );
  assert.equal((await report()).dirty, true);
  // Los fallos conservan su causa: estado de salida, señal y orden auxiliar que no arranca bien.
  const exited = run(process.execPath, ["scripts/package.mjs", "--no-bundle"], {
    SEALEDLINES_TEST_MUTATE: "exit",
  });
  assert.equal(exited.status, 3);
  assert.match(
    exited.stderr,
    /La compilación de Tauri no se completó \(estado 3\)\./,
  );
  if (process.platform !== "win32") {
    const killed = run(
      process.execPath,
      ["scripts/package.mjs", "--no-bundle"],
      { SEALEDLINES_TEST_MUTATE: "signal" },
    );
    assert.equal(killed.status, 1);
    assert.match(
      killed.stderr,
      /La compilación de Tauri no se completó \(señal SIGKILL\)\./,
    );
  }
  const noRepository = run(
    process.execPath,
    ["scripts/package.mjs", "--no-bundle"],
    { GIT_DIR: join(directory, "no-es-repositorio") },
  );
  assert.notEqual(noRepository.status, 0);
  assert.match(noRepository.stderr, /Falló git rev-parse \(estado 128\)/);
  assert.ok(!noRepository.stderr.includes("no-es-repositorio"));
  console.log(
    "Procedencia local: snapshot limpio, cambio durante compilación, árbol con cambios y causas de fallo comprobados.",
  );
} finally {
  await rm(directory, { recursive: true });
}
