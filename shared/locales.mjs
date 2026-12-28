/** @type {readonly ["es", "en", "ca", "ca-valencia", "eu", "gl", "oc-aranes"]} */
export const LOCALES = Object.freeze([
  "es",
  "en",
  "ca",
  "ca-valencia",
  "eu",
  "gl",
  "oc-aranes",
]);

/** @typedef {(typeof LOCALES)[number]} Locale */

/** @type {Locale} */
export const DEFAULT_LOCALE = "es";

/** @type {Readonly<Record<Locale, string>>} */
export const LOCALE_NAMES = Object.freeze({
  es: "Castellano",
  en: "English",
  ca: "Català",
  "ca-valencia": "Valencià",
  eu: "Euskara",
  gl: "Galego",
  "oc-aranes": "Aranés",
});

/** @param {string} code @returns {Locale | undefined} */
export const toLocale = (code) =>
  /** @type {Locale | undefined} */ (LOCALES.find((locale) => locale === code));

/** @param {string} tag @returns {Locale | undefined} */
function matchLocale(tag) {
  const subtags = tag.toLowerCase().split("-");
  const [language = ""] = subtags;
  if (language === "ca" && subtags.includes("valencia")) return "ca-valencia";
  if (language === "oc") return "oc-aranes";
  return toLocale(language);
}

/**
 * Primer idioma admitido entre las preferencias; usa el idioma de referencia si ninguno sirve.
 * @param {readonly string[]} preferred
 * @returns {Locale}
 */
export function detectLocale(preferred) {
  for (const tag of preferred) {
    const locale = matchLocale(tag);
    if (locale) return locale;
  }
  return DEFAULT_LOCALE;
}

/**
 * Sustituye marcadores propios; deja escrito cualquier marcador sin valor.
 * @param {string} template
 * @param {Readonly<Record<string, string | number>>} values
 */
export const fill = (template, values) =>
  template.replace(/\{(\w+)\}/g, (hole, name) =>
    Object.hasOwn(values, name) ? String(values[name]) : hole,
  );
