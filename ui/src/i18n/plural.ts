import type { Locale } from "./locales";

/** Formas de un texto según la cantidad; `other` cubre las que falten. */
export type PluralForms = Partial<Record<Intl.LDMLPluralRule, string>> & {
  other: string;
};

/**
 * `Intl` trae datos de ese idioma. Sin ellos no avisa: aplica en silencio las
 * reglas del idioma del sistema, que pueden ser otras.
 */
export function hasIntlData(
  api: { supportedLocalesOf: (locale: string) => string[] },
  locale: Locale,
): boolean {
  return api.supportedLocalesOf(locale).length > 0;
}

/**
 * Selector de plurales de un idioma: elige la forma que pide su gramática.
 * Sin datos de `Intl` (el aranés en casi todos los motores) rige la regla que
 * comparten los siete idiomas de la interfaz: singular solo para el uno.
 */
export function pluralFor(
  locale: Locale,
  native = hasIntlData(Intl.PluralRules, locale),
) {
  if (!native)
    return (count: number, forms: PluralForms): string =>
      (count === 1 ? forms.one : undefined) ?? forms.other;
  const rules = new Intl.PluralRules(locale);
  return (count: number, forms: PluralForms): string =>
    forms[rules.select(count)] ?? forms.other;
}
