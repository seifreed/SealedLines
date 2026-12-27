// Ayudas de las pruebas del inventario; ningún script las importa. Montan un repositorio
// sintético (paquetes de Cargo y de npm inventados, con sus licencias) y lanzan en él
// `inventory.mjs` con `rustc`, `cargo` y `git` sustituidos.
import {
  mkdir,
  mkdtemp,
  readFile,
  realpath,
  rm,
  writeFile,
} from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { run } from "./lib/process.mjs";
import { HOST, REVISION, RUSTC } from "./inventory-fixture.mjs";
import { fakeCommands, logged, present } from "./testing.mjs";

/** @import { Fixture } from "./inventory-fixture.mjs" */

const SCRIPT = fileURLToPath(new URL("inventory.mjs", import.meta.url));

/**
 * Texto de `Cargo.lock` para los paquetes del repositorio sintético.
 * @param {Fixture} staged
 */
const cargoLock = ({ packages: all, checksums }) =>
  `version = 4\n${all
    .map(
      (p) =>
        `\n[[package]]\nname = "${p.name}"\nversion = "${p.version}"\n${
          checksums[p.name] ? `checksum = "${checksums[p.name]}"\n` : ""
        }`,
    )
    .join("")}`;

const COMMANDS = {
  rustc: `printf '%s\\n' "rustc $*" >>"$FAKE_LOG"
case "$*" in
  -vV) printf 'rustc 1.0.0 (ficticio)\\nhost: ${HOST}\\nrelease: 1.0.0\\n' ;;
  "--print sysroot") printf '%s\\n' "$FAKE_SYSROOT" ;;
  *) exit 64 ;;
esac`,
  cargo: `printf '%s\\n' "cargo $*" >>"$FAKE_LOG"
[ -z "\${FAKE_CARGO_FAILS:-}" ] || { printf 'error: sin red en /home/ficticio/.cargo\\n' >&2; exit 101; }
cat "$FAKE_METADATA"`,
  git: `printf '%s\\n' "git $*" >>"$FAKE_LOG"
case "$*" in
  "rev-parse HEAD") printf '%s\\n' ${REVISION} ;;
  "show -s --format=%ct HEAD") printf '86400\\n' ;;
  *) exit 64 ;;
esac`,
};

/**
 * Lo que deja una ejecución de `inventory.mjs`.
 * @typedef {object} Outcome
 * @property {number | null} status
 * @property {string} stdout
 * @property {string} stderr
 * @property {string[]} log Órdenes lanzadas, en orden.
 * @property {(name: string) => Promise<string | null>} artifact Texto de un archivo de `artifacts/`.
 */

/**
 * Monta el repositorio sintético y entrega con qué lanzar `inventory.mjs` en él.
 * @param {Fixture} staged Repositorio, quizá alterado.
 * @param {(launch: (args?: string[], env?: Record<string, string>) => Promise<Outcome>, root: string) => Promise<void>} check
 */
export async function inRepository(staged, check) {
  const root = await realpath(
    await mkdtemp(join(tmpdir(), "sealedlines-inventory-")),
  );
  try {
    const metadata = {
      packages: staged.packages.map((p) => ({
        ...p,
        manifest_path: join(root, p.manifest_path),
      })),
      resolve: { nodes: staged.nodes },
      // El grafo real pasa del mega: la salida de cargo no cabe en el tope por omisión.
      relleno: "x".repeat(2 * 1024 * 1024),
    };
    const files = {
      ...staged.files,
      "Cargo.lock": cargoLock(staged),
      "package-lock.json": JSON.stringify(staged.lock),
      "docs/third-party/sources.json": JSON.stringify(staged.sources),
      ".prueba/metadata.json": JSON.stringify(metadata),
      ".prueba/sysroot/bin/rustc": RUSTC,
      // El de otra plataforma, con otro contenido: no es el que se inventaría aquí.
      ".prueba/sysroot/bin/rustc.exe": "binario ficticio para Windows\n",
      ...staged.files,
    };
    for (const [file, content] of Object.entries(files)) {
      await mkdir(dirname(join(root, file)), { recursive: true });
      await writeFile(join(root, file), content);
    }
    const path = await fakeCommands(join(root, ".prueba/bin"), COMMANDS);
    const log = join(root, ".prueba/log");
    await check(async (args = [], env = {}) => {
      await rm(log, { force: true });
      const inherited = { ...process.env };
      delete inherited.SEALEDLINES_REVISION;
      delete inherited.SOURCE_DATE_EPOCH;
      const result = run(process.execPath, [SCRIPT, ...args], {
        cwd: root,
        env: {
          ...inherited,
          PATH: path,
          FAKE_LOG: log,
          FAKE_SYSROOT: join(root, ".prueba/sysroot"),
          FAKE_METADATA: join(root, ".prueba/metadata.json"),
          ...env,
        },
      });
      return {
        status: result.status,
        stdout: result.stdout,
        stderr: result.stderr,
        log: await logged(log),
        artifact: (name) =>
          readFile(join(root, "artifacts", name), "utf8").catch(() => null),
      };
    }, root);
  } finally {
    await rm(root, { recursive: true });
  }
}

/**
 * Una ejecución de `inventory.mjs` en el repositorio sintético, con lo que deja escrito.
 * @param {Fixture} staged Repositorio, quizá alterado.
 * @param {string[]} [args]
 * @param {Record<string, string>} [env]
 */
export async function inventoryOf(staged, args, env) {
  /** @type {{ status: number | null, stdout: string, stderr: string, log: string[], bom: string | null, review: string | null, licenses: string | null }[]} */
  const kept = [];
  await inRepository(staged, async (launch) => {
    const { status, stdout, stderr, log, artifact } = await launch(args, env);
    kept.push({
      status,
      stdout,
      stderr,
      log,
      bom: await artifact("SBOM.cdx.json"),
      review: await artifact("license-review.json"),
      licenses: await artifact("THIRD_PARTY_LICENSES.txt"),
    });
  });
  return present(kept[0]);
}
