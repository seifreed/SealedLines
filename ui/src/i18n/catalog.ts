// Registro de idiomas: los siete tienen catálogo. El compilador exige a cada
// uno la forma de `es` y una prueba, las mismas claves.
import { ca } from "./ca";
import { caValencia } from "./ca-valencia";
import { en } from "./en";
import { es } from "./es";
import { eu } from "./eu";
import { gl } from "./gl";
import type { Locale } from "./locales";
import type { Catalog, Messages } from "./messages";
import { ocAranes } from "./oc-aranes";
import type { PluralForms } from "./plural";

export {
  DEFAULT_LOCALE,
  LOCALES,
  LOCALE_NAMES,
  detectLocale,
  toLocale,
  type Locale,
} from "./locales";
export type { Catalog, Messages } from "./messages";

/** Catálogo de cada idioma de la interfaz. */
export const CATALOGS: Record<Locale, Catalog> = {
  es,
  en,
  ca,
  "ca-valencia": caValencia,
  eu,
  gl,
  "oc-aranes": ocAranes,
};

/**
 * Textos del idioma pedido, con los huecos de cada uno en su tipo. Los huecos
 * son los de `es`: que cada idioma tenga los mismos lo exige la prueba de
 * paridad, y por eso aquí se pueden afirmar.
 */
export function messagesFor(locale: Locale): Messages {
  return CATALOGS[locale] as Messages;
}

/** Un nodo del catálogo es un conjunto de formas plurales, no un grupo. */
export function isPlural(node: object): node is PluralForms {
  return "other" in node && typeof node.other === "string";
}

/**
 * Rutas de todas las entradas de un catálogo, con su clase: `string` o
 * `plural`. Qué formas plurales escribe cada idioma no cambia la ruta.
 */
export function entryPaths(node: unknown, prefix = ""): string[] {
  if (typeof node !== "object" || node === null)
    return [`${prefix}:${typeof node}`];
  if (isPlural(node)) return [`${prefix}:plural`];
  return Object.entries(node).flatMap(([key, value]) =>
    entryPaths(value, prefix ? `${prefix}.${key}` : key),
  );
}
