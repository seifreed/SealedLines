import type { Locale } from "./locales";
import { hasIntlData } from "./plural";

/** Conjunción y coma previa de cada idioma, para cuando `Intl` no trae sus datos. */
const CONJUNCTIONS: Record<Locale, { word: string; comma: boolean }> = {
  es: { word: "y", comma: false },
  en: { word: "and", comma: true },
  ca: { word: "i", comma: false },
  "ca-valencia": { word: "i", comma: false },
  eu: { word: "eta", comma: false },
  gl: { word: "e", comma: false },
  "oc-aranes": { word: "e", comma: false },
};

/** Enumeración escrita a mano: «02», «02 e 03», «02, 03 e 04». */
function plainList(locale: Locale) {
  const { word, comma } = CONJUNCTIONS[locale];
  return (items: readonly string[]): string => {
    const last = items.at(-1) ?? "";
    const head = items.slice(0, -1);
    if (head.length === 0) return last;
    const separator = comma && head.length > 1 ? "," : "";
    return `${head.join(", ")}${separator} ${word} ${last}`;
  };
}

/**
 * Enumeración de un idioma: «02», «02 y 03», «02, 03 y 04». Sin datos de
 * `Intl` (el aranés en casi todos los motores) se compone con su conjunción.
 */
export function listFor(
  locale: Locale,
  native = hasIntlData(Intl.ListFormat, locale),
) {
  if (!native) return plainList(locale);
  const format = new Intl.ListFormat(locale, {
    style: "long",
    type: "conjunction",
  });
  return (items: readonly string[]): string => format.format(items);
}
