import { useMessages } from "../i18n/I18nProvider";

export function AppFooter() {
  const t = useMessages().footer;
  return (
    <footer>
      <details>
        <summary>{t.summary}</summary>
        <p>{t.scope}</p>
        <p>{t.limits}</p>
      </details>
      <span>{t.status}</span>
    </footer>
  );
}
