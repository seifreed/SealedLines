// Salir de la página: el navegador puede guardarla tal como está y devolverla con «atrás».
import assert from "node:assert/strict";
import { test } from "node:test";
import { createSession } from "../session.mjs";
import { example, html } from "./built.mjs";
import { check, openPage, showMessages, textToggle, verdict } from "./page.mjs";

test("sesión: ocultar los mensajes conserva el resultado y no los muestra si no se veían", () => {
  /** @type {import("../session.mjs").Verdict} */
  const valid = {
    kind: "valid",
    result: {
      format: 1,
      receipt_id: "referencia",
      comparison: "pendiente",
      lines: [{ kind: "revealed", position: 1, alias: "A", text: "Hola" }],
    },
  };
  const session = createSession();
  session.hideText();
  assert.equal(session.textShown(), false);
  session.begin()(valid);
  session.hideText();
  assert.equal(session.textShown(), false);
  session.toggleText();
  assert.equal(session.textShown(), true);
  session.hideText();
  assert.equal(session.textShown(), false);
  assert.deepEqual(session.outcome(), valid);
});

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
