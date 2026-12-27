import { readFile, writeFile, mkdir } from "node:fs/promises";
import { homedir } from "node:os";
import { join } from "node:path";
import { withCargoJobs } from "./lib/cargo-jobs.mjs";
import { sha256 } from "./lib/hash.mjs";
import { formatJson } from "./lib/json.mjs";
import { platformTag } from "./lib/platform.mjs";
import { capture, npmCommand, outcome, run } from "./lib/process.mjs";
import { byLocale, relativePosix, walkFiles } from "./lib/walk.mjs";

/**
 * Lo que se sabe de la compilación antes de redactar su informe.
 * @typedef {object} BuildRun
 * @property {string} revision Revisión al empezar.
 * @property {string} statusBefore Estado del árbol al empezar.
 * @property {NodeJS.ProcessEnv} env Entorno con el que se compiló.
 * @property {string[]} args Argumentos pasados a Tauri.
 */

/** Paquete habitual de cada plataforma de Node en la que se distribuye la aplicación. */
const DEFAULT_BUNDLE = new Map([
  ["darwin", "app"],
  ["win32", "nsis"],
  ["linux", "deb"],
]);

// Una variable declarada vacía (`VAR=`) cuenta como no declarada: una revisión, una fecha o una
// carpeta vacías no describen nada y dejarían la evidencia o los prefijos sin sentido.
const currentRevision = () =>
  process.env.SEALEDLINES_REVISION || capture("git", ["rev-parse", "HEAD"]);
// Solo cuentan los archivos seguidos: el repositorio no publica su lista de
// ignorados, así que en un clon limpio `node_modules/`, `target/` y el resto de
// salidas de compilación aparecen sin seguimiento y no son cambios del código.
const sourceStatus = () =>
  process.env.SEALEDLINES_SOURCE_DIRTY === undefined
    ? capture("git", ["status", "--porcelain", "--untracked-files=no"])
    : process.env.SEALEDLINES_SOURCE_DIRTY;
/** @param {string} status */
const isDirty = (status) => status !== "" && status !== "false";

// Entorno de una compilación repetible: revisión y fecha fijadas, sin rutas personales.
/**
 * @param {string} root
 * @param {string} revision
 * @returns {NodeJS.ProcessEnv}
 */
function buildEnvironment(root, revision) {
  const cargoHome = process.env.CARGO_HOME || join(homedir(), ".cargo");
  return {
    ...withCargoJobs(),
    SEALEDLINES_REVISION: revision,
    SOURCE_DATE_EPOCH:
      process.env.SOURCE_DATE_EPOCH ||
      capture("git", ["show", "-s", "--format=%ct", "HEAD"]),
    TZ: "UTC",
    LC_ALL: "C",
    CARGO_INCREMENTAL: "0",
    CARGO_ENCODED_RUSTFLAGS: [
      process.env.CARGO_ENCODED_RUSTFLAGS,
      `--remap-path-prefix=${root}=/sealedlines`,
      `--remap-path-prefix=${cargoHome}=/cargo`,
    ]
      .filter(Boolean)
      .join("\x1f"),
  };
}

/**
 * Argumentos para Tauri: los recibidos o, sin ninguno, el paquete habitual de la plataforma.
 * @param {string[]} argv Argumentos de la línea de órdenes.
 * @param {string} [platform] Plataforma de Node; por omisión, la actual.
 * @returns {string[]} Argumentos de `tauri build`.
 * @throws {Error} Sin argumentos en una plataforma que no tiene paquete habitual.
 */
export function bundleArguments(argv, platform = process.platform) {
  if (argv.length) return argv;
  const bundle = DEFAULT_BUNDLE.get(platform);
  if (bundle === undefined)
    throw new Error(
      `No hay paquete habitual para la plataforma ${platform}: indícalo con --bundles o usa --no-bundle.`,
    );
  return ["--bundles", bundle];
}

/** @param {string} directory */
async function manifest(directory) {
  const files = [];
  for await (const file of walkFiles(directory, { compare: byLocale }))
    files.push({
      path: relativePosix(directory, file),
      sha256: sha256(await readFile(file)),
    });
  return files;
}

