// Textos de la página por idioma: los mismos siete de la aplicación. Cada catálogo vive en
// `texts/` con las mismas claves; `{n}`, `{from}`, `{to}`, `{code}`, `{file}` y `{name}` se
// sustituyen al pintar.
import ca from "./texts/ca.mjs";
import caValencia from "./texts/ca-valencia.mjs";
import en from "./texts/en.mjs";
import es from "./texts/es.mjs";
import eu from "./texts/eu.mjs";
import gl from "./texts/gl.mjs";
import ocAranes from "./texts/oc-aranes.mjs";

/**
 * Textos de un idioma: las claves del castellano.
 * @typedef {import("./texts/es.mjs").Texts} Texts
 */

/**
 * Castellano, inglés, catalán, valenciano, euskera, gallego y aranés. Los códigos son etiquetas
 * BCP 47 válidas: sirven tal cual para `<html lang>`.
 */
export const LANGUAGES = /** @type {const} */ ([
  "es",
  "en",
  "ca",
  "ca-valencia",
  "eu",
  "gl",
  "oc-aranes",
]);

/**
 * Idioma de la página.
 * @typedef {(typeof LANGUAGES)[number]} Language
 */

/** @type {Language} */
export const DEFAULT_LANGUAGE = "es";

/** @type {Readonly<Record<Language, Texts>>} */
export const TEXTS = {
  es,
  en,
  ca,
  "ca-valencia": caValencia,
  eu,
  gl,
  "oc-aranes": ocAranes,
};

/**
 * Nombre de cada idioma en ese mismo idioma: así se reconoce sin entender el activo.
 * @type {Readonly<Record<Language, string>>}
 */
export const LANGUAGE_NAMES = {
  es: "Castellano",
  en: "English",
  ca: "Català",
  "ca-valencia": "Valencià",
  eu: "Euskara",
  gl: "Galego",
  "oc-aranes": "Aranés",
};

/**
 * El idioma con ese código, si es uno de los de la página.
 * @param {string} code
 * @returns {Language | undefined}
 */
export const toLanguage = (code) =>
  LANGUAGES.find((language) => language === code);

/**
 * Idioma de la página que corresponde a una etiqueta del navegador, si lo hay.
 * @param {string} tag
 * @returns {Language | undefined}
 */
function matchLanguage(tag) {
  // Partir una etiqueta da siempre al menos un trozo: el primero es el idioma.
  const subtags = /** @type {[string, ...string[]]} */ (
    tag.toLowerCase().split("-")
  );
  const [language] = subtags;
  // «ca-ES-valencia» y «ca-valencia» son valenciano; cualquier occitano, aranés.
  if (language === "ca" && subtags.includes("valencia")) return "ca-valencia";
  if (language === "oc") return "oc-aranes";
  return toLanguage(language);
}

/**
 * Primer idioma de la página entre los que prefiere la persona, en su orden; si ninguno lo es,
 * castellano. Es el mismo criterio que usa la aplicación.
 * @param {readonly string[]} preferred Por ejemplo, `navigator.languages`.
 * @returns {Language}
 */
export function preferredLanguage(preferred) {
  for (const tag of preferred) {
    const language = matchLanguage(tag);
    if (language) return language;
  }
  return DEFAULT_LANGUAGE;
}

/**
 * Sustituye los marcadores `{clave}` de un texto.
 * @param {string} template
 * @param {Record<string, string | number>} values
 * @returns {string}
 */
export const fill = (template, values) =>
  template.replace(/\{(\w+)\}/g, (marker, key) =>
    Object.hasOwn(values, key) ? String(values[key]) : marker,
  );
