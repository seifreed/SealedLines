// Dirección del texto de un recibo en la página: la da el propio texto, y el nombre de un
// carácter señalado queda aislado de ella. jsdom no compone líneas, así que se comprueba lo que
// decide el resultado en un navegador: las reglas del estilo que viaja en la página construida y
// que la vista no fuerza una dirección por su cuenta.
import assert from "node:assert/strict";
import test from "node:test";
import { parseRules } from "../../../scripts/accessibility/css.mjs";
import { inlineContent } from "../../../scripts/verify-html/page.mjs";
import { MARKED_CODE, builder } from "../dom.mjs";
import { TEXTS } from "../texts.mjs";
import { resultView } from "../view.mjs";
import { html } from "./built.mjs";
import { openWithoutScript } from "./page.mjs";

/** @import { ChainResult } from "../../types.mjs" */

const RULES = parseRules(inlineContent(html).style);

/**
 * Declaraciones de un selector del estilo de la página: gana la última, como en la cascada.
 * @param {string} selector
 * @returns {Map<string, string>}
 */
function declarations(selector) {
  const body = RULES.get(selector);
  assert.ok(body, `Falta la regla ${selector}`);
  /** @type {Map<string, string>} */
  const declared = new Map();
  for (const declaration of body.split(";")) {
    const colon = declaration.indexOf(":");
    if (colon === -1) continue;
    declared.set(
      declaration.slice(0, colon).trim().toLowerCase(),
      declaration.slice(colon + 1).trim(),
    );
  }
  return declared;
}

test("dirección: el alias y el mensaje se leen en la dirección de su propio texto", () => {
  for (const selector of [".alias", ".message"])
    assert.equal(
      declarations(selector).get("unicode-bidi"),
      "plaintext",
      selector,
    );
  // Los saltos de línea del mensaje se conservan: cada párrafo toma su dirección.
  assert.equal(declarations(".message").get("white-space"), "pre-wrap");
});

test("dirección: el nombre de un carácter señalado va aislado y se distingue del texto", () => {
  const mark = declarations(`.${MARKED_CODE}`);
  assert.equal(mark.get("unicode-bidi"), "isolate");
  assert.match(mark.get("border") ?? "", /^1px dashed currentcolor$/i);
  assert.equal(mark.get("font-family"), "monospace");
  // No pinta color propio: hereda el del texto, cuyo contraste ya se mide.
  assert.equal(mark.has("color"), false);
  assert.equal(mark.has("background"), false);
});

test("dirección: un texto de derecha a izquierda se pinta entero y sin dirección impuesta", () => {
  const window = openWithoutScript("<!doctype html><title>vacía</title>");
  try {
    const { document } = window;
    const alias = "\u05d3\u05e0\u05d4";
    const message =
      "\u05e9\u05dc\u05d5\u05dd \u05e2\u05d5\u05dc\u05dd\nhello \u202e\u0645\u0631\u062d\u0628\u0627";
    /** @type {ChainResult} */
    const result = {
      format: 1,
      receipt_id: "referencia",
      comparison: "pendiente",
      lines: [{ kind: "revealed", position: 1, alias, text: message }],
    };
    const text = { shown: true, toggle() {} };
    document.body.append(
      ...resultView(builder(document), TEXTS.es, result, text),
    );
    const shownAlias = document.querySelector(".alias");
    const shownMessage = document.querySelector(".message");
    assert.equal(shownAlias?.textContent, alias);
    assert.equal(
      shownMessage?.textContent,
      message.replace("\u202e", "U+202E"),
    );
    // La dirección la decide la regla `unicode-bidi: plaintext`, no un atributo: ni el alias,
    // ni el mensaje, ni la lista que los contiene fijan una.
    for (const element of document.querySelectorAll("[dir]"))
      assert.equal(element.className, MARKED_CODE);
    const marks = [...document.querySelectorAll(`.${MARKED_CODE}`)];
    assert.deepEqual(
      marks.map((mark) => [mark.textContent, mark.getAttribute("dir")]),
      [["U+202E", "ltr"]],
    );
    assert.equal(marks[0]?.parentElement, shownMessage);
  } finally {
    window.close();
  }
});
