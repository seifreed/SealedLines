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
import { formatJson, parseJson, requireRecord } from "./lib/json.mjs";
import { platformTag } from "./lib/platform.mjs";
import { outcome, run } from "./lib/process.mjs";
import { rejects } from "./lib/options.mjs";

/**
 * Reconstrucción en curso: de dónde se clona, qué revisión y cómo se limpian los motivos.
 * @typedef {object} Job
 * @property {string} root Repositorio de origen.
 * @property {string} workspace Carpeta temporal de los clones.
 * @property {string} revision Revisión prevista.
 * @property {string} platform Plataforma y arquitectura.
 * @property {string} npm Ejecutable de npm con el que se lanzó la reconstrucción.
 * @property {(text: unknown) => string} clean Retira rutas personales de un motivo.
 */

/**
 * Evidencia que deja `scripts/package.mjs` en cada clon; se lee sin dar nada por supuesto.
 * @typedef {object} BuildReport
 * @property {string} [revision]
 * @property {string} [revisionAtEnd]
 * @property {boolean} [dirty]
 * @property {boolean} [sourceChangedDuringBuild]
 * @property {string} [platform]
 * @property {{ sha256?: string }} [executable]
 * @property {{ path?: string, sha256?: string }[]} [web]
 */

/**
 * Un intento de compilación y lo que se pudo comprobar de él.
 * @typedef {object} Attempt
 * @property {string} name
 * @property {string} status
 * @property {string} [step] Paso que falló.
 * @property {string} [reason] Motivo del fallo.
 * @property {boolean} valid
 * @property {string} [evidence] Por qué la evidencia no es válida.
 */

/**
 * Contenido de `artifacts/rebuild.json`.
 * @typedef {object} Result
 * @property {string} platform
 * @property {string} revision
 * @property {boolean} executableEqual
 * @property {boolean} webEqual
 * @property {boolean} valid
 * @property {Attempt[]} attempts
 * @property {BuildReport[]} builds
 */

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
/**
 * @param {string[]} prefixes
 * @returns {(text: unknown) => string}
 */
const cleaner = (prefixes) => (text) => {
  // `split` siempre devuelve al menos un elemento: la primera línea existe aunque esté vacía.
  const [firstLine = ""] = prefixes
    .reduce((value, prefix) => value.replaceAll(prefix, "…"), String(text))
    .split("\n");
  return firstLine.slice(0, 200);
};

/** @param {string} path */
function cloneEnvironment(path) {
  /** @type {NodeJS.ProcessEnv} */
  const env = { ...process.env, CARGO_TARGET_DIR: join(path, "target") };
  for (const key of INHERITED) delete env[key];
  return env;
}

/**
 * @param {Job} job
 * @param {string} path
 * @returns {{ step: string, command: string, args: string[], cwd?: string }[]}
 */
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
    args: [job.npm, "ci"],
  },
  {
    step: "package",
    command: process.execPath,
    args: ["scripts/package.mjs", "--no-bundle"],
  },
];

// Clona la revisión y la compila; devuelve el paso y el motivo del primer fallo, si lo hay.
/**
 * @param {Job} job
 * @param {string} name
 * @param {string} path
 */
function build(job, name, path) {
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

/**
 * @param {string} path
 * @returns {Promise<BuildReport>}
 */
async function readReport(path) {
  const name = "artifacts/build.json";
  const text = await readFile(join(path, name), "utf8").catch((error) => {
    const { code } = /** @type {NodeJS.ErrnoException} */ (error);
    throw new Error(`${name}: ${code ?? "ilegible"}`);
  });
  return requireRecord(parseJson(text, name), name);
}

// El mensaje nombra el campo que no cuadra, sin volcar valores del informe.
/**
 * @param {BuildReport} report
 * @param {Job} job
 */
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
/**
 * @param {Job} job
 * @param {string} name
 * @param {string} path
 */
async function collectEvidence(job, name, path) {
  /** @type {BuildReport | undefined} */
  let report;
  try {
    const loaded = await readReport(path);
    await writeFile(`artifacts/rebuild-${name}.json`, formatJson(loaded));
    report = loaded;
    checkReport(report, job);
    return { report, valid: true };
  } catch (error) {
    const evidence = job.clean(/** @type {Error} */ (error).message);
    console.error(`Reconstrucción ${name}: evidencia no válida (${evidence}).`);
    return { report, valid: false, evidence };
  }
}

/**
 * @param {Job} job
 * @param {string} name
 * @returns {Promise<{ attempt: Attempt, report: BuildReport | undefined }>}
 */
async function attemptBuild(job, name) {
  const path = join(job.workspace, "candidate");
  await rm(path, { recursive: true, force: true });
  try {
    const failure = build(job, name, path);
    const { report, ...evidence } = await collectEvidence(job, name, path);
    const status = failure ? "failed" : "completed";
    return { attempt: { name, status, ...failure, ...evidence }, report };
  } finally {
    await rm(path, { recursive: true, force: true });
  }
}

/**
 * @param {Result} result
 * @returns {Result}
 */
function compare(result) {
  const [first, second] = result.builds;
  const complete =
    result.builds.length === 2 && first !== undefined && second !== undefined;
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

/** @param {Result} result */
const save = (result) =>
  writeFile("artifacts/rebuild.json", formatJson(result));

/** @returns {Promise<Job>} */
async function prepare() {
  const root = process.cwd();
  const head = run("git", ["rev-parse", "HEAD"]);
  assert.equal(head.status, 0, "Se necesita un commit local");
  assert.ok(process.env.npm_execpath, "Ejecuta npm run rebuild");
  await mkdir("artifacts", { recursive: true });
  for (const name of NAMES)
    await rm(`artifacts/rebuild-${name}.json`, { force: true });
  // Lo último que se crea: desde aquí, `main` lo borra pase lo que pase.
  const workspace = await mkdtemp(join(tmpdir(), "sealedlines-rebuild-"));
  const prefixes = [
    await realpath(workspace),
    workspace,
    await realpath(root),
    root,
  ];
  return {
    root,
    workspace,
    revision: head.stdout.trim(),
    platform: platformTag(),
    npm: process.env.npm_execpath,
    clean: cleaner(prefixes),
  };
}

/**
 * Compila los dos clones, anota cada intento según termina y compara ejecutable y web.
 * @param {Job} job
 * @returns {Promise<Result>}
 */
async function rebuild(job) {
  /** @type {Result} */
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
  return result;
}

/**
 * Compila dos clones de la revisión actual y compara ejecutable y web; deja el resultado
 * en `artifacts/rebuild.json`. Los clones y sus `target` están en un temporal fuera del
 * proyecto, que `scripts/disk-budget.sh` no mide: se borra siempre, también si una
 * compilación falla o algo lanza. La evidencia de cada intento queda en `artifacts/`.
 * @param {string[]} args Argumentos de la línea de órdenes; no admite ninguno.
 * @returns {Promise<number>} 0 si ambas compilaciones son válidas y coinciden; 1 si no.
 */
export async function main(args) {
  if (rejects(args, [], "rebuild.mjs")) return 2;
  const job = await prepare();
  /** @type {Result} */
  let result;
  try {
    result = await rebuild(job);
  } finally {
    await rm(job.workspace, { recursive: true, force: true });
  }
  if (!result.valid) {
    console.error("Reconstrucción fallida: consulta artifacts/rebuild.json.");
    return 1;
  }
  console.log(
    "Dos clones de la revisión prevista: ejecutable y web coinciden; no se comparan instaladores.",
  );
  return 0;
}

if (import.meta.main) process.exitCode = await main(process.argv.slice(2));
