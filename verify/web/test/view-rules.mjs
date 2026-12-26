// Reglas de las vistas: el contenido de un archivo es texto, lo que se ve lo decide quien las
// llama y «No válido» se reserva para un veredicto.
import assert from "node:assert/strict";
import { test } from "node:test";
import { CODES, isVerdict } from "../../errors.mjs";
import { builder } from "../dom.mjs";
import { TEXTS } from "../texts.mjs";
import { failureView, resultView } from "../view.mjs";
import { one, openWithoutScript } from "./page.mjs";

/**
 * @import { ErrorCode } from "../../errors.mjs"
 * @import { ChainResult } from "../../types.mjs"
 */

test("vista: el contenido de un recibo se pinta como texto y con los controles a la vista", () => {
  const window = openWithoutScript("<!doctype html><title>vacía</title>");
  try {
    const hostile = '<img src=x onerror="alert(1)">\u202e\u0007\nfin';
    /** @type {ChainResult} */
    const result = {
      format: 1,
      receipt_id: "<b>referencia</b>",
      comparison: "pending",
      lines: [
        { kind: "private", position: 1 },
        { kind: "revealed", position: 2, alias: "<i>A</i>", text: hostile },
      ],
    };
    const make = builder(window.document);
    const text = { shown: true, toggle() {} };
    window.document.body.append(...resultView(make, TEXTS.es, result, text));
    assert.equal(window.document.querySelector("img, b, i, script"), null);
    assert.equal(
      window.document.querySelector(".message")?.textContent,
      '<img src=x onerror="alert(1)">U+202EU+0007\nfin',
    );
    assert.equal(
      window.document.querySelector(".alias")?.textContent,
      "<i>A</i>",
    );
  } finally {
    window.close();
  }
});

test("vista: la vista pinta lo que recibe; mostrar u ocultar no es estado suyo", () => {
  const window = openWithoutScript("<!doctype html><title>vacía</title>");
  try {
    const { document } = window;
    /** @type {ChainResult} */
    const result = {
      format: 1,
      receipt_id: "referencia",
      comparison: "pending",
      lines: [{ kind: "revealed", position: 1, alias: "A", text: "Hola" }],
    };
    let asked = 0;
    for (const shown of [false, true]) {
      const text = { shown, toggle: () => (asked += 1) };
      document.body.replaceChildren(
        ...resultView(builder(document), TEXTS.es, result, text),
      );
      const toggle = one(document, "button", window.HTMLButtonElement);
      assert.equal(toggle.getAttribute("aria-expanded"), String(shown));
      assert.equal(
        toggle.textContent,
        shown ? TEXTS.es.hideText : TEXTS.es.showText,
      );
      assert.equal(document.querySelector(".message") !== null, shown);
      // Pulsar solo avisa: lo que se ve no cambia hasta que se vuelva a pintar.
      toggle.click();
      assert.equal(document.querySelector(".message") !== null, shown);
    }
    assert.equal(asked, 2);
  } finally {
    window.close();
  }
});

test("vista: «No válido» solo para un veredicto; lo demás es una comprobación que no se hizo", () => {
  const window = openWithoutScript("<!doctype html><title>vacía</title>");
  try {
    const make = builder(window.document);
    const texts = TEXTS.es;
    /** @param {ErrorCode} code */
    const title = (code) =>
      failureView(make, texts, code, null)[0]?.querySelector("h3")?.textContent;
    assert.deepEqual(
      CODES.filter((code) => !isVerdict(code)),
      [
        "E_USAGE",
        "E_READ",
        "E_SCHEMAS_UNAVAILABLE",
        "E_DEPENDENCIES",
        "E_INTERNAL",
      ],
    );
    for (const code of CODES)
      assert.equal(
        title(code),
        isVerdict(code) ? texts.invalidTitle : texts.failedTitle,
        code,
      );
    assert.equal(title("E_SCHEMAS_UNAVAILABLE"), "No se pudo comprobar");
    assert.equal(title("E_OUTER_SIGNATURE"), "No válido");
  } finally {
    window.close();
  }
});
