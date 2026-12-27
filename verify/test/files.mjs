// Lectura de los archivos de una cadena: una sola regla para la línea de órdenes y la página.
import assert from "node:assert/strict";
import { test } from "node:test";
import { VerifyError } from "../errors.mjs";
import { fileURLToPath } from "node:url";
import { checkFileSize, readChainFiles } from "../files.mjs";
import { readInput } from "../input.mjs";
import { MAX_FILE } from "../limits.mjs";
import { fails } from "./support.mjs";

/** @param {string} text */
const read = async (text) => new TextEncoder().encode(text);

test("archivos: se leen en orden y los que no se aportan quedan en `null`", async () => {
  /** @type {string[]} */
  const order = [];
  /** @param {string} text */
  const noting = (text) => {
    order.push(text);
    return read(text);
  };
  const chain = await readChainFiles(["a", "b", "c"], noting);
  assert.deepEqual(order, ["a", "b", "c"]);
  assert.deepEqual(
    [chain.initial, chain.request, chain.grant].map((bytes) =>
      new TextDecoder().decode(bytes ?? undefined),
    ),
    ["a", "b", "c"],
  );
  assert.deepEqual(await readChainFiles(["a"], read), {
    initial: await read("a"),
    request: null,
    grant: null,
  });
  const partial = await readChainFiles(["a", null, "c"], read);
  assert.equal(partial.request, null);
  assert.deepEqual(partial.grant, await read("c"));
});

test("archivos: sin archivo inicial es un error de uso", async () => {
  await assert.rejects(readChainFiles([], read), fails("E_USAGE"));
  await assert.rejects(
    readChainFiles([null, "b", "c"], read),
    fails("E_USAGE"),
  );
});

test("archivos: se comunica el primer archivo que falla, con su posición, y no se lee más", async () => {
  /** @type {string[]} */
  const order = [];
  /** @param {string} text */
  const failing = async (text) => {
    order.push(text);
    // El tercero fallaría antes si se leyeran a la vez: el segundo tarda.
    if (text === "b") await new Promise((resolve) => setTimeout(resolve, 5));
    if (text !== "a") throw new VerifyError(text === "b" ? "E_READ" : "E_SIZE");
    return read(text);
  };
  await assert.rejects(
    readChainFiles(["a", "b", "c"], failing),
    fails("E_READ", 2),
  );
  assert.deepEqual(order, ["a", "b"]);
  // Lo que no es un rechazo del verificador es un fallo interno, también con su posición.
  await assert.rejects(
    readChainFiles(["a"], () => Promise.reject(new Error("x"))),
    fails("E_INTERNAL", 1),
  );
});

test("archivos: la lectura de Node rechaza con `E_READ` y deja el error del sistema en la causa", async () => {
  const missing = fileURLToPath(new URL("no-existe.slines", import.meta.url));
  const error = await readInput(missing).catch((/** @type {unknown} */ e) => e);
  assert.ok(fails("E_READ")(error) && error instanceof VerifyError);
  // La ruta va en el mensaje del sistema: por eso queda en la causa y no se comunica.
  assert.ok(error.cause instanceof Error && "code" in error.cause);
  assert.equal(error.cause.code, "ENOENT");
  // Lo que no es un archivo regular se rechaza sin llegar al sistema: no hay causa.
  const directory = await readInput(
    fileURLToPath(new URL(".", import.meta.url)),
  ).catch((/** @type {unknown} */ e) => e);
  assert.ok(fails("E_READ")(directory) && directory instanceof VerifyError);
  assert.equal(directory.cause, undefined);
});

test("archivos: el límite de tamaño es el de un archivo de intercambio", () => {
  checkFileSize(0);
  checkFileSize(MAX_FILE);
  assert.throws(() => checkFileSize(MAX_FILE + 1), fails("E_SIZE"));
});
