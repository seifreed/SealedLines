/** Formas de un texto según la cantidad; `other` cubre las que falten. */
export type PluralForms = Partial<Record<Intl.LDMLPluralRule, string>> & {
  other: string;
};

/** Selector de plurales de un idioma: elige la forma que pide su gramática. */
export function pluralFor(locale: string) {
  const rules = new Intl.PluralRules(locale);
  return (count: number, forms: PluralForms): string =>
    forms[rules.select(count)] ?? forms.other;
}
