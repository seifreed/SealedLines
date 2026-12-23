import { useLocale, useMessages } from "../i18n/I18nProvider";
import { LOCALES, LOCALE_NAMES, toLocale } from "../i18n/locales";

/**
 * Selector de idioma. Cada opción lleva el nombre del idioma en ese idioma y
 * su código en `lang`, para que un lector de pantalla lo pronuncie bien.
 */
export function LanguageSelect() {
  const { locale, setLocale } = useLocale();
  const t = useMessages().app;
  return (
    <label className="language">
      {t.language}
      <select
        value={locale}
        onChange={(event) => {
          const next = toLocale(event.target.value);
          if (next) setLocale(next);
        }}
      >
        {LOCALES.map((code) => (
          <option key={code} value={code} lang={code}>
            {LOCALE_NAMES[code]}
          </option>
        ))}
      </select>
    </label>
  );
}
