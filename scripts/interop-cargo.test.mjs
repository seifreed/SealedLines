import assert from "node:assert/strict";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { cargo } from "./interop/cargo.mjs";
import { run } from "./lib/process.mjs";
import { POSIX, fakeCommands, logged } from "./testing.mjs";

const ROOT = fileURLToPath(new URL("..", import.meta.url));

test("una orden de cargo que termina bien no detiene el ensayo", () => {
  assert.equal(cargo(["--version"], "cargo debe responder"), undefined);
});

test("una orden de cargo que falla detiene el ensayo, con su salida y su motivo", () => {
  // En un proceso aparte: la orden vuelca la salida de cargo en stderr antes de la aserción.
  const child = run(
    process.execPath,
    [
      "--input-type=module",
      "--eval",
      'import { cargo } from "./scripts/interop/cargo.mjs"; cargo(["orden-que-no-existe"], "El generador debe completar el ensayo");',
    ],
    { cwd: ROOT },
  );
  assert.notEqual(child.status, 0);
  assert.match(child.stderr, /orden-que-no-existe/);
  assert.match(
    child.stderr,
    /Falló cargo orden-que-no-existe \(estado 101\)\./,
  );
  assert.match(
    child.stderr,
    /AssertionError.*: El generador debe completar el ensayo/,
  );
});

/**
 * Lanza `cargo(args, "Debe terminar bien", env)` en un proceso aparte y devuelve lo que escribe.
 * @param {string[]} args
 * @param {Record<string, string>} env Entorno que recibe cargo; el proceso hereda el de la prueba.
 */
const elsewhere = (args, env) =>
  run(
    process.execPath,
    [
      "--input-type=module",
      "--eval",
      `import { cargo } from "./scripts/interop/cargo.mjs"; cargo(${JSON.stringify(args)}, "Debe terminar bien", ${JSON.stringify(env)});`,
    ],
    { cwd: ROOT },
  );

test(
  "cargo recibe el entorno indicado, con los trabajos de compilación acotados",
  { skip: !POSIX },
  async () => {
    const root = await mkdtemp(join(tmpdir(), "sealedlines-interop-cargo-"));
    try {
      const log = join(root, "cargo.log");
      const PATH = await fakeCommands(join(root, "bin"), {
        cargo: `printf '%s\\n' "$MARCA jobs=\${CARGO_BUILD_JOBS-} $*" >>"$FAKE_LOG"
[ "$1" != falla ] || { printf 'salida\\n'; printf 'error\\n' >&2; exit 5; }`,
      });
      const env = { PATH, FAKE_LOG: log, MARCA: "sintética" };
      assert.equal(
        cargo(["build", "--locked"], "Debe compilar", env),
        undefined,
      );
      cargo(["test"], "Debe probar", { ...env, CARGO_BUILD_JOBS: "7" });
      assert.deepEqual(await logged(log), [
        "sintética jobs=4 build --locked",
        "sintética jobs=7 test",
      ]);
      // La salida de la orden, entera y en su orden, antes del motivo y de la aserción.
      const failed = elsewhere(["falla"], env);
      assert.equal(failed.status, 1);
      assert.equal(failed.stdout, "");
      assert.ok(
        failed.stderr.startsWith(
          "salida\nerror\nFalló cargo falla (estado 5).\n",
        ),
        failed.stderr,
      );
      assert.match(failed.stderr, /AssertionError.*: Debe terminar bien\n/);
    } finally {
      await rm(root, { recursive: true });
    }
  },
);

test("una orden que no arranca detiene el ensayo con su motivo, sin salida que mostrar", async () => {
  const root = await mkdtemp(join(tmpdir(), "sealedlines-interop-cargo-"));
  try {
    const absent = elsewhere(["build"], { PATH: root });
    assert.equal(absent.status, 1);
    assert.ok(
      absent.stderr.startsWith("Falló cargo build (ENOENT).\n"),
      absent.stderr,
    );
    assert.match(absent.stderr, /AssertionError.*: Debe terminar bien\n/);
  } finally {
    await rm(root, { recursive: true });
  }
});
