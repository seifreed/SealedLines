// `npm --prefix verify test` avisa de que falta el entorno completo en lugar de fallar con trazas.
import assert from "node:assert/strict";
import { test } from "node:test";
import { ADVICE, environmentMissing } from "../web/test/environment.mjs";

/** @param {string} code */
const failure = (code) => Object.assign(new Error("fallo de carga"), { code });

test("entorno: falta si no se puede cargar la construcción de la página o jsdom", async () => {
  /** @type {string[]} */
  const loaded = [];
  const present = await environmentMissing((specifier) => {
    loaded.push(specifier);
    return Promise.resolve({});
  });
  assert.equal(present, false);
  assert.deepEqual(loaded, ["../../../scripts/verify-html.mjs", "jsdom"]);

  for (const absent of loaded)
    assert.equal(
      await environmentMissing((specifier) =>
        specifier === absent
          ? Promise.reject(failure("ERR_MODULE_NOT_FOUND"))
          : Promise.resolve({}),
      ),
      true,
      absent,
    );
});

test("entorno: un fallo de carga que no es un módulo ausente no se toma por entorno incompleto", async () => {
  await assert.rejects(
    environmentMissing(() => Promise.reject(failure("ERR_INVALID_URL"))),
    { code: "ERR_INVALID_URL" },
  );
  await assert.rejects(
    environmentMissing(() => Promise.reject(new SyntaxError("guion roto"))),
    SyntaxError,
  );
});

test("entorno: el aviso nombra la orden que instala lo que falta y la que no lo necesita", () => {
  assert.match(ADVICE, /`npm ci` en la raíz/);
  assert.match(ADVICE, /`npm --prefix verify run test:core`/);
});
