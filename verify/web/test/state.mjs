// Estado de la página: un veredicto solo se ve mientras la entrada es la que se comprobó, y una
// comprobación que ya no corresponde a la entrada actual no llega a pintarse.
import assert from "node:assert/strict";
import { test } from "node:test";
import { createSession } from "../session.mjs";
import { NOT_A_RECEIPT, example, html } from "./built.mjs";
import {
  check,
  choose,
  drop,
  idle,
  one,
  press,
  settled,
  showMessages,
  textToggle,
  typeReference,
  verdict,
  withPage,
} from "./page.mjs";

/**
 * @import { Verdict } from "../session.mjs"
 * @import { ChainResult } from "../../types.mjs"
 */

/** @param {(window: Window & typeof globalThis) => Promise<void>} scenario */
const onPage = (scenario) => withPage(html, scenario);

/** @param {Window & typeof globalThis} window */
const text = (window) =>
  one(window.document, "#result", window.HTMLElement).textContent;
/** @param {Window & typeof globalThis} window */
const checkButton = (window) =>
  one(window.document, "#check", window.HTMLButtonElement);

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

test("sesión: ver los mensajes se pide para cada resultado válido", () => {
  /** @type {ChainResult} */
  const result = {
    format: 1,
    receipt_id: "referencia",
    comparison: "pending",
    lines: [{ kind: "revealed", position: 1, alias: "A", text: "Hola" }],
  };
  /** @type {Verdict} */
  const valid = { kind: "valid", result };
  const session = createSession();
  // Sin un resultado válido no hay nada que mostrar.
  session.toggleText();
  assert.equal(session.textShown(), false);
  const rejecting = session.begin();
  session.toggleText();
  assert.equal(session.textShown(), false);
  rejecting({ kind: "rejected", code: "E_JSON", file: 1 });
  session.toggleText();
  assert.equal(session.textShown(), false);

  session.begin()(valid);
  assert.equal(session.textShown(), false);
  session.toggleText();
  assert.equal(session.textShown(), true);
  session.toggleText();
  assert.equal(session.textShown(), false);

  // Otra comprobación, su veredicto o un cambio de entrada los vuelven a ocultar.
  session.toggleText();
  const again = session.begin();
  assert.equal(session.textShown(), false);
  again(valid);
  session.toggleText();
  session.begin()(valid);
  assert.equal(session.textShown(), false);
  session.toggleText();
  session.invalidate();
  assert.equal(session.textShown(), false);
});

test("página: mostrar y ocultar los mensajes repinta desde el estado y conserva el foco", async () => {
  const initial = await example("interop/01-inicial");
  await onPage(async (window) => {
    const { document } = window;
    await check(window, [initial]);
    assert.equal(document.querySelector("#result .message"), null);
    assert.equal(textToggle(window).getAttribute("aria-expanded"), "false");

    showMessages(window);
    assert.equal(
      document.querySelector("#result .message")?.textContent,
      "Si haces eso, no vuelvas mañana.",
    );
    assert.equal(textToggle(window).getAttribute("aria-expanded"), "true");
    assert.equal(
      textToggle(window).textContent,
      "Ocultar los mensajes revelados",
    );
    assert.equal(document.activeElement, textToggle(window));

    showMessages(window);
    assert.equal(document.querySelector("#result .message"), null);
    assert.equal(document.activeElement, textToggle(window));

    // Un veredicto nuevo, aunque sea de la misma entrada, empieza con el texto oculto.
    showMessages(window);
    press(window, "check");
    assert.equal(verdict(window), null);
    await settled(window);
    assert.equal(document.querySelector("#result .message"), null);
    assert.equal(textToggle(window).getAttribute("aria-expanded"), "false");
  });
});

test("página: «Empezar de nuevo» vacía la referencia escrita y el campo la refleja", async () => {
  const initial = await example("interop/01-inicial");
  await onPage(async (window) => {
    const expected = one(window.document, "#expected", window.HTMLInputElement);
    typeReference(window, "REFERENCIA_AJENA");
    assert.equal((await check(window, [initial])).code, "E_RECEIPT_MISMATCH");
    assert.equal(expected.value, "REFERENCIA_AJENA");
    press(window, "reset");
    assert.equal(expected.value, "");
    // La referencia borrada no se coteja: la misma entrada, sin ella, es válida.
    const again = await check(window, [initial]);
    assert.equal(again.verdict, "valid");
    assert.equal(again.comparison, "pending");
  });
});

test("página: un campo de referencia en blanco no es una referencia; con blancos alrededor, se coteja", async () => {
  const initial = await example("interop/01-inicial");
  await onPage(async (window) => {
    const blank = await check(window, [initial], "   ");
    assert.equal(blank.verdict, "valid");
    assert.equal(blank.comparison, "pending");
    const padded = await check(window, [initial], `  ${blank.details[1]}  `);
    assert.equal(padded.verdict, "valid");
    assert.equal(padded.comparison, "matched");
    // Lo escrito sigue en el campo tal como se escribió.
    const field = one(window.document, "#expected", window.HTMLInputElement);
    assert.equal(field.value, `  ${blank.details[1]}  `);
    const other = await check(window, [initial], "  REFERENCIA_AJENA  ");
    assert.equal(other.code, "E_RECEIPT_MISMATCH");
    assert.equal(other.file, 1);
  });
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
    await idle(window);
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
    await idle(window);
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
    await idle(window);
    const final = await settled(window);
    assert.equal(final.verdict, "invalid");
    assert.equal(final.code, "E_JSON");
    assert.equal(checkButton(window).disabled, false);
  });
});

test("página: en reposo, una comprobación que sigue vigente ya ha pintado su veredicto", async () => {
  // Es lo que da valor a esperar el reposo para afirmar una ausencia: si la comprobación de un
  // recibo válido, con todas sus firmas, aún estuviera en curso, no habría veredicto que mirar.
  const initial = await example("interop/01-inicial");
  const request = await example("interop/02-pedir-contexto");
  const grant = await example("interop/03-ampliacion");
  await onPage(async (window) => {
    choose(window, "initial", initial);
    choose(window, "request", request);
    choose(window, "grant", grant);
    press(window, "check");
    assert.equal(verdict(window), null);
    await idle(window);
    assert.equal(verdict(window)?.getAttribute("data-verdict"), "valid");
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
