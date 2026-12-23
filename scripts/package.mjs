import { spawnSync } from "node:child_process";
import { readFile, readdir, writeFile, mkdir } from "node:fs/promises";
import { createHash } from "node:crypto";
import { homedir } from "node:os";
import { join, relative } from "node:path";

const root = process.cwd();
// Motivo de un proceso que no terminó bien: código de arranque, señal o estado de salida.
const outcome = (result) =>
  result.error?.code ??
  (result.signal ? `señal ${result.signal}` : `estado ${result.status}`);
// Primera línea útil de stderr sin rutas: los informes y registros no llevan rutas personales.
const excerpt = (text) =>
  (text ?? "")
    .split("\n")
    .map((line) => line.trim())
    .find(Boolean)
    ?.replace(/(?:[A-Za-z]:)?[\\/][^\s'"]*/g, "<ruta>")
    .slice(0, 200) ?? "";
const capture = (name, args, options = {}) => {
  const result = spawnSync(name, args, { encoding: "utf8", ...options });
  if (result.status !== 0) {
    const detail = excerpt(result.stderr);
    throw new Error(
      `Falló ${name} ${args[0] ?? ""} (${outcome(result)})${detail ? `: ${detail}` : ""}`,
    );
  }
  return result.stdout.trim();
};
const revision =
  process.env.SEALEDLINES_REVISION ?? capture("git", ["rev-parse", "HEAD"]);
const sourceStatus = () =>
  process.env.SEALEDLINES_SOURCE_DIRTY === undefined
    ? capture("git", ["status", "--porcelain"])
    : process.env.SEALEDLINES_SOURCE_DIRTY;
const statusBefore = sourceStatus();
const isDirty = (status) => status !== "" && status !== "false";
const env = {
  ...process.env,
  SEALEDLINES_REVISION: revision,
  SOURCE_DATE_EPOCH:
    process.env.SOURCE_DATE_EPOCH ??
    capture("git", ["show", "-s", "--format=%ct", "HEAD"]),
  TZ: "UTC",
  LC_ALL: "C",
  CARGO_INCREMENTAL: "0",
  CARGO_ENCODED_RUSTFLAGS: [
    process.env.CARGO_ENCODED_RUSTFLAGS,
    `--remap-path-prefix=${root}=/sealedlines`,
    `--remap-path-prefix=${process.env.CARGO_HOME ?? join(homedir(), ".cargo")}=/cargo`,
  ]
    .filter(Boolean)
    .join("\x1f"),
};
const args = process.argv.slice(2);
if (!args.length)
  args.push(
    "--bundles",
    { darwin: "app", win32: "nsis", linux: "deb" }[process.platform],
  );
const cli = join(root, "node_modules/@tauri-apps/cli/tauri.js");
const built = spawnSync(
  process.execPath,
  [cli, "build", ...args, "--", "--locked"],
  { env, stdio: "inherit" },
);
if (built.status !== 0) {
  console.error(`La compilación de Tauri no se completó (${outcome(built)}).`);
  process.exit(built.status ?? 1);
}
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
async function manifest(path, prefix = path) {
  const files = [];
  for (const entry of (await readdir(path, { withFileTypes: true })).sort(
    (a, b) => a.name.localeCompare(b.name),
  )) {
    const file = join(path, entry.name);
    if (entry.isDirectory()) files.push(...(await manifest(file, prefix)));
    else if (entry.isFile())
      files.push({
        path: relative(prefix, file).split("\\").join("/"),
        sha256: sha(await readFile(file)),
      });
  }
  return files;
}
const target = process.env.CARGO_TARGET_DIR ?? join(root, "target");
if (process.platform === "darwin" && !args.includes("--no-bundle")) {
  const signature = spawnSync(
    "codesign",
    [
      "--verify",
      "--deep",
      "--strict",
      join(target, "release/bundle/macos/SealedLines.app"),
    ],
    { stdio: "inherit" },
  );
  if (signature.status !== 0)
    throw new Error("El sellado técnico de la aplicación no es válido");
}
const executable = join(
  target,
  "release",
  process.platform === "win32" ? "sealedlines.exe" : "sealedlines",
);
const revisionAtEnd =
  process.env.SEALEDLINES_REVISION ?? capture("git", ["rev-parse", "HEAD"]);
const statusAfter = sourceStatus();
const sourceChangedDuringBuild =
  revisionAtEnd !== revision || statusBefore !== statusAfter;
const report = {
  revision,
  revisionAtEnd,
  sourceChangedDuringBuild,
  dirty:
    isDirty(statusBefore) || isDirty(statusAfter) || sourceChangedDuringBuild,
  platform: `${process.platform}-${process.arch}`,
  sourceDateEpoch: env.SOURCE_DATE_EPOCH,
  rust: capture("rustc", ["-vV"]),
  node: process.version,
  npm: process.env.npm_execpath
    ? capture(process.execPath, [process.env.npm_execpath, "--version"])
    : // En Windows npm es un .cmd y Node solo lo ejecuta a través del intérprete.
      capture("npm", ["--version"], { shell: process.platform === "win32" }),
  executable: { sha256: sha(await readFile(executable)) },
  web: await manifest("ui/dist"),
  bundles: await manifest(join(target, "release/bundle")).catch((error) => {
    if (args.includes("--no-bundle") && error.code === "ENOENT") return [];
    throw error;
  }),
};
await mkdir("artifacts", { recursive: true });
await writeFile("artifacts/build.json", JSON.stringify(report, null, 2) + "\n");
console.log(
  `Compilación ${report.platform}: evidencia local en artifacts/build.json (sin firma de procedencia).`,
);
if (sourceChangedDuringBuild) {
  console.error(
    "Cambió el código o la revisión durante la compilación. Repite desde un commit estable; este paquete no acredita esa revisión.",
  );
  process.exitCode = 1;
}
