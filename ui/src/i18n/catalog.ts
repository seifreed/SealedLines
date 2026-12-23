// Registro de idiomas: los siete tienen catálogo. El compilador exige a cada
// uno la forma de `es` y una prueba, las mismas claves.
import { ca } from "./ca";
import { caValencia } from "./ca-valencia";
import { en } from "./en";
import { es } from "./es";
import { eu } from "./eu";
import { gl } from "./gl";
import type { Locale } from "./locales";
import type { Messages } from "./messages";
import { ocAranes } from "./oc-aranes";

export {
  DEFAULT_LOCALE,
  LOCALES,
  LOCALE_NAMES,
  detectLocale,
  toLocale,
  type Locale,
} from "./locales";
export type { Messages } from "./messages";

/** Catálogo de cada idioma de la interfaz. */
export const CATALOGS: Record<Locale, Messages> = {
  es,
  en,
  ca,
  "ca-valencia": caValencia,
  eu,
  gl,
  "oc-aranes": ocAranes,
};

/** Textos del idioma pedido. */
export function messagesFor(locale: Locale): Messages {
  return CATALOGS[locale];
}

/** Rutas de todas las entradas de un catálogo, con su clase de valor. */
export function entryPaths(node: unknown, prefix = ""): string[] {
  if (typeof node !== "object" || node === null)
    return [`${prefix}:${typeof node}`];
  return Object.entries(node).flatMap(([key, value]) =>
    entryPaths(value, prefix ? `${prefix}.${key}` : key),
  );
}
