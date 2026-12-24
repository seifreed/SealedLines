import assert from "node:assert/strict";
import { test } from "node:test";
import { DEFAULT_OUTPUT, main, outputOf } from "./verify-html.mjs";

test("sin argumentos la página va a su ruta por omisión y con --out, a la indicada", () => {
  assert.equal(outputOf([]), DEFAULT_OUTPUT);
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

test("la orden termina con 2 sin construir nada si no entiende sus argumentos", async () => {
  const { error } = console;
  /** @type {string[]} */
  const lines = [];
  console.error = (/** @type {unknown} */ line) =>
    void lines.push(String(line));
  try {
    assert.equal(await main(["--out"]), 2);
  } finally {
    Object.assign(console, { error });
  }
  assert.deepEqual(lines, [
    "Falta la ruta de --out. Uso: verify-html.mjs [--out RUTA]",
  ]);
});
