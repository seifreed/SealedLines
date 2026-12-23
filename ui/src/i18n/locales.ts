// Idiomas de la interfaz. Los códigos son etiquetas BCP 47 válidas: sirven tal
// cual para `<html lang>` y para `Intl`.

/** Castellano, inglés, catalán, valenciano, euskera, gallego y aranés. */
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

/** Nombre de cada idioma en ese mismo idioma: así se reconoce sin entender el activo. */
export const LOCALE_NAMES: Record<Locale, string> = {
  es: "Castellano",
  en: "English",
  ca: "Català",
  "ca-valencia": "Valencià",
  eu: "Euskara",
  gl: "Galego",
  "oc-aranes": "Aranés",
};

/** El idioma con ese código, si es uno de los de la interfaz. */
export function toLocale(code: string): Locale | undefined {
  return LOCALES.find((locale) => locale === code);
}

/** Idioma de la interfaz que corresponde a una etiqueta del sistema, si lo hay. */
function matchLocale(tag: string): Locale | undefined {
  const subtags = tag.toLowerCase().split("-");
  const [language = ""] = subtags;
  // «ca-ES-valencia» y «ca-valencia» son valenciano; cualquier occitano, aranés.
  if (language === "ca" && subtags.some((subtag) => subtag === "valencia"))
    return "ca-valencia";
  if (language === "oc") return "oc-aranes";
  return toLocale(language);
}

/**
 * Primer idioma de la interfaz entre los que prefiere la persona, en su orden;
 * si ninguno lo es, el de referencia.
 */
export function detectLocale(preferred: readonly string[]): Locale {
  for (const tag of preferred) {
    const locale = matchLocale(tag);
    if (locale) return locale;
  }
  return DEFAULT_LOCALE;
}
