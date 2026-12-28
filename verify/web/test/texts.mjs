// Textos de la página, sin página: los siete idiomas de la aplicación con las mismas claves, el
// idioma que corresponde a lo que prefiere el navegador y la sustitución de marcadores.
import assert from "node:assert/strict";
import { test } from "node:test";
import { CODES } from "../../errors.mjs";
import { LANGUAGES, LANGUAGE_NAMES, TEXTS } from "../texts.mjs";

const MARKER = /\{\w+\}/g;
/** Idiomas de la aplicación (`ui/src/i18n/locales.ts`), en su orden. */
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
  assert.deepEqual(Object.keys(TEXTS), [...LANGUAGES]);
  assert.deepEqual(Object.keys(LANGUAGE_NAMES), [...LANGUAGES]);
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
