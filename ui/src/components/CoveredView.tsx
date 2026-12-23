import { useMessages } from "../i18n/I18nProvider";
import { ScreenTitle } from "./ScreenTitle";

/** Sustituye todo el contenido mientras la ventana no tiene el foco. */
export function CoveredView({ onUncover }: { onUncover: () => void }) {
  const t = useMessages().covered;
  return (
    <main>
      <ScreenTitle>{t.title}</ScreenTitle>
      <p>{t.body}</p>
      <button onClick={onUncover}>{t.uncover}</button>
    </main>
  );
}
