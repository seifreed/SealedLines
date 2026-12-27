import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtemp, readFile, readdir, rm, stat } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { DEFAULT_OUTPUT, buildPage, main, outputOf } from "./verify-html.mjs";

const SCRIPT = fileURLToPath(new URL("verify-html.mjs", import.meta.url));
const USAGE = "Uso: verify-html.mjs [--out RUTA]";

/**
 * Ejecuta `action` y devuelve lo que escribió con `console[stream]`, línea a línea.
 * @param {"log" | "error"} stream
 * @param {() => Promise<void>} action
 */
async function printed(stream, action) {
  const original = console[stream];
  /** @type {string[]} */
  const lines = [];
  console[stream] = (/** @type {unknown} */ line) =>
    void lines.push(String(line));
  try {
    await action();
  } finally {
    console[stream] = original;
  }
  return lines;
}

test("sin argumentos la página va a su ruta por omisión y con --out, a la indicada", () => {
  assert.equal(outputOf([]), DEFAULT_OUTPUT);
  assert.equal(
    DEFAULT_OUTPUT,
    fileURLToPath(
      new URL("../target/verify-html/sealedlines-verify.html", import.meta.url),
    ),
  );
  assert.equal(outputOf(["--out", "dist/pagina.html"]), "dist/pagina.html");
});

test("una opción desconocida, sobrante o sin valor se rechaza", () => {
  assert.throws(() => outputOf(["--salida", "x.html"]), {
    message: "Opción desconocida: --salida x.html",
  });
  assert.throws(() => outputOf(["x.html"]), {
    message: "Opción desconocida: x.html",
  });
  assert.throws(() => outputOf(["--out", "x.html", "--minify"]), {
    message: "Opción desconocida: --minify",
  });
  assert.throws(() => outputOf(["--out"]), {
    message: "Falta la ruta de --out",
  });
  assert.throws(() => outputOf(["--out", "--out"]), {
    message: "Falta la ruta de --out",
  });
});

test("importado como módulo, el guion no ejecuta la orden", () => {
  // La orden deja su resultado en el código de salida del proceso: importarlo no lo ha tocado.
  assert.equal(process.exitCode, undefined);
});

test("la orden termina con 2 y no escribe nada por la salida si no entiende sus argumentos", async () => {
  /** @type {number | undefined} */
  let code;
  const lines = await printed("error", async () => {
    code = await main(["--out"]);
  });
  assert.equal(code, 2);
  assert.deepEqual(lines, [`Falta la ruta de --out. ${USAGE}`]);
});

test("la orden escribe la página en la ruta indicada, creando sus carpetas, y dice su huella", async () => {
  const directory = await mkdtemp(join(tmpdir(), "sealedlines-verify-html-"));
  try {
    const output = join(directory, "una", "carpeta", "pagina.html");
    /** @type {number | undefined} */
    let code;
    const lines = await printed("log", async () => {
      code = await main(["--out", output]);
    });
    assert.equal(code, 0);
    const written = await readFile(output);
    assert.equal(written.toString("utf8"), await buildPage());
    // La huella es la de los bytes escritos, en hexadecimal, como en `SHA256SUMS`.
    const hash = createHash("sha256").update(written).digest("hex");
    assert.deepEqual(lines, [`${hash}  ${output}`]);
  } finally {
    await rm(directory, { recursive: true });
  }
});

test("si la página no se puede escribir, la orden falla sin haber dicho su huella", async () => {
  const directory = await mkdtemp(join(tmpdir(), "sealedlines-verify-html-"));
  try {
    // La ruta es una carpeta que ya existe: su carpeta se puede crear, el archivo no.
    /** @type {unknown} */
    let failure;
    const lines = await printed("log", async () => {
      failure = await main(["--out", directory]).catch(
        (/** @type {unknown} */ error) => error,
      );
    });
    assert.ok(failure instanceof Error && "code" in failure);
    assert.equal(failure.code, "EISDIR");
    assert.deepEqual(lines, []);
  } finally {
    await rm(directory, { recursive: true });
  }
});

/**
 * Lo que hay en la raíz del repositorio y en su carpeta `dist`, con tamaño y fecha: para ver que
 * construir la página no escribe nada más que la página.
 */
async function rootListing() {
  const root = fileURLToPath(new URL("../", import.meta.url));
  /** @param {string} directory */
  const entries = async (directory) => {
    const names = await readdir(directory).catch(() => []);
    return Promise.all(
      names.sort().map(async (name) => {
        const { size, mtimeMs } = await stat(join(directory, name));
        return `${name} ${size} ${mtimeMs}`;
      }),
    );
  };
  return {
    root: (await readdir(root)).sort(),
    dist: await entries(join(root, "dist")),
  };
}

test("ejecutado como orden, por la salida solo va la huella de la página y no se escribe nada más que ella", async () => {
  const directory = await mkdtemp(join(tmpdir(), "sealedlines-verify-html-"));
  try {
    const output = join(directory, "pagina.html");
    const before = await rootListing();
    const result = spawnSync(process.execPath, [SCRIPT, "--out", output], {
      encoding: "utf8",
      timeout: 120_000,
    });
    assert.equal(result.stderr, "");
    assert.equal(result.status, 0);
    // Ni una línea del empaquetador: quien usa la orden lee de ahí la huella.
    const hash = createHash("sha256")
      .update(await readFile(output))
      .digest("hex");
    assert.equal(result.stdout, `${hash}  ${output}\n`);
    assert.deepEqual(await readdir(directory), ["pagina.html"]);
    assert.deepEqual(await rootListing(), before);
  } finally {
    await rm(directory, { recursive: true });
  }
});

test("ejecutado como orden, el guion sale con el código de `main` y no escribe nada por la salida", () => {
  const result = spawnSync(process.execPath, [SCRIPT, "--salida"], {
    encoding: "utf8",
    timeout: 60_000,
  });
  assert.equal(result.status, 2);
  assert.equal(result.stdout, "");
  assert.equal(result.stderr, `Opción desconocida: --salida. ${USAGE}\n`);
});
