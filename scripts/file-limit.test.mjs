import assert from "node:assert/strict";
import { mkdtempSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { run } from "./lib/process.mjs";

const ROOT = fileURLToPath(new URL("..", import.meta.url));
// Windows no tiene tope de tamaño por archivo: allí el guion lo dice y sigue.
const ENFORCED = process.platform !== "win32";

/**
 * Ejecuta una orden de shell tras incluir el guion, como hacen los controles.
 * @param {string} command
 * @param {Record<string, string>} [extra]
 * @param {string[]} [before] Órdenes previas a la inclusión.
 */
function limited(command, extra = {}, before = []) {
  const env = { ...process.env, ...extra };
  if (!("SEALEDLINES_FILE_LIMIT_KB" in extra)) {
    delete env.SEALEDLINES_FILE_LIMIT_KB;
  }
  const script = [...before, ". scripts/file-limit.sh", command].join("\n");
  return run("sh", ["-uc", script], {
    cwd: ROOT,
    env,
  });
}

// El tope por omisión, en los bloques de `ulimit -f`: 4 GiB donde el bloque es de 1024 bytes
// (el `sh` de macOS) y 2 GiB donde es de 512 (dash).
const DEFAULT_BLOCKS = 4 * 1024 * 1024;

test(
  "sin indicar nada el tope es de 4194304 bloques de `ulimit -f`, o el del entorno si es menor",
  {
    skip: !ENFORCED,
  },
  () => {
    // Quien lanza las pruebas puede traer ya un tope, y el guion nunca lo sube.
    const inherited = run("sh", ["-uc", "ulimit -f"], { cwd: ROOT });
    const before = inherited.stdout.trim();
    const expected =
      before === "unlimited"
        ? DEFAULT_BLOCKS
        : Math.min(Number(before), DEFAULT_BLOCKS);
    const result = limited("ulimit -f");
    assert.equal(result.status, 0, result.stderr);
    assert.equal(result.stdout.trim(), String(expected));
  },
);

/**
 * Lo que el guion pide a `ulimit -f` en un entorno que trae el tope `inherited`. `ulimit` se
 * sustituye por una función del shell: así el resultado no depende del tope con el que se lancen
 * las pruebas, que el guion nunca sube.
 * @param {string} inherited Lo que contesta `ulimit -f`: un número de bloques o `unlimited`.
 * @param {Record<string, string>} [extra]
 * @returns {string} Los bloques pedidos, o cadena vacía si no pide ninguno.
 */
function requested(inherited, extra = {}) {
  const result = limited("", extra, [
    `ulimit() { if [ "$#" -eq 1 ]; then printf '%s\\n' ${inherited}; else printf 'pide %s %s\\n' "$@"; fi; }`,
  ]);
  assert.equal(result.status, 0, result.stderr);
  assert.equal(result.stderr, "");
  return result.stdout.trim();
}

test("el tope por omisión son 4194304 bloques, traiga el entorno el que traiga", () => {
  assert.equal(requested("unlimited"), "pide -f 4194304");
  assert.equal(requested("8388608"), "pide -f 4194304");
  assert.equal(requested("4194305"), "pide -f 4194304");
  // El que ya hay es el mismo o menor: no se toca.
  assert.equal(requested("4194304"), "");
  assert.equal(requested("1000"), "");
  // Con otro valor, lo mismo; y con `unlimited` ni se consulta.
  const other = { SEALEDLINES_FILE_LIMIT_KB: "64" };
  assert.equal(requested("unlimited", other), "pide -f 64");
  assert.equal(requested("65", other), "pide -f 64");
  assert.equal(requested("64", other), "");
  assert.equal(requested("1", { SEALEDLINES_FILE_LIMIT_KB: "unlimited" }), "");
});

test(
  "lo que escribe más allá del tope se detiene y el archivo no lo pasa",
  {
    skip: !ENFORCED,
  },
  () => {
    const directory = mkdtempSync(join(tmpdir(), "sealedlines-limit-"));
    try {
      const file = join(directory, "sin-fin");
      const within = limited(
        `dd if=/dev/zero of='${file}' bs=1024 count=32 2>/dev/null`,
        { SEALEDLINES_FILE_LIMIT_KB: "64" },
      );
      assert.equal(
        within.status,
        0,
        "32 KiB caben en un tope de 64 KiB, cuente el shell como cuente",
      );
      assert.equal(statSync(file).size, 32 * 1024);
      const beyond = limited(
        `dd if=/dev/zero of='${file}' bs=1024 count=65 2>/dev/null`,
        { SEALEDLINES_FILE_LIMIT_KB: "64" },
      );
      assert.notEqual(beyond.status, 0, "un KiB más que el tope no cabe");
      assert.ok(statSync(file).size <= 64 * 1024, String(statSync(file).size));
    } finally {
      rmSync(directory, { recursive: true, force: true });
    }
  },
);

test(
  "un tope menor que ya traiga el entorno se respeta, y uno mayor se baja",
  {
    skip: !ENFORCED,
  },
  () => {
    const lower = run(
      "sh",
      ["-uc", "ulimit -f 10; . scripts/file-limit.sh; ulimit -f"],
      { cwd: ROOT, env: { ...process.env, SEALEDLINES_FILE_LIMIT_KB: "64" } },
    );
    assert.equal(lower.stdout.trim(), "10");
    const higher = run(
      "sh",
      ["-uc", "ulimit -f 1000; . scripts/file-limit.sh; ulimit -f"],
      { cwd: ROOT, env: { ...process.env, SEALEDLINES_FILE_LIMIT_KB: "64" } },
    );
    assert.equal(higher.stdout.trim(), "64");
  },
);

test("con unlimited no pone ningún tope, y un valor que no es un número se rechaza", () => {
  const before = run("sh", ["-uc", "ulimit -f"], { cwd: ROOT }).stdout;
  const free = limited("ulimit -f", { SEALEDLINES_FILE_LIMIT_KB: "unlimited" });
  assert.equal(free.status, 0, free.stderr);
  assert.equal(free.stdout, before);
  for (const wrong of ["", "4G", "-1", "1.5"]) {
    const result = limited("printf seguido", {
      SEALEDLINES_FILE_LIMIT_KB: wrong,
    });
    if (wrong === "") {
      // Vacía es como no darla: vale el tope por omisión.
      assert.equal(result.status, 0, result.stderr);
      continue;
    }
    assert.equal(result.status, 2, wrong);
    assert.equal(result.stdout, "");
    assert.match(result.stderr, /SEALEDLINES_FILE_LIMIT_KB/);
  }
});

/**
 * Lanza una orden con `scripts/limited.sh`, como los flujos y las recetas de npm.
 * @param {string[]} order
 * @param {{ cwd?: string, limit?: string }} [options]
 */
function launched(order, { cwd = ROOT, limit } = {}) {
  const env = { ...process.env };
  delete env.SEALEDLINES_FILE_LIMIT_KB;
  if (limit !== undefined) env.SEALEDLINES_FILE_LIMIT_KB = limit;
  // Con barras de POSIX también en Windows: el guion busca a su vecino con `dirname`.
  const script = join(ROOT, "scripts/limited.sh").replaceAll("\\", "/");
  return run("sh", [script, ...order], { cwd, env });
}

test(
  "limited.sh lanza la orden con el tope puesto",
  {
    skip: !ENFORCED,
  },
  () => {
    const result = launched(["sh", "-c", "ulimit -f"], { limit: "64" });
    assert.equal(result.status, 0, result.stderr);
    assert.equal(result.stdout.trim(), "64");
  },
);

test("limited.sh pasa los argumentos intactos, no cambia de carpeta y termina con el estado de la orden", () => {
  const directory = mkdtempSync(join(tmpdir(), "sealedlines-limited-"));
  try {
    const result = launched(
      [
        "sh",
        "-c",
        'printf "%s|" "$@"; echo; pwd; exit 7',
        "sh",
        "con espacio",
        "*",
      ],
      { cwd: directory },
    );
    assert.equal(result.status, 7, result.stderr);
    const [args, where] = result.stdout.trim().split("\n");
    assert.equal(args, "con espacio|*|");
    // La carpeta temporal puede ser un enlace: se compara la que ve el shell.
    const here = run("sh", ["-c", "pwd"], { cwd: directory }).stdout.trim();
    assert.equal(where, here);
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});

test("limited.sh sin orden es un error de uso, y un tope mal escrito no lanza nada", () => {
  const usage = launched([]);
  assert.equal(usage.status, 2);
  assert.equal(
    usage.stderr,
    "Uso: sh scripts/limited.sh <orden> [<argumento>...]\n",
  );
  const wrong = launched(["printf", "lanzado"], { limit: "4G" });
  assert.equal(wrong.status, 2);
  assert.equal(wrong.stdout, "");
});
