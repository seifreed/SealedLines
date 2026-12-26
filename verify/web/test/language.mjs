// Idiomas en la página construida: se abre en el que prefiere el navegador, se cambia con el
// selector y no guarda nada. Los catálogos y la elección del idioma se prueban en `texts.mjs`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { LANGUAGES, LANGUAGE_NAMES, TEXTS } from "../texts.mjs";
import { NOT_A_RECEIPT, example, html } from "./built.mjs";
import {
  check,
  one,
  openPage,
  openWithoutScript,
  showMessages,
  textToggle,
} from "./page.mjs";

/** @import { Language } from "../texts.mjs" */

/**
 * Elige un idioma en el selector de la página.
 * @param {Window & typeof globalThis} window
 * @param {Language} language
 */
function select(window, language) {
  const selector = one(window.document, "#language", window.HTMLSelectElement);
  selector.value = language;
  selector.dispatchEvent(new window.Event("change"));
}

test("página: se abre en el idioma del navegador y lo declara en `lang`", async () => {
  const initial = await example("interop-v2/01-inicial");
  for (const language of LANGUAGES) {
    const window = openPage(html, { languages: ["fr", language] });
    try {
      const { document } = window;
      const texts = TEXTS[language];
      assert.equal(document.documentElement.lang, language);
      assert.equal(document.title, texts.title);
      assert.equal(document.querySelector("h1")?.textContent, texts.title);
      const selector = one(document, "#language", window.HTMLSelectElement);
      assert.equal(selector.value, language);
      assert.equal(selector.labels[0]?.textContent, texts.language);
      assert.deepEqual(
        [...selector.options].map((option) => [option.value, option.lang]),
        LANGUAGES.map((code) => [code, code]),
      );
      assert.deepEqual(
        [...selector.options].map((option) => option.textContent),
        Object.values(LANGUAGE_NAMES),
      );
      assert.equal(
        selector.options[0]?.outerHTML,
        '<option value="es" lang="es">Castellano</option>',
      );
      const result = await check(window, [initial]);
      assert.equal(result.verdict, "valid");
      assert.ok(result.text.includes(texts.validTitle), language);
      assert.ok(result.text.includes(texts.scope), language);
      assert.ok(result.text.includes(texts.padding), language);
    } finally {
      window.close();
    }
  }
});

test("página: cambiar de idioma traduce también el veredicto, sin volver a comprobar", async () => {
  const initial = await example("interop/01-inicial");
  const window = openPage(html);
  try {
    const { document } = window;
    const result = one(document, "#result", window.HTMLElement);
    await check(window, [initial]);
    showMessages(window);
    for (const language of LANGUAGES) {
      select(window, language);
      const texts = TEXTS[language];
      assert.equal(document.documentElement.lang, language);
      assert.equal(document.title, texts.title);
      assert.equal(
        document.querySelector("#result .verdict")?.textContent,
        texts.validTitle + texts.validText,
      );
      assert.equal(document.querySelector("#check")?.textContent, texts.check);
      // Los mensajes que se pidió ver siguen a la vista: el idioma no es parte de la entrada.
      assert.equal(
        result.querySelector(".message")?.textContent,
        "Si haces eso, no vuelvas mañana.",
        language,
      );
      assert.equal(textToggle(window).textContent, texts.hideText);
      assert.equal(textToggle(window).getAttribute("aria-expanded"), "true");
    }
    select(window, "en");
    await check(window, [NOT_A_RECEIPT]);
    select(window, "gl");
    assert.ok(result.textContent.includes(TEXTS.gl.errors.E_JSON));
    assert.ok(result.textContent.includes(TEXTS.gl.files[0] ?? ""));
  } finally {
    window.close();
  }
});

test("página: un selector que no nombra un idioma de la página deja el que había", () => {
  const window = openPage(html, { languages: ["gl"] });
  try {
    const { document } = window;
    const selector = one(document, "#language", window.HTMLSelectElement);
    // Sin opción con ese valor, el selector se queda sin ninguna elegida.
    selector.value = "fr";
    selector.dispatchEvent(new window.Event("change"));
    assert.equal(document.documentElement.lang, "gl");
    assert.equal(document.title, TEXTS.gl.title);
    assert.equal(selector.value, "gl");
  } finally {
    window.close();
  }
});

test("página: sin JavaScript, el aviso va en los siete idiomas", () => {
  const notes = /<noscript>([\s\S]*?)<\/noscript>/.exec(html)?.[1] ?? "";
  assert.deepEqual(
    [...notes.matchAll(/<p lang="([^"]+)">([^<]+)<\/p>/g)].map(
      ([, language, text]) => [language, text],
    ),
    LANGUAGES.map((language) => [language, TEXTS[language].noscript]),
  );
});

test("página: sin JavaScript solo se ve el aviso; ningún control queda a la vista sin rótulo", () => {
  const window = openWithoutScript(html);
  try {
    const { document } = window;
    const controls = document.querySelectorAll(
      "input, select, button, label, summary, h1, h2",
    );
    assert.ok(controls.length >= 10);
    for (const control of controls)
      assert.ok(control.closest("[hidden]"), control.outerHTML);
    const notice = document.querySelector("noscript");
    assert.equal(notice?.closest("[hidden]"), null);
    assert.equal(notice?.querySelectorAll("p[lang]").length, LANGUAGES.length);
  } finally {
    window.close();
  }
});

test("página: con JavaScript, lo que estaba oculto a la espera del guion se ve", () => {
  const window = openPage(html);
  try {
    const { document } = window;
    assert.equal(document.querySelector("[hidden]"), null);
    assert.ok(document.querySelector("h1")?.textContent);
  } finally {
    window.close();
  }
});
