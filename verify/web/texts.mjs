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
export {
  DEFAULT_LOCALE as DEFAULT_LANGUAGE,
  LOCALE_NAMES as LANGUAGE_NAMES,
  LOCALES as LANGUAGES,
  detectLocale as preferredLanguage,
  fill,
  toLocale as toLanguage,
} from "../../shared/locales.mjs";

/**
 * Textos de un idioma: las claves del castellano.
 * @typedef {import("./texts/es.mjs").Texts} Texts
 */

/** @typedef {import("../../shared/locales.mjs").Locale} Language */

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
