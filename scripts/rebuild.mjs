import assert from "node:assert/strict";
import {
  mkdtemp,
  readFile,
  mkdir,
  writeFile,
  rm,
  realpath,
} from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { outcome, run } from "./lib/process.mjs";

const NAMES = ["A", "B"];
// Los clones tienen Git: no deben heredar metadatos de un archivo de fuentes.
const INHERITED = [
  "SEALEDLINES_REVISION",
  "SEALEDLINES_SOURCE_DIRTY",
  "SOURCE_DATE_EPOCH",
];
const SHA256 = /^[a-f0-9]{64}$/;

// Los motivos registrados no llevan rutas personales: se retira el prefijo del temporal y del
// repositorio, y se conserva solo la primera línea.
const cleaner = (prefixes) => (text) =>
  prefixes
    .reduce((value, prefix) => value.replaceAll(prefix, "…"), String(text))
    .split("\n")[0]
    .slice(0, 200);

function cloneEnvironment(path) {
  const env = { ...process.env, CARGO_TARGET_DIR: join(path, "target") };
  for (const key of INHERITED) delete env[key];
  return env;
}

const recipe = (job, path) => [
  {
    step: "git clone",
    command: "git",
    args: [
      "clone",
      "--no-hardlinks",
      "--no-checkout",
      "--quiet",
      job.root,
      path,
    ],
    cwd: job.root,
  },
  {
    step: "git checkout",
    command: "git",
    args: ["checkout", "--quiet", "--detach", job.revision],
  },
  {
    step: "npm ci",
    command: process.execPath,
    args: [process.env.npm_execpath, "ci"],
  },
  {
    step: "package",
    command: process.execPath,
    args: ["scripts/package.mjs", "--no-bundle"],
  },
];

// Clona la revisión y la compila; devuelve el paso y el motivo del primer fallo, si lo hay.
function build(job, name) {
  const path = join(job.workspace, name);
  const env = cloneEnvironment(path);
  for (const { step, command, args, cwd = path } of recipe(job, path)) {
    const child = run(command, args, { cwd, env, stdio: "inherit" });
    if (child.status === 0) continue;
    const failure = { step, reason: job.clean(outcome(child)) };
    console.error(
      `Reconstrucción ${name}: falló el paso «${failure.step}» (${failure.reason}).`,
    );
    return failure;
  }
  return null;
}

async function readReport(path) {
  try {
    return JSON.parse(
      await readFile(join(path, "artifacts/build.json"), "utf8"),
    );
  } catch (error) {
    const cause =
      error instanceof SyntaxError
        ? "JSON no válido"
        : (error.code ?? "ilegible");
    throw new Error(`artifacts/build.json: ${cause}`);
  }
}

// El mensaje nombra el campo que no cuadra, sin volcar valores del informe.
function checkReport(report, job) {
  assert.equal(
    report.revision,
    job.revision,
    "revision distinta de la prevista",
  );
  assert.equal(
    report.revisionAtEnd,
    job.revision,
    "revisionAtEnd distinta de la prevista",
  );
  assert.equal(report.dirty, false, "dirty: árbol con cambios");
  assert.equal(
    report.sourceChangedDuringBuild,
    false,
    "sourceChangedDuringBuild: el código cambió al compilar",
  );
  assert.equal(report.platform, job.platform, "platform distinta");
  assert.match(
    report.executable?.sha256 ?? "",
    SHA256,
    "executable.sha256 ausente o mal formado",
  );
  assert.ok(
    Array.isArray(report.web) && report.web.length > 0,
    "web: manifiesto vacío",
  );
  for (const file of report.web) {
    assert.ok(file?.path, "web: entrada sin path");
    assert.match(
      file.sha256 ?? "",
      SHA256,
      "web: sha256 ausente o mal formado",
    );
  }
}

// Copia la evidencia del clon y la valida; el informe se conserva aunque no sea válido.
async function collectEvidence(job, name) {
  let report;
  try {
    const loaded = await readReport(join(job.workspace, name));
    await writeFile(
      `artifacts/rebuild-${name}.json`,
      JSON.stringify(loaded, null, 2) + "\n",
    );
    report = loaded;
    checkReport(report, job);
    return { report, valid: true };
  } catch (error) {
    const evidence = job.clean(error.message);
    console.error(`Reconstrucción ${name}: evidencia no válida (${evidence}).`);
    return { report, valid: false, evidence };
  }
}

async function attemptBuild(job, name) {
  const failure = build(job, name);
  const { report, ...evidence } = await collectEvidence(job, name);
  const status = failure ? "failed" : "completed";
  return { attempt: { name, status, ...failure, ...evidence }, report };
}

function compare(result) {
  const [first, second] = result.builds;
  const complete = result.builds.length === 2;
  const executableEqual =
    complete && first.executable?.sha256 === second.executable?.sha256;
  const webEqual =
    complete && JSON.stringify(first.web) === JSON.stringify(second.web);
  const valid =
    result.attempts.every((a) => a.status === "completed" && a.valid) &&
    executableEqual &&
    webEqual;
  return { ...result, executableEqual, webEqual, valid };
}

const save = (result) =>
  writeFile("artifacts/rebuild.json", JSON.stringify(result, null, 2) + "\n");

async function prepare() {
  const root = process.cwd();
  const head = run("git", ["rev-parse", "HEAD"]);
  assert.equal(head.status, 0, "Se necesita un commit local");
  assert.ok(process.env.npm_execpath, "Ejecuta npm run rebuild");
  const workspace = await mkdtemp(join(tmpdir(), "sealedlines-rebuild-"));
  const prefixes = [
    await realpath(workspace),
    workspace,
    await realpath(root),
    root,
  ];
  await mkdir("artifacts", { recursive: true });
  for (const name of NAMES)
    await rm(`artifacts/rebuild-${name}.json`, { force: true });
  return {
    root,
    workspace,
    revision: head.stdout.trim(),
    platform: `${process.platform}-${process.arch}`,
    clean: cleaner(prefixes),
  };
}

/**
 * Compila dos clones de la revisión actual y compara ejecutable y web; deja el resultado
 * en `artifacts/rebuild.json`.
 * @returns {Promise<number>} 0 si ambas compilaciones son válidas y coinciden; 1 si no.
 */
export async function main() {
  const job = await prepare();
  let result = {
    platform: job.platform,
    revision: job.revision,
    executableEqual: false,
    webEqual: false,
    valid: false,
    attempts: [],
    builds: [],
  };
  for (const name of NAMES) {
    const { attempt, report } = await attemptBuild(job, name);
    result = {
      ...result,
      attempts: [...result.attempts, attempt],
      builds: report ? [...result.builds, report] : result.builds,
    };
    await save(result);
  }
  result = compare(result);
  await save(result);
  if (!result.valid) {
    console.error(
      `Reconstrucción fallida: consulta artifacts/rebuild.json; se conserva ${job.workspace}`,
    );
    return 1;
  }
  await rm(job.workspace, { recursive: true });
  console.log(
    "Dos clones de la revisión prevista: ejecutable y web coinciden; no se comparan instaladores.",
  );
  return 0;
}

if (import.meta.main) process.exitCode = await main();