/**
 * @param {string} target
 * @param {string[]} args
 */
async function bundleManifest(target, args) {
  try {
    return await manifest(join(target, "release/bundle"));
  } catch (error) {
    const { code } = /** @type {NodeJS.ErrnoException} */ (error);
    if (args.includes("--no-bundle") && code === "ENOENT") return [];
    throw error;
  }
}

/**
 * @param {string} target
 * @param {string[]} args
 */
function verifySignature(target, args) {
  if (process.platform !== "darwin" || args.includes("--no-bundle")) return;
  const app = join(target, "release/bundle/macos/SealedLines.app");
  const signature = run("codesign", ["--verify", "--deep", "--strict", app], {
    stdio: "inherit",
  });
  if (signature.status !== 0)
    throw new Error("El sellado técnico de la aplicación no es válido");
}

/** Versión de npm: la del que lanzó este guion o, sin él, la del npm de la ruta. */
function npmVersion() {
  if (process.env.npm_execpath)
    return capture(process.execPath, [process.env.npm_execpath, "--version"]);
  const npm = npmCommand(["--version"]);
  return capture(npm.name, npm.args, { shell: npm.shell });
}

/**
 * @param {BuildRun} build
 * @param {string} target
 */
async function buildReport(build, target) {
  const executable = join(
    target,
    "release",
    process.platform === "win32" ? "sealedlines.exe" : "sealedlines",
  );
  const revisionAtEnd = currentRevision();
  const statusAfter = sourceStatus();
  const sourceChangedDuringBuild =
    revisionAtEnd !== build.revision || build.statusBefore !== statusAfter;
  return {
    revision: build.revision,
    revisionAtEnd,
    sourceChangedDuringBuild,
    // Un árbol que se ensucia al compilar ya cuenta como cambio durante la compilación.
    dirty: isDirty(build.statusBefore) || sourceChangedDuringBuild,
    platform: platformTag(),
    sourceDateEpoch: build.env.SOURCE_DATE_EPOCH,
    rust: capture("rustc", ["-vV"]),
    node: process.version,
    npm: npmVersion(),
    executable: { sha256: sha256(await readFile(executable)) },
    web: await manifest("ui/dist"),
    bundles: await bundleManifest(target, build.args),
  };
}

/**
 * Compila la aplicación con Tauri y deja la evidencia local en `artifacts/build.json`.
 * @param {string[]} args Argumentos de la línea de órdenes, que pasan a `tauri build`.
 * @returns {Promise<number>} Código de salida: el de Tauri si falla, 1 si el código cambió
 *   durante la compilación y 0 en otro caso.
 */
export async function main(args) {
  const root = process.cwd();
  const revision = currentRevision();
  const statusBefore = sourceStatus();
  const env = buildEnvironment(root, revision);
  const bundles = bundleArguments(args);
  const cli = join(root, "node_modules/@tauri-apps/cli/tauri.js");
  const built = run(
    process.execPath,
    [cli, "build", ...bundles, "--", "--locked"],
    {
      env,
      stdio: "inherit",
    },
  );
  if (built.status !== 0) {
    console.error(
      `La compilación de Tauri no se completó (${outcome(built)}).`,
    );
    return built.status ?? 1;
  }
  const target = process.env.CARGO_TARGET_DIR || join(root, "target");
  verifySignature(target, bundles);
  const report = await buildReport(
    { revision, statusBefore, env, args: bundles },
    target,
  );
  await mkdir("artifacts", { recursive: true });
  await writeFile("artifacts/build.json", formatJson(report));
  console.log(
    `Compilación ${report.platform}: evidencia local en artifacts/build.json (sin firma de procedencia).`,
  );
  if (!report.sourceChangedDuringBuild) return 0;
  console.error(
    "Cambió el código o la revisión durante la compilación. Repite desde un commit estable; este paquete no acredita esa revisión.",
  );
  return 1;
}

if (import.meta.main) process.exitCode = await main(process.argv.slice(2));
