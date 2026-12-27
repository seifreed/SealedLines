// Guiones que lanzan una herramienta (`target-clean.sh`, `cargo-tools.sh`, `windows-lint.sh` y
// `sbom.sh`), en un repositorio sintético y con esa herramienta sustituida: qué le piden, con qué
// opciones, y qué hacen cuando falta o falla.
import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { run } from "./lib/process.mjs";
import {
  POSIX,
  isolatedCommands,
  logged,
  recorded,
  stagedRepository,
} from "./testing.mjs";

const TOOLS = "cargo-audit=1.2.3\ncargo-machete=4.5.6\nsbom-tools=7.8.9\n";
// Lo que usan los guiones del sistema, además de las órdenes sustituidas.
const SYSTEM = [
  "sh",
  "dirname",
  "sed",
  "tr",
  "wc",
  "grep",
  "head",
  "du",
  "cut",
  "rm",
  "cat",
];
const SEEN = `printf '%s\\n' "jobs=\${CARGO_BUILD_JOBS:-} tope=$(ulimit -f) cc=\${CC_x86_64_pc_windows_gnu:-} cxx=\${CXX_x86_64_pc_windows_gnu:-} ar=\${AR_x86_64_pc_windows_gnu:-} ranlib=\${RANLIB_x86_64_pc_windows_gnu:-}" >>"$FAKE_SEEN"`;
const FAKES = {
  cargo: recorded("cargo", SEEN),
  node: recorded("node", "printf 3"),
  rustup: recorded("rustup", `printf '%s\\n' \${FAKE_TARGETS:-}`),
  "x86_64-w64-mingw32-gcc": "exit 0",
  "sbom-tools": `if [ "$1" = --version ]; then printf 'sbom-tools %s\\n%s\\n' "\${FAKE_VERSION:-7.8.9}" "\${FAKE_SECOND:-otra línea}"; exit 0; fi
${recorded("sbom-tools")}`,
};

/** @type {string} */
let directory;
/** @type {string} */
let path;
before(async () => {
  directory = await mkdtemp(join(tmpdir(), "sealedlines-tools-"));
  path = await isolatedCommands(join(directory, "bin"), FAKES, SYSTEM);
});
after(() => rm(directory, { recursive: true }));

/**
 * Lanza un guion del repositorio sintético `name` y devuelve, además, lo que lanzó.
 * @param {string} name
 * @param {string[]} order Guion, desde la raíz, y sus argumentos.
 * @param {{ env?: Record<string, string>, cwd?: string, without?: string }} [options]
 */
async function launch(
  name,
  [script, ...args],
  { env = {}, cwd, without } = {},
) {
  const root = await stagedRepository(join(directory, name), {
    "scripts/tools.properties": TOOLS,
  });
  const log = join(root, "lanzado.log");
  const seen = join(root, "visto.log");
  await rm(log, { force: true });
  await rm(seen, { force: true });
  let bin = path;
  if (without !== undefined) {
    // El mismo PATH sin esa orden: como en un equipo que no la tiene.
    const rest = Object.fromEntries(
      Object.entries(FAKES).filter(([name]) => name !== without),
    );
    bin = await isolatedCommands(
      join(directory, `sin-${without}`),
      rest,
      SYSTEM,
    );
  }
  const result = run("sh", [`${root}/${script}`, ...args], {
    cwd: cwd ?? root,
    env: { PATH: bin, FAKE_LOG: log, FAKE_SEEN: seen, ...env },
  });
  return {
    ...result,
    root,
    launched: await logged(log),
    seen: await logged(seen),
  };
}

test(
  "target-clean borra lo acumulado del proyecto y la cobertura; con --dry-run solo lo dice",
  { skip: !POSIX },
  async () => {
    /** @param {string} name @param {string} [target] */
    const withCoverage = async (name, target = "target") => {
      const folder = join(directory, name, target, "llvm-cov-target");
      await mkdir(folder, { recursive: true });
      await writeFile(join(folder, "medida.profraw"), "x".repeat(4096));
      return folder;
    };
    const coverage = await withCoverage("limpia");
    const cleaned = await launch("limpia", ["scripts/target-clean.sh"], {
      cwd: directory,
    });
    assert.equal(cleaned.status, 0, cleaned.stderr);
    assert.deepEqual(cleaned.launched, ["cargo clean --workspace"]);
    assert.equal(cleaned.stdout, "Borrado target/llvm-cov-target.\n");
    assert.equal(existsSync(coverage), false);

    const kept = await withCoverage("ensayo");
    const dry = await launch("ensayo", [
      "scripts/target-clean.sh",
      "--dry-run",
    ]);
    assert.equal(dry.status, 0, dry.stderr);
    assert.deepEqual(dry.launched, ["cargo clean --workspace --dry-run"]);
    assert.match(
      dry.stdout,
      /^Se borraría target\/llvm-cov-target \([1-9]\d* KiB\)\.\n$/,
    );
    assert.equal(existsSync(join(kept, "medida.profraw")), true);

    // Con otra carpeta de compilación actúa sobre esa, y sin cobertura no dice nada.
    const other = await withCoverage("otra", "salida");
    const moved = await launch("otra", ["scripts/target-clean.sh"], {
      env: { CARGO_TARGET_DIR: "salida" },
    });
    assert.equal(moved.stdout, "Borrado salida/llvm-cov-target.\n");
    assert.equal(existsSync(other), false);
    const none = await launch("vacia", ["scripts/target-clean.sh"]);
    assert.equal(none.status, 0, none.stderr);
    assert.equal(none.stdout, "");
  },
);

