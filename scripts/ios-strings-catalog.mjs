// Los dos catálogos de Xcode que `scripts/ios-strings.mjs` deriva de los textos de Android, y en
// qué se aparta de ellos un catálogo leído. No toca el disco.
import { isRecord } from "./lib/json.mjs";
import { textsFor } from "./ios-strings-android.mjs";

/** @import { Language } from "./ios-strings-android.mjs" */

/** Idioma de referencia: su carpeta de Android declara todas las claves. */
export const REFERENCE = "es";
/**
 * Identificador de iOS de cada idioma y su carpeta de recursos de Android. Los de iOS se
 * eligieron probando en un simulador qué catálogo recibe cada idioma del sistema: con `ca` y
 * `ca-ES-valencia` el catalán de España (`ca-ES`) recibía valenciano; con `ca-ES` todo el
 * catalán recibe catalán y solo `ca-ES-valencia`, valenciano. `oc` recibe cualquier occitano.
 */
export const LANGUAGES = /** @type {const} */ ({
  es: "values",
  en: "values-en",
  "ca-ES": "values-ca",
  "ca-ES-valencia": "values-b+ca+Latn+valencia",
  eu: "values-eu",
  gl: "values-gl",
  oc: "values-oc",
});
/** Un marcador de formato, o un `%` suelto. */
const MARKER = /%(?:(\d+\$)?([a-zA-Z@]+)|%)?/g;
/**
 * Marcadores de Android y su equivalente para `String(format:)` con `Int` y `String`.
 * @type {Record<string, string>}
 */
const IOS_MARKERS = { d: "lld", s: "@" };
/** Claves de un catálogo que solo dan estructura: no se nombran al señalar una diferencia. */
const STRUCTURE = new Set([
  "strings",
  "localizations",
  "variations",
  "stringUnit",
  "value",
]);

/**
 * Marcadores de un texto, en orden.
 * @param {string} text
 * @returns {string[]}
 */
export const markers = (text) =>
  [...text.matchAll(MARKER)].flatMap(([marker]) =>
    marker === "%%" ? [] : [marker],
  );

/**
 * El mismo texto con los marcadores de iOS: `%1$s` pasa a `%1$@` y `%1$d` a `%1$lld`.
 * @param {string} text Texto de Android.
 * @param {string} where Archivo y clave, para el error.
 * @throws {Error} Si lleva un marcador sin equivalente decidido o un `%` suelto.
 */
export function iosText(text, where) {
  return text.replace(
    MARKER,
    (
      marker,
      /** @type {string | undefined} */ position,
      /** @type {string | undefined} */ type,
    ) => {
      if (marker === "%%") return marker;
      const converted = type === undefined ? undefined : IOS_MARKERS[type];
      if (converted === undefined)
        throw new Error(`${where}: marcador «${marker}» sin equivalente`);
      return `%${position ?? ""}${converted}`;
    },
  );
}

/** @param {string} value */
const unit = (value) => ({ stringUnit: { state: "translated", value } });

/**
 * @param {Map<string, Language>} languages
 * @param {string} id
 */
function requireLanguage(languages, id) {
  const language = languages.get(id);
  if (language === undefined) throw new Error(`Falta el idioma ${id}`);
  return language;
}

/**
 * Catálogo de Xcode con los textos de la aplicación.
 * @param {Map<string, Language>} languages Por identificador de iOS; incluye el de referencia.
 * @returns {Record<string, unknown>}
 */
export function localizable(languages) {
  const reference = requireLanguage(languages, REFERENCE);
  /** @type {Map<string, Record<string, unknown>>} */
  const localizations = new Map();
  for (const name of reference.resources.keys()) localizations.set(name, {});
  for (const [id, language] of languages) {
    for (const [name, { text }] of textsFor(reference, language)) {
      const where = `${language.file}: «${name}»`;
      const target = localizations.get(name);
      if (target === undefined) continue;
      target[id] =
        typeof text === "string"
          ? unit(iosText(text, where))
          : {
              variations: {
                plural: Object.fromEntries(
                  Object.entries(text).map(([quantity, form]) => [
                    quantity,
                    unit(iosText(form, where)),
                  ]),
                ),
              },
            };
    }
  }
  /** @type {Record<string, unknown>} */
  const strings = {};
  for (const [name, { translatable }] of reference.resources)
    strings[name] = {
      extractionState: "manual",
      localizations: localizations.get(name),
      ...(translatable ? {} : { shouldTranslate: false }),
    };
  return { sourceLanguage: REFERENCE, strings, version: "1.0" };
}

