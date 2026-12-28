export type Locale =
  "es" | "en" | "ca" | "ca-valencia" | "eu" | "gl" | "oc-aranes";

export const LOCALES: readonly Locale[];
export const DEFAULT_LOCALE: Locale;
export const LOCALE_NAMES: Readonly<Record<Locale, string>>;
export function toLocale(code: string): Locale | undefined;
export function detectLocale(preferred: readonly string[]): Locale;
export function fill<H extends string, V extends string | number>(
  template: string,
  values: Readonly<Record<H, V>>,
): string;
