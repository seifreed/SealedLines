// El navegador: lo que la página necesita de él, y lo que hace cuando le falta, cuando no
// consigue leer un archivo o cuando la propia página está incompleta.
import assert from "node:assert/strict";
import { test } from "node:test";
import { inspect } from "node:util";
import { MAX_FILE } from "../../limits.mjs";
import { TEXTS } from "../texts.mjs";
import { example, html } from "./built.mjs";
import {
  check,
  choose,
  chooseSized,
  chooseUnreadable,
  one,
  openPage,
  press,
  reads,
  settled,
  withPage,
} from "./page.mjs";

/** @import { Capability } from "./page.mjs" */

test("página: sin algo de lo que necesita del navegador avisa y no ofrece comprobar", async () => {
  const initial = await example("interop/01-inicial");
  /** @type {Capability[]} */
  const needed = ["crypto", "subtle", "isWellFormed", "arrayBuffer"];
  for (const lacks of needed) {
    const window = openPage(html, { lacks });
    try {
      const { document } = window;
      const button = one(document, "#check", window.HTMLButtonElement);
      assert.equal(document.documentElement.dataset.ready, "false", lacks);
      assert.equal(
        document.querySelector("#result")?.textContent,
        TEXTS.es.unsupported,
        lacks,
      );
      assert.equal(
        document.querySelector("#result")?.innerHTML,
        `<p>${TEXTS.es.unsupported}</p>`,
        lacks,
      );
      assert.equal(button.disabled, true, lacks);
      // Tampoco con un archivo elegido: no hay con qué comprobarlo.
      choose(window, "initial", initial);
      assert.equal(button.disabled, true, lacks);
      assert.equal(
        document.querySelector("#result")?.textContent,
        TEXTS.es.unsupported,
        lacks,
      );
    } finally {
      window.close();
    }
  }
  // Con todo, la página lo dice y espera un archivo.
  await withPage(html, async (window) => {
    assert.equal(window.document.documentElement.dataset.ready, "true");
    assert.equal(
      window.document.querySelector("#result")?.textContent,
      TEXTS.es.noResult,
    );
  });
});

test("página: un archivo que el navegador no consigue leer no es un veredicto sobre el recibo", async () => {
  const initial = await example("interop/01-inicial");
  const request = await example("interop/02-pedir-contexto");
  for (const [i, slot] of /** @type {const} */ ([
    "initial",
    "request",
    "grant",
  ]).entries())
    await withPage(html, async (window) => {
      choose(window, "initial", initial);
      choose(window, "request", request);
      choose(window, "grant", request);
      chooseUnreadable(window, slot);
      press(window, "check");
      const seen = await settled(window);
      assert.equal(seen.code, "E_READ", slot);
      assert.equal(seen.file, i + 1, slot);
      assert.match(seen.text, new RegExp(`^${TEXTS.es.failedTitle}`), slot);
      // El motivo que da el navegador puede nombrar rutas: no se pinta.
      assert.doesNotMatch(seen.text, /RUTA_PRIVADA/, slot);
    });
});

test("página: un archivo mayor que el límite se rechaza por su tamaño, sin llegar a leerlo", () =>
  withPage(html, async (window) => {
    chooseSized(window, "initial", MAX_FILE + 1);
    press(window, "check");
    const over = await settled(window);
    assert.equal(over.code, "E_SIZE");
    assert.equal(over.file, 1);
    assert.equal(reads(window), 0);
    // Justo en el límite sí se lee: lo que falla entonces es el contenido.
    chooseSized(window, "initial", MAX_FILE);
    press(window, "check");
    assert.equal((await settled(window)).code, "E_SIZE");
    assert.equal(reads(window), 1);
  }));

test("página: si le falta un control, el guion se detiene y no enseña nada a medias", () => {
  for (const id of [
    "language",
    "initial",
    "expected",
    "check",
    "reset",
    "result",
  ]) {
    /** @type {unknown[]} */
    const errors = [];
    const broken = html.replace(`id="${id}"`, `id="otro-${id}"`);
    assert.notEqual(broken, html, id);
    const window = openPage(broken, { errors });
    try {
      const { document } = window;
      assert.equal(errors.length, 1, id);
      assert.match(inspect(errors[0]), /Página incompleta/, id);
      // Lo que esperaba al guion sigue oculto, y la página no se da por lista.
      assert.equal(document.documentElement.dataset.ready, undefined, id);
      assert.equal(one(document, "main", window.HTMLElement).hidden, true, id);
    } finally {
      window.close();
    }
  }
});

test("página: un rótulo que no está en el catálogo, o que no es un texto, no se inventa", () => {
  for (const key of ["no-existe", "errors", "files"]) {
    const window = openPage(
      html.replace('data-text="lead"', `data-text="${key}"`),
    );
    try {
      const { document } = window;
      assert.equal(
        document.querySelector(`[data-text="${key}"]`)?.textContent,
        "",
        key,
      );
      assert.equal(document.querySelector("h1")?.textContent, TEXTS.es.title);
    } finally {
      window.close();
    }
  }
});

test("página: tras un rechazo por tamaño o lectura, la misma página comprueba un archivo válido", async () => {
  const initial = await example("interop/01-inicial");
  await withPage(html, async (window) => {
    chooseUnreadable(window, "initial");
    press(window, "check");
    assert.equal((await settled(window)).code, "E_READ");
    assert.equal((await check(window, [initial])).verdict, "valid");
  });
});
