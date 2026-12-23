import { createContext, useContext, type ReactNode } from "react";
import {
  DEFAULT_LOCALE,
  messagesFor,
  type Locale,
  type Messages,
} from "./catalog";

const I18nContext = createContext<Messages>(messagesFor(DEFAULT_LOCALE));

/** Fija el idioma de todo lo que contiene. Sin él rige el de referencia. */
export function I18nProvider({
  locale = DEFAULT_LOCALE,
  children,
}: {
  locale?: Locale;
  children: ReactNode;
}) {
  return <I18nContext value={messagesFor(locale)}>{children}</I18nContext>;
}

/** Textos del idioma activo. */
export function useMessages(): Messages {
  return useContext(I18nContext);
}
