// Registro de idiomas. Solo el castellano está traducido; los demás se añaden
// aquí cuando exista su catálogo, y una prueba exige las mismas claves.
import { es } from "./es";

/** Un catálogo con la forma de `es`, sin atarlo a sus textos concretos. */
type Widen<T> = T extends string
  ? string
  : T extends (...args: infer A) => string
    ? (...args: A) => string
    : { readonly [K in keyof T]: Widen<T[K]> };

export type Messages = Widen<typeof es>;

/** Idiomas previstos: castellano, inglés, catalán, valenciano, euskera, gallego y aranés. */
export const LOCALES = [
  "es",
  "en",
  "ca",
  "ca-valencia",
  "eu",
  "gl",
  "oc-aranes",
] as const;
export type Locale = (typeof LOCALES)[number];

export const DEFAULT_LOCALE: Locale = "es";

/** Catálogos disponibles. Un idioma previsto sin catálogo no se puede elegir. */
export const CATALOGS: Partial<Record<Locale, Messages>> = { es };

/** Textos del idioma pedido; si aún no está traducido, los de referencia. */
export function messagesFor(locale: Locale): Messages {
  return CATALOGS[locale] ?? es;
}

/** Rutas de todas las entradas de un catálogo, con su clase de valor. */
export function entryPaths(node: unknown, prefix = ""): string[] {
  if (typeof node !== "object" || node === null)
    return [`${prefix}:${typeof node}`];
  return Object.entries(node).flatMap(([key, value]) =>
    entryPaths(value, prefix ? `${prefix}.${key}` : key),
  );
}
