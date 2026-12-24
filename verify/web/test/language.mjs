// Idiomas de la página: los siete de la aplicación, con las mismas claves, elegidos por lo que
// prefiere el navegador o con el selector, y sin guardar nada.
import assert from "node:assert/strict";
import { test } from "node:test";
import { CODES } from "../../errors.mjs";
import {
  DEFAULT_LANGUAGE,
  LANGUAGES,
  LANGUAGE_NAMES,
  TEXTS,
  preferredLanguage,
} from "../texts.mjs";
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

const MARKER = /\{\w+\}/g;
/** Idiomas de la aplicación (`ui/src/i18n/locales.ts`), en su orden. */
const APPLICATION = ["es", "en", "ca", "ca-valencia", "eu", "gl", "oc-aranes"];

/**
 * Cada texto de un catálogo con su ruta: `errors.E_JSON`, `files.0`, `title`…
 * @param {object} catalog
 * @param {string} [prefix]
 * @returns {[path: string, text: string][]}
 */
const entries = (catalog, prefix = "") =>
  Object.entries(catalog).flatMap(([key, value]) =>
    typeof value === "string"
      ? [[`${prefix}${key}`, value]]
      : entries(value, `${prefix}${key}.`),
  );

/** @param {string} text */
const markers = (text) => (text.match(MARKER) ?? []).sort();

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

test("idiomas: los siete de la aplicación, con las mismas claves y los mismos marcadores", () => {
  assert.deepEqual([...LANGUAGES], APPLICATION);
  assert.deepEqual(Object.keys(TEXTS), APPLICATION);
  assert.deepEqual(Object.keys(LANGUAGE_NAMES), APPLICATION);
  const reference = entries(TEXTS.es);
  assert.deepEqual(Object.keys(TEXTS.es.errors), [...CODES]);
  assert.equal(TEXTS.es.files.length, 3);
  for (const language of LANGUAGES) {
    const catalog = entries(TEXTS[language]);
    assert.deepEqual(
      catalog.map(([path]) => path),
      reference.map(([path]) => path),
      language,
    );
    for (const [i, [path, text]] of catalog.entries()) {
      assert.notEqual(text.trim(), "", `${language}: ${path}`);
      assert.deepEqual(
        markers(text),
        markers(reference[i]?.[1] ?? ""),
        `${language}: ${path}`,
      );
    }
  }
  // Ningún catálogo es una copia de otro: cada idioma tiene su texto de alcance.
  const scopes = new Set(LANGUAGES.map((language) => TEXTS[language].scope));
  assert.equal(scopes.size, LANGUAGES.length);
  for (const language of LANGUAGES)
    assert.match(TEXTS[language].scope, /WhatsApp/, language);
});

test("idiomas: el inicial es el primero de la página entre los que prefiere el navegador", () => {
  /** @type {[preferred: string[], language: Language][]} */
  const cases = [
    [["es-ES", "en"], "es"],
    [["en-GB"], "en"],
    [["fr-FR", "ca"], "ca"],
    [["ca-ES-valencia", "ca"], "ca-valencia"],
    [["ca-valencia"], "ca-valencia"],
    [["eu"], "eu"],
    [["gl-ES"], "gl"],
    [["oc"], "oc-aranes"],
    [["oc-ES-aranes"], "oc-aranes"],
    [["fr", "de-DE"], DEFAULT_LANGUAGE],
    [[], DEFAULT_LANGUAGE],
  ];
  for (const [preferred, language] of cases)
    assert.equal(preferredLanguage(preferred), language, preferred.join());
});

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
