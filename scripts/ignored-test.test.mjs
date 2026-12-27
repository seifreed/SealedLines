import assert from "node:assert/strict";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { fileURLToPath } from "node:url";
import { run } from "./lib/process.mjs";
import { POSIX, fakeCommands } from "./testing.mjs";

const ROOT = fileURLToPath(new URL("..", import.meta.url));
// El cargo sustituto anota cómo lo llaman y con qué carpeta, e imprime la salida que se le dé.
const CARGO = `
printf '%s\\n' "$* [\${SEALEDLINES_INTEROP_DIR:-}]" >>"$FAKE_LOG"
printf 'Compiling\\n' >&2
cat "$FAKE_RESULTS"
exit "\${FAKE_STATUS:-0}"`;

/** Lo que imprime `cargo test`: una línea de resultado por binario de pruebas. */
const results = (/** @type {number[]} */ ...passed) =>
  passed
    .map(
      (count) =>
        `\nrunning ${count} tests\n\ntest result: ok. ${count} passed; 0 failed; 0 ignored; 0 measured; 9 filtered out; finished in 0.01s\n`,
    )
    .join("");

/** @type {string} */
let directory;
/** @type {string} */
let path;
before(async () => {
  directory = await mkdtemp(join(tmpdir(), "sealedlines-ignored-test-"));
  path = await fakeCommands(join(directory, "bin"), { cargo: CARGO });
});
after(() => rm(directory, { recursive: true }));

/**
 * Entorno con el cargo sustituto, que imprimirá `output`.
 * @param {string} output
 * @param {Record<string, string>} [extra]
 */
async function environment(output, extra = {}) {
  const file = join(directory, "resultados.txt");
  await writeFile(file, output);
  await writeFile(join(directory, "cargo.log"), "");
  return {
    ...process.env,
    PATH: path,
    FAKE_LOG: join(directory, "cargo.log"),
    FAKE_RESULTS: file,
    SEALEDLINES_INTEROP_DIR: "/carpeta/sintética",
    ...extra,
  };
}

/**
 * @param {string} output
 * @param {Record<string, string>} [extra]
 */
const ignored = async (output, extra) =>
  run("sh", ["scripts/ignored-test.sh", "paquete", "nombre_de_prueba"], {
    cwd: ROOT,
    env: await environment(output, extra),
  });

test(
  "una prueba ejecutada entre todos los binarios pasa, y se ve su salida",
  { skip: !POSIX },
  async () => {
    const output = results(0, 1, 0);
    const result = await ignored(output);
    assert.equal(result.status, 0, result.stderr);
    assert.equal(result.stdout, output);
    assert.equal(result.stderr, "Compiling\n");
    assert.equal(
      await readFile(join(directory, "cargo.log"), "utf8"),
      "test --locked -p paquete nombre_de_prueba -- --ignored --nocapture [/carpeta/sintética]\n",
    );
  },
);

test(
  "un filtro que no casa con ninguna prueba falla, aunque cargo termine con 0",
  { skip: !POSIX },
  async () => {
    for (const output of [results(0, 0), results(0), ""]) {
      const result = await ignored(output);
      assert.equal(result.status, 1);
      assert.equal(result.stdout, output);
      assert.match(
        result.stderr,
        /Se esperaba ejecutar una prueba llamada «nombre_de_prueba» en paquete y se ejecutaron 0\.\n$/,
      );
    }
  },
);

test(
  "un filtro que casa con más de una prueba también falla",
  { skip: !POSIX },
  async () => {
    for (const output of [results(2), results(1, 1)]) {
      const result = await ignored(output);
      assert.equal(result.status, 1);
      assert.match(result.stderr, /y se ejecutaron 2\.\n$/);
    }
  },
);

test(
  "si cargo falla, el estado es el suyo y su salida se ve",
  { skip: !POSIX },
  async () => {
    const output =
      "test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 9 filtered out\n";
    const result = await ignored(output, { FAKE_STATUS: "101" });
    assert.equal(result.status, 101);
    assert.equal(result.stdout, output);
    assert.doesNotMatch(result.stderr, /Se esperaba/);
  },
);

test("sin paquete y prueba es un error de uso", () => {
  for (const args of [[], ["paquete"], ["paquete", "prueba", "otra"]]) {
    const result = run("sh", ["scripts/ignored-test.sh", ...args], {
      cwd: ROOT,
    });
    assert.equal(result.status, 2);
    assert.equal(
      result.stderr,
      "Uso: sh scripts/ignored-test.sh <paquete> <prueba>\n",
    );
  }
});

test(
  "el ensayo de interoperabilidad se detiene si su prueba de Rust no se ejecuta",
  { skip: !POSIX },
  async () => {
    const child = run(
      process.execPath,
      [
        "--input-type=module",
        "--eval",
        'import { ignoredTest } from "./scripts/interop/cargo.mjs"; ignoredTest("paquete", "nombre_de_prueba", "Rust debe aceptar la emisión");',
      ],
      { cwd: ROOT, env: await environment(results(0)) },
    );
    assert.notEqual(child.status, 0);
    assert.match(child.stderr, /y se ejecutaron 0\./);
    assert.match(
      child.stderr,
      /Falló sh scripts\/ignored-test\.sh \(estado 1\)\./,
    );
    assert.match(
      child.stderr,
      /AssertionError.*: Rust debe aceptar la emisión/,
    );
  },
);
