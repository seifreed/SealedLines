// Entrada de la medida: lo único de `scripts/architecture/` que lee el disco o lanza procesos.
import { closeSync, openSync } from "node:fs";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { sha256 } from "../lib/hash.mjs";
import { field, parseJson, requireLists } from "../lib/json.mjs";
import { capture, run } from "../lib/process.mjs";
import { byCodeUnit, relativePosix, walkFiles } from "../lib/walk.mjs";
import { CONTRACT_DIRECTORIES, MANIFEST } from "./contracts.mjs";

/** @import { ClippyRun, Contracts, Dependency, Package, TestRun, Tree } from "./types.mjs" */

// Carpetas cuyo texto leen las medidas, y archivos sueltos de la raíz. Los que pueden faltar
// llevan `optional`: el resto son obligatorios y su ausencia detiene la medida.
const DIRECTORIES = ["crates", "src-tauri", "scripts", ".github/workflows"];
const FILES = ["Cargo.toml", "clippy.toml", "package.json"];
const OPTIONAL = [".cargo/config.toml"];
const TEXT = /\.(rs|toml|sh|mjs|yml)$/;
const SKIPPED = ["target", "node_modules", "gen", "icons"];
const BUFFER = 512 * 1024 * 1024;

/**
 * @param {string} root Raíz del repositorio.
 * @returns {Promise<Tree>}
 */
export async function readTree(root) {
  /** @type {Map<string, string>} */
  const tree = new Map();
  for (const directory of DIRECTORIES) {
    const files = walkFiles(join(root, directory), {
      compare: byCodeUnit,
      skip: (name) => SKIPPED.includes(name),
    });
    for await (const file of files)
      if (TEXT.test(file))
        tree.set(relativePosix(root, file), await readFile(file, "utf8"));
  }
  for (const file of FILES)
    tree.set(file, await readFile(join(root, file), "utf8"));
  for (const file of OPTIONAL) {
    const text = await readFile(join(root, file), "utf8").catch(
      () => undefined,
    );
    if (text !== undefined) tree.set(file, text);
  }
  return tree;
}

/**
 * @param {unknown} entry
 * @returns {Dependency}
 */
function dependencyOf(entry) {
  const name = field(entry, "name");
  const kind = field(entry, "kind");
  const features = field(entry, "features");
  if (typeof name !== "string" || !Array.isArray(features))
    throw new Error(
      "cargo metadata: dependencia sin nombre o sin características",
    );
  return {
    name,
    kind: typeof kind === "string" ? kind : null,
    features: features.filter((feature) => typeof feature === "string"),
  };
}

/**
 * @param {string} text Salida de `cargo metadata --no-deps`.
 * @returns {Package[]}
 */
export function parsePackages(text) {
  const metadata = requireLists(
    parseJson(text, "cargo metadata"),
    "cargo metadata",
    [["packages"]],
  );
  const packages = Array.isArray(metadata.packages) ? metadata.packages : [];
  return packages.map((entry) => {
    const name = field(entry, "name");
    const dependencies = field(entry, "dependencies");
    if (typeof name !== "string" || !Array.isArray(dependencies))
      throw new Error("cargo metadata: paquete sin nombre o sin dependencias");
    return { name, dependencies: dependencies.map(dependencyOf) };
  });
}

/**
 * @param {string} root
 * @returns {Package[]}
 */
export const readPackages = (root) =>
  parsePackages(
    capture(
      "cargo",
      ["metadata", "--format-version", "1", "--no-deps", "--locked"],
      {
        cwd: root,
        maxBuffer: BUFFER,
      },
    ),
  );

/**
 * Un pase de Clippy con los mismos argumentos que el control. Con los lints en `deny` un
 * incumplimiento detiene la compilación del crate: `--keep-going` deja ver también los de los
 * crates que no dependen de él.
 * @param {string} root
 * @returns {ClippyRun}
 */
export function runClippy(root) {
  const result = run(
    "cargo",
    [
      "clippy",
      "--workspace",
      "--all-targets",
      "--locked",
      "--keep-going",
      "--message-format=json",
      "--",
      "-D",
      "warnings",
    ],
    { cwd: root, maxBuffer: BUFFER, stdio: ["ignore", "pipe", "ignore"] },
  );
  return { failed: result.status !== 0, output: result.stdout ?? "" };
}

/**
 * Ejecuta las pruebas con la salida estándar y la de error en un mismo archivo, para conservar
 * el orden entre el anuncio de cada objetivo (stderr) y su resultado (stdout).
 * @param {string} root
 * @returns {Promise<TestRun>}
 */
async function runTests(root) {
  const directory = await mkdtemp(join(tmpdir(), "sealedlines-architecture-"));
  const path = join(directory, "tests.log");
  const output = openSync(path, "w");
  try {
    const result = run("cargo", ["test", "--workspace", "--locked"], {
      cwd: root,
      stdio: ["ignore", output, output],
    });
    closeSync(output);
    return { failed: result.status !== 0, log: await readFile(path, "utf8") };
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
}

/**
 * Salida de las pruebas. `reuse` es el registro de un `cargo test --workspace --locked` recién
 * hecho por quien llama; se juzga igual que una ejecución propia y, si no se puede leer, la
 * ejecución cuenta como fallida.
 * @param {string} root
 * @param {string | undefined} reuse Ruta del registro que se reutiliza, si la hay.
 * @returns {Promise<TestRun>}
 */
export async function readTests(root, reuse) {
  if (!reuse) return runTests(root);
  const log = await readFile(reuse, "utf8").catch(() => undefined);
  return { failed: log === undefined, log: log ?? "" };
}

/**
 * @param {string} root
 * @returns {Promise<Contracts>} El manifiesto versionado y la huella de cada archivo presente.
 */
export async function readContracts(root) {
  /** @type {Map<string, string>} */
  const actual = new Map();
  for (const directory of CONTRACT_DIRECTORIES) {
    const files = walkFiles(join(root, directory), { compare: byCodeUnit });
    for await (const file of files)
      actual.set(relativePosix(root, file), sha256(await readFile(file)));
  }
  return { manifest: await readFile(join(root, MANIFEST), "utf8"), actual };
}