/**
 * Catálogo de Xcode con lo que iOS lee de `Info.plist` en cada idioma: el nombre visible, que es
 * `app_name`, y el motivo del permiso de cámara. Android no pide un motivo, así que se compone
 * con dos textos suyos, sin traducir nada nuevo: `scan_codes` y la segunda frase de `scan_hint`
 * («Las imágenes se analizan aquí y no se guardan»).
 * @param {Map<string, Language>} languages
 * @returns {Record<string, unknown>}
 */
export function infoPlist(languages) {
  const reference = requireLanguage(languages, REFERENCE);
  /** @type {Record<string, unknown>} */
  const names = {};
  /** @type {Record<string, unknown>} */
  const purposes = {};
  for (const [id, language] of languages) {
    const texts = textsFor(reference, language);
    const text = (/** @type {string} */ name) => {
      const found = texts.get(name)?.text;
      if (typeof found !== "string")
        throw new Error(`${language.file}: falta la frase «${name}»`);
      return found;
    };
    const [, ...kept] = text("scan_hint").split(". ");
    if (kept.length !== 1)
      throw new Error(`${language.file}: «scan_hint» ya no tiene dos frases`);
    names[id] = unit(text("app_name"));
    purposes[id] = unit(`${text("scan_codes")}. ${kept.join("")}`);
  }
  return {
    sourceLanguage: REFERENCE,
    strings: {
      CFBundleDisplayName: {
        extractionState: "manual",
        localizations: names,
        shouldTranslate: false,
      },
      NSCameraUsageDescription: {
        extractionState: "manual",
        localizations: purposes,
      },
    },
    version: "1.0",
  };
}

/**
 * Un valor con las claves de sus objetos ordenadas, como las escribe Xcode.
 * @param {unknown} value
 * @returns {unknown}
 */
function sorted(value) {
  if (!isRecord(value)) return value;
  return Object.fromEntries(
    Object.keys(value)
      .sort()
      .map((key) => [key, sorted(value[key])]),
  );
}

/**
 * Texto de un catálogo tal como lo guarda Xcode: claves ordenadas, sangría de dos espacios,
 * ` : ` entre clave y valor y sin salto de línea final. Así abrirlo en Xcode no lo reescribe.
 * @param {unknown} catalog
 */
export const formatCatalog = (catalog) =>
  JSON.stringify(sorted(catalog), null, 2).replace(
    /^(\s*"(?:[^"\\]|\\.)*"):/gm,
    "$1 :",
  );

/**
 * En qué se aparta un catálogo del que se deriva de Android.
 * @param {unknown} expected
 * @param {unknown} actual
 * @param {string[]} [path] Claves recorridas hasta aquí.
 * @returns {string[]} Una línea por diferencia; vacío si son iguales.
 */
export function differences(expected, actual, path = []) {
  const where = path.filter((key) => !STRUCTURE.has(key));
  if (isRecord(expected) && isRecord(actual)) {
    const keys = new Set([...Object.keys(expected), ...Object.keys(actual)]);
    return [...keys].sort().flatMap((key) => {
      // La clave que falta o sobra se nombra aunque solo dé estructura.
      const name = [...where, key].join(" › ");
      if (!(key in actual)) return [`falta ${name}`];
      if (!(key in expected)) return [`sobra ${name}`];
      return differences(expected[key], actual[key], [...path, key]);
    });
  }
  if (expected === actual) return [];
  const name = where.join(" › ");
  if (typeof expected !== "string" || typeof actual !== "string")
    return [`${name}: no tiene la forma esperada`];
  const [wanted, found] = [markers(expected), markers(actual)];
  return wanted.join(" ") === found.join(" ")
    ? [`${name}: el texto es «${actual}» y en Android, «${expected}»`]
    : [
        `${name}: los marcadores son «${found.join(" ")}» y en Android, «${wanted.join(" ")}»`,
      ];
}