test(
  "target-clean rechaza lo que no conoce sin tocar nada, y si cargo falla no borra la cobertura",
  { skip: !POSIX },
  async () => {
    for (const args of [["--force"], ["--dry-run", "--dry-run"], [""]]) {
      const result = await launch("uso", ["scripts/target-clean.sh", ...args]);
      assert.equal(result.status, 2, args.join(" "));
      assert.equal(
        result.stderr,
        "Uso: sh scripts/target-clean.sh [--dry-run]\n",
      );
      assert.deepEqual(result.launched, []);
    }
    const folder = join(directory, "fallo/target/llvm-cov-target");
    await mkdir(folder, { recursive: true });
    const failed = await launch("fallo", ["scripts/target-clean.sh"], {
      env: { FAKE_FAILS: "cargo clean --workspace", FAKE_STATUS: "9" },
    });
    assert.equal(failed.status, 9);
    assert.equal(failed.stdout, "");
    assert.equal(existsSync(folder), true);
  },
);

test(
  "cargo-tools instala cada herramienta en su versión fijada, con --locked y con el tope",
  { skip: !POSIX },
  async () => {
    const result = await launch(
      "herramientas",
      ["scripts/cargo-tools.sh", "cargo-audit cargo-machete"],
      { cwd: directory, env: { SEALEDLINES_FILE_LIMIT_KB: "2048" } },
    );
    assert.equal(result.status, 0, result.stderr);
    assert.deepEqual(result.launched, [
      "node scripts/cargo-jobs.mjs",
      "cargo install cargo-audit --version 1.2.3 --locked",
      "cargo install cargo-machete --version 4.5.6 --locked",
    ]);
    for (const line of result.seen) {
      const [, jobs, limit] = /^jobs=(\d*) tope=(\w+) /.exec(line) ?? [];
      assert.equal(jobs, "3", line);
      assert.ok(Number(limit) > 0 && Number(limit) <= 2048, line);
    }
    assert.equal(result.seen.length, 2);

    // Una sin versión fijada detiene el guion ahí; una instalación que falla, también.
    const unknown = await launch("herramientas", [
      "scripts/cargo-tools.sh",
      "cargo-audit cargo-nueva cargo-machete",
    ]);
    assert.equal(unknown.status, 1);
    assert.equal(
      unknown.stderr,
      "No hay una versión fijada para «cargo-nueva».\n",
    );
    assert.equal(unknown.launched.length, 2);
    const failed = await launch(
      "herramientas",
      ["scripts/cargo-tools.sh", "cargo-audit cargo-machete"],
      {
        env: {
          FAKE_FAILS: "cargo install cargo-audit --version 1.2.3 --locked",
          FAKE_STATUS: "8",
        },
      },
    );
    assert.equal(failed.status, 8);
    assert.equal(failed.launched.length, 2);
    for (const args of [[], ["cargo-audit", "cargo-machete"]]) {
      const usage = await launch("herramientas", [
        "scripts/cargo-tools.sh",
        ...args,
      ]);
      assert.equal(usage.status, 2);
      assert.equal(
        usage.stderr,
        'Uso: sh scripts/cargo-tools.sh "<herramienta> [<herramienta>...]"\n',
      );
      assert.deepEqual(usage.launched, []);
    }
  },
);

const CLIPPY =
  "cargo clippy --target x86_64-pc-windows-gnu --workspace --all-targets --locked -- -D warnings";

test(
  "windows-lint analiza el espacio de trabajo para Windows con el compilador de mingw-w64",
  { skip: !POSIX },
  async () => {
    const targets = {
      FAKE_TARGETS: "aarch64-apple-darwin x86_64-pc-windows-gnu",
    };
    const result = await launch("windows", ["scripts/windows-lint.sh"], {
      cwd: directory,
      env: { ...targets, SEALEDLINES_FILE_LIMIT_KB: "2048" },
    });
    assert.equal(result.status, 0, result.stderr);
    assert.deepEqual(result.launched, [
      "node scripts/cargo-jobs.mjs",
      "rustup target list --installed",
      CLIPPY,
    ]);
    const [seen, ...rest] = result.seen;
    assert.deepEqual(rest, []);
    assert.match(
      seen ?? "",
      /^jobs=3 tope=\d+ cc=x86_64-w64-mingw32-gcc cxx=x86_64-w64-mingw32-g\+\+ ar=x86_64-w64-mingw32-ar ranlib=x86_64-w64-mingw32-ranlib$/,
    );
    const limit = Number(/tope=(\d+)/.exec(seen ?? "")?.[1]);
    assert.ok(limit > 0 && limit <= 2048, seen);

    const failed = await launch("windows", ["scripts/windows-lint.sh"], {
      env: { ...targets, FAKE_FAILS: CLIPPY, FAKE_STATUS: "6" },
    });
    assert.equal(failed.status, 6);
  },
);

