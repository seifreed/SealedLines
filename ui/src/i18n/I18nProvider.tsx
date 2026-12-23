import {
  createContext,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from "react";
import { messagesFor } from "./catalog";
import { coreTextFor, type CoreText } from "./core";
import { formatFor, type Format } from "./format";
import { DEFAULT_LOCALE, type Locale } from "./locales";
import type { Messages } from "./messages";

interface I18n {
  locale: Locale;
  messages: Messages;
  core: CoreText;
  format: Format;
  setLocale: (locale: Locale) => void;
}

function i18nOf(locale: Locale, setLocale: I18n["setLocale"]): I18n {
  const messages = messagesFor(locale);
  return {
    locale,
    messages,
    core: coreTextFor(messages),
    format: formatFor(locale),
    setLocale,
  };
}

const I18nContext = createContext<I18n>(
  i18nOf(DEFAULT_LOCALE, () => undefined),
);

/**
 * Fija el idioma de todo lo que contiene: `locale` hasta que la persona elija
 * otro. La elección vive en memoria y dura lo que la sesión; no se guarda. El
 * idioma activo se anota en `<html lang>` para los lectores de pantalla.
 */
export function I18nProvider({
  locale = DEFAULT_LOCALE,
  children,
}: {
  locale?: Locale;
  children: ReactNode;
}) {
  const [chosen, setChosen] = useState<Locale | null>(null);
  const active = chosen ?? locale;
  const value = useMemo(() => i18nOf(active, setChosen), [active]);
  useEffect(() => {
    document.documentElement.lang = active;
  }, [active]);
  return <I18nContext value={value}>{children}</I18nContext>;
}

/** Textos del idioma activo. */
export function useMessages(): Messages {
  return useContext(I18nContext).messages;
}

/** Idioma activo y cómo cambiarlo. */
export function useLocale(): Pick<I18n, "locale" | "setLocale"> {
  return useContext(I18nContext);
}

/** Traductor de los textos que escribe el núcleo al idioma activo. */
export function useCoreText(): CoreText {
  return useContext(I18nContext).core;
}

/** Composición de textos en el idioma activo: huecos, plurales, listas y cifras. */
export function useFormat(): Format {
  return useContext(I18nContext).format;
}
