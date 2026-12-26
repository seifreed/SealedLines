// Textos de la página, sin página: los siete idiomas de la aplicación con las mismas claves, el
// idioma que corresponde a lo que prefiere el navegador y la sustitución de marcadores.
import assert from "node:assert/strict";
import { test } from "node:test";
import { CODES } from "../../errors.mjs";
import {
  DEFAULT_LANGUAGE,
  LANGUAGES,
  LANGUAGE_NAMES,
  TEXTS,
  fill,
  preferredLanguage,
  toLanguage,
} from "../texts.mjs";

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

test("idiomas: los siete de la aplicación, con las mismas claves y los mismos marcadores", () => {
  assert.deepEqual([...LANGUAGES], APPLICATION);
  assert.deepEqual(Object.keys(TEXTS), APPLICATION);
  assert.deepEqual(Object.keys(LANGUAGE_NAMES), APPLICATION);
  // Cada idioma se nombra a sí mismo: así se reconoce sin entender el que esté activo.
  assert.deepEqual(Object.values(LANGUAGE_NAMES), [
    "Castellano",
    "English",
    "Català",
    "Valencià",
    "Euskara",
    "Galego",
    "Aranés",
  ]);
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
    [["fr", "de-DE"], "es"],
    [[], "es"],
    // «valencia» solo hace valenciano al catalán.
    [["es-valencia"], "es"],
    [["en-valencia", "gl"], "en"],
  ];
  for (const [preferred, language] of cases)
    assert.equal(preferredLanguage(preferred), language, preferred.join());
  assert.equal(DEFAULT_LANGUAGE, "es");
});

test("idiomas: un código que no es de la página no es un idioma", () => {
  for (const language of LANGUAGES)
    assert.equal(toLanguage(language), language);
  for (const other of ["", "fr", "ES", "es-ES", "ca-", "oc"])
    assert.equal(toLanguage(other), undefined, other);
});

test("idiomas: cada marcador se sustituye por su valor, y el que no lo tiene queda escrito", () => {
  assert.equal(fill("Posición {n}", { n: 3 }), "Posición 3");
  assert.equal(
    fill("Posiciones {from} a {to}: {from}", { from: 1, to: 2 }),
    "Posiciones 1 a 2: 1",
  );
  assert.equal(fill("Código: {code}", { code: "{n}", n: 5 }), "Código: {n}");
  assert.equal(
    fill("Sin {valor} ni {toString}", { n: 1 }),
    "Sin {valor} ni {toString}",
  );
  assert.equal(fill("Sin marcadores", { n: 1 }), "Sin marcadores");
  assert.equal(fill("{n}", { n: 0 }), "0");
  assert.equal(fill("{name}", { name: "" }), "");
});
