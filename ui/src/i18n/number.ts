import type { Locale } from "./locales";
import { hasIntlData } from "./plural";

/** Bytes de un mebibyte (MiB), la unidad en la que el núcleo da sus límites. */
const BYTES_PER_MEBIBYTE = 1024 * 1024;
/** Centésimas de una unidad. */
const HUNDREDTHS = 100;

/** Separador de millares de cada idioma: el que piden sus normas de estilo. */
const GROUPS: Record<Locale, string> = {
  es: " ",
  en: ",",
  ca: ".",
  "ca-valencia": ".",
  eu: ".",
  gl: " ",
  "oc-aranes": " ",
};

/**
 * Cifras de un idioma para los textos: enteros con los millares separados como
 * pide el idioma, tamaños en mebibytes con un decimal como mucho y centésimas con
 * el signo decimal del idioma.
 */
export function numbersFor(
  locale: Locale,
  native = hasIntlData(Intl.NumberFormat, locale),
) {
  const group = GROUPS[locale];
  // Sin datos del idioma (el aranés en casi todos los motores), `Intl` usaría
  // los del sistema: rigen los del castellano, que comparte la coma decimal.
  const data = native ? locale : "es";
  const integers = new Intl.NumberFormat(data, {
    maximumFractionDigits: 0,
    useGrouping: "always",
  });
  const decimals = new Intl.NumberFormat(data, {
    maximumFractionDigits: 1,
    useGrouping: false,
  });
  const cents = new Intl.NumberFormat(data, {
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
    useGrouping: false,
  });
  return {
    /** «66,67»: un valor dado en centésimas. */
    hundredths: (value: number): string => cents.format(value / HUNDREDTHS),
    /** «50 000»: el separador de millares es el del idioma. */
    integer: (value: number): string =>
      integers
        .formatToParts(value)
        .map((part) => (part.type === "group" ? group : part.value))
        .join(""),
    /** «10»: mebibytes de un tamaño en bytes. */
    mebibytes: (bytes: number): string =>
      decimals.format(bytes / BYTES_PER_MEBIBYTE),
  };
}