test(
  "windows-lint no analiza nada sin mingw-w64, sin el destino de Rust o con un argumento",
  { skip: !POSIX },
  async () => {
    const missing = await launch("windows", ["scripts/windows-lint.sh"], {
      env: { FAKE_TARGETS: "x86_64-pc-windows-gnu" },
      without: "x86_64-w64-mingw32-gcc",
    });
    assert.equal(missing.status, 1);
    assert.equal(
      missing.stderr,
      "Hace falta mingw-w64 (x86_64-w64-mingw32-gcc) para compilar OpenSSL y SQLCipher.\n",
    );
    assert.deepEqual(missing.launched, ["node scripts/cargo-jobs.mjs"]);
    // Un destino que solo se le parece no es ese destino.
    for (const installed of [
      "",
      "x86_64-pc-windows-gnullvm aarch64-apple-darwin",
    ]) {
      const result = await launch("windows", ["scripts/windows-lint.sh"], {
        env: { FAKE_TARGETS: installed },
      });
      assert.equal(result.status, 1, installed);
      assert.equal(
        result.stderr,
        "Hace falta el destino de Rust x86_64-pc-windows-gnu: rustup target add x86_64-pc-windows-gnu\n",
      );
      assert.equal(result.launched.includes(CLIPPY), false);
    }
    const usage = await launch("windows", ["scripts/windows-lint.sh", "--fix"]);
    assert.equal(usage.status, 2);
    assert.equal(usage.stderr, "Uso: sh scripts/windows-lint.sh\n");
    assert.deepEqual(usage.launched, []);
  },
);

/** @param {string} file Lo que se pide a sbom-tools para un inventario. */
const SCORED = (file) => [
  `sbom-tools validate ${file} --standard ntia -o summary`,
  `sbom-tools quality ${file} --profile standard --min-score 90 --fail-on-noncompliant`,
];

test(
  "sbom valida y puntúa cada inventario con la versión fijada de sbom-tools",
  { skip: !POSIX },
  async () => {
    const usual = await launch("sbom", ["scripts/sbom.sh"], {
      cwd: directory,
      env: { SEALEDLINES_FILE_LIMIT_KB: "2048" },
    });
    assert.equal(usual.status, 0, usual.stderr);
    assert.deepEqual(usual.launched, SCORED("artifacts/SBOM.cdx.json"));
    assert.equal(usual.stdout, "== artifacts/SBOM.cdx.json\n");
    const one = await launch("sbom", ["scripts/sbom.sh", "a.json"]);
    assert.deepEqual(one.launched, SCORED("a.json"));
    const several = await launch("sbom", [
      "scripts/sbom.sh",
      "a.json",
      "b.json",
    ]);
    assert.deepEqual(several.launched, [
      ...SCORED("a.json"),
      ...SCORED("b.json"),
    ]);
    assert.equal(several.stdout, "== a.json\n== b.json\n");

    // Un inventario que no pasa detiene el guion en esa orden.
    for (const [index, failing] of SCORED("a.json").entries()) {
      const failed = await launch(
        "sbom",
        ["scripts/sbom.sh", "a.json", "b.json"],
        {
          env: { FAKE_FAILS: failing, FAKE_STATUS: "4" },
        },
      );
      assert.equal(failed.status, 4, failing);
      assert.equal(failed.launched.length, index + 1);
    }
  },
);

test(
  "sbom no puntúa con otra versión de sbom-tools ni sin ella",
  { skip: !POSIX },
  async () => {
    // La versión es la primera línea entera: una que solo empieza igual es otra.
    for (const version of ["7.8.8", "7.8.90", "17.8.9x"]) {
      const other = await launch("sbom", ["scripts/sbom.sh"], {
        env: { FAKE_VERSION: version },
      });
      assert.equal(other.status, 1, version);
      assert.equal(
        other.stderr,
        "Se requiere sbom-tools 7.8.9: la puntuación depende de la versión.\n",
      );
      assert.deepEqual(other.launched, []);
    }
    // La versión es la de la primera línea: lo que diga después no cuenta.
    const second = await launch("sbom", ["scripts/sbom.sh"], {
      env: { FAKE_VERSION: "1.0.0", FAKE_SECOND: "motor 7.8.9" },
    });
    assert.equal(second.status, 1);
    assert.deepEqual(second.launched, []);
    const missing = await launch("sbom", ["scripts/sbom.sh"], {
      without: "sbom-tools",
    });
    assert.equal(missing.status, 1);
    assert.equal(
      missing.stderr,
      "Falta sbom-tools. Instálalo con: cargo install sbom-tools --version 7.8.9 --locked\n",
    );
  },
);
