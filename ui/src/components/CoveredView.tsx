import { useMessages } from "../i18n/I18nProvider";

/** Sustituye todo el contenido mientras la ventana no tiene el foco. */
export function CoveredView({ onUncover }: { onUncover: () => void }) {
  const t = useMessages().covered;
  return (
    <main>
      <h1>{t.title}</h1>
      <p>{t.body}</p>
      <button onClick={onUncover}>{t.uncover}</button>
    </main>
  );
}
