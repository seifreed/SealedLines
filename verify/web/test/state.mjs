// Estado de la página: un veredicto solo se ve mientras la entrada es la que se comprobó, y una
// comprobación que ya no corresponde a la entrada actual no llega a pintarse.
import assert from "node:assert/strict";
import { test } from "node:test";
import { createSession } from "../session.mjs";
import { NOT_A_RECEIPT, example, html } from "./built.mjs";
import {
  check,
  choose,
  one,
  openPage,
  press,
  quiet,
  settled,
  typeReference,
  verdict,
} from "./page.mjs";

/** @import { Verdict } from "../session.mjs" */

/**
 * Abre la página, ejecuta el caso y la cierra.
 * @param {(window: Window & typeof globalThis) => Promise<void>} scenario
 */
async function onPage(scenario) {
  const window = openPage(html);
  try {
    await scenario(window);
  } finally {
    window.close();
  }
}

/** @param {Window & typeof globalThis} window */
const text = (window) =>
  one(window.document, "#result", window.HTMLElement).textContent;
/** @param {Window & typeof globalThis} window */
const checkButton = (window) =>
  one(window.document, "#check", window.HTMLButtonElement);

/**
 * Suelta un archivo en la zona de la página.
 * @param {Window & typeof globalThis} window
 * @param {Uint8Array<ArrayBuffer>} bytes
 * @param {string} name
 */
function drop(window, bytes, name) {
  const event = new window.Event("drop", { bubbles: true, cancelable: true });
  Object.defineProperty(event, "dataTransfer", {
    value: { files: [new window.File([bytes], name)] },
  });
  one(window.document, "#drop", window.HTMLElement).dispatchEvent(event);
}

test("sesión: el veredicto de una entrada anterior se descarta", () => {
  /** @type {Verdict} */
  const rejected = { kind: "rejected", code: "E_JSON", file: 1 };
  const session = createSession();
  assert.deepEqual(session.outcome(), { kind: "idle" });

  const first = session.begin();
  assert.deepEqual(session.outcome(), { kind: "checking" });
  assert.equal(first(rejected), true);
  assert.deepEqual(session.outcome(), rejected);
  session.invalidate();
  assert.deepEqual(session.outcome(), { kind: "idle" });

  // La entrada cambia durante la comprobación: su veredicto llega tarde y no cuenta.
  const stale = session.begin();
  session.invalidate();
  assert.equal(stale(rejected), false);
  assert.deepEqual(session.outcome(), { kind: "idle" });

  // Dos comprobaciones cruzadas: solo cuenta la última pedida, termine cuando termine.
  const older = session.begin();
  const newer = session.begin();
  assert.equal(older(rejected), false);
  assert.deepEqual(session.outcome(), { kind: "checking" });
  assert.equal(newer(rejected), true);
  assert.equal(older(rejected), false);
  assert.deepEqual(session.outcome(), rejected);
});

test("página: cualquier cambio de entrada borra el veredicto anterior", async () => {
  const initial = await example("interop/01-inicial");
  const other = await example("interop/05-otro-recibo");
  /** @type {[name: string, change: (window: Window & typeof globalThis) => void][]} */
  const changes = [
    [
      "otro archivo",
      (window) => choose(window, "initial", other, "otro.slines"),
    ],
    ["petición", (window) => choose(window, "request", other)],
    ["ampliación", (window) => choose(window, "grant", other)],
    ["referencia", (window) => typeReference(window, "x")],
    ["archivo soltado", (window) => drop(window, other, "otro.slines")],
    ["empezar de nuevo", (window) => press(window, "reset")],
  ];
  for (const [name, change] of changes)
    await onPage(async (window) => {
      assert.equal((await check(window, [initial])).verdict, "valid");
      change(window);
      assert.equal(verdict(window), null, name);
      assert.match(text(window), /Todavía no has comprobado/, name);
      assert.doesNotMatch(text(window), /Válido/, name);
    });
  await onPage(async (window) => {
    await check(window, [initial]);
    choose(window, "initial", other, "otro.slines");
    const chosen = window.document.querySelector("#chosen")?.textContent;
    assert.equal(chosen, "Archivo elegido: otro.slines");
    assert.equal(checkButton(window).disabled, false);
  });
});

test("página: «Empezar de nuevo» durante una comprobación impide que llegue su veredicto", async () => {
  const initial = await example("interop/01-inicial");
  await onPage(async (window) => {
    choose(window, "initial", initial);
    press(window, "check");
    assert.equal(checkButton(window).disabled, true);
    assert.equal(checkButton(window).textContent, "Comprobando…");
    press(window, "reset");
    await quiet();
    assert.equal(verdict(window), null);
    assert.match(text(window), /Todavía no has comprobado/);
    assert.equal(checkButton(window).disabled, true);
    assert.equal(checkButton(window).textContent, "Comprobar");
    assert.equal(window.document.querySelector("#chosen")?.textContent, "");
  });
});

test("página: elegir otro archivo durante una comprobación no cruza los veredictos", async () => {
  const initial = await example("interop/01-inicial");
  await onPage(async (window) => {
    choose(window, "initial", initial);
    press(window, "check");
    choose(window, "initial", NOT_A_RECEIPT, "otro.slines");
    await quiet();
    assert.equal(verdict(window), null, "el veredicto del primero no aparece");
  });
  await onPage(async (window) => {
    // El segundo archivo se rechaza antes de que termine la comprobación del primero, que es
    // válido: si las dos pintaran, quedaría «Válido» bajo el nombre del segundo.
    choose(window, "initial", initial);
    press(window, "check");
    choose(window, "initial", NOT_A_RECEIPT, "otro.slines");
    press(window, "check");
    assert.equal((await settled(window)).code, "E_JSON");
    await quiet();
    const final = await settled(window);
    assert.equal(final.verdict, "invalid");
    assert.equal(final.code, "E_JSON");
    assert.equal(checkButton(window).disabled, false);
  });
});

test("página: mientras comprueba no admite otra comprobación de la misma entrada", async () => {
  const initial = await example("interop/01-inicial");
  await onPage(async (window) => {
    choose(window, "initial", initial);
    press(window, "check");
    press(window, "check");
    assert.equal(checkButton(window).disabled, true);
    assert.equal((await settled(window)).verdict, "valid");
    assert.equal(checkButton(window).disabled, false);
    assert.equal(
      window.document.activeElement,
      window.document.querySelector("#result h3"),
      "el veredicto recibe el foco",
    );
  });
});
