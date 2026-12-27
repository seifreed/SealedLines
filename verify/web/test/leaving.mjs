// Salir de la página: el navegador puede guardarla tal como está y devolverla con «atrás».
import assert from "node:assert/strict";
import { test } from "node:test";
import { example, html } from "./built.mjs";
import { check, openPage, showMessages, textToggle, verdict } from "./page.mjs";

test("página: al salir de ella los mensajes revelados dejan de verse y el veredicto sigue", async () => {
  const initial = await example("interop/01-inicial");
  const window = openPage(html);
  try {
    const { document } = window;
    await check(window, [initial]);
    showMessages(window);
    assert.notEqual(document.querySelector("#result .message"), null);

    // Lo que el navegador guarda para «atrás» es la página tal como queda tras este aviso.
    window.dispatchEvent(new window.Event("pagehide"));
    assert.equal(document.querySelector("#result .message"), null);
    assert.equal(textToggle(window).getAttribute("aria-expanded"), "false");
    assert.notEqual(verdict(window), null);

    // Al volver, verlos se pide otra vez.
    showMessages(window);
    assert.notEqual(document.querySelector("#result .message"), null);
  } finally {
    window.close();
  }
});

test("página: salir sin haber pedido ver los mensajes no cambia lo que se ve", async () => {
  const initial = await example("interop/01-inicial");
  const window = openPage(html);
  try {
    const before = (await check(window, [initial])).text;
    window.dispatchEvent(new window.Event("pagehide"));
    assert.equal(window.document.querySelector("#result")?.textContent, before);
  } finally {
    window.close();
  }
});
