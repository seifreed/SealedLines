import { useMessages } from "../i18n/I18nProvider";
import type { View } from "../ipc/types";
import type { LocalNotes } from "../state/localNotes";
import { useCoreText } from "./coreText";
import { ImportHelp } from "./import/ImportHelp";

/**
 * Avisos sobre la pantalla: el aviso vigente, el fallo y la ayuda que el
 * núcleo pide enseñar con él. Lo que dice la interfaz por su cuenta va antes
 * que lo que dice el núcleo. Nada llega redactado: se escribe aquí, en el
 * idioma activo, y por eso cambia con él.
 */
export function Notices({ view, notes }: { view: View; notes: LocalNotes }) {
  const own = useMessages().errors;
  const core = useCoreText();
  const notice = () => {
    if (notes.locked) return own.locked;
    return view.notice && core.notice(view.notice);
  };
  const error = () => {
    if (notes.error?.kind === "gesture") return own[notes.error.gesture];
    if (notes.error?.rejection) return core.rejection(notes.error.rejection);
    if (notes.error) return own.rejected;
    return view.error && core.refusal(view.error);
  };
  const failed = error();
  return (
    <>
      <div role="status" aria-live="polite" className="notice">
        {notice()}
      </div>
      {failed && (
        <p role="alert" className="error">
          {failed}
        </p>
      )}
      {view.help && (
        <ImportHelp reason={view.help.reason} limits={view.limits} />
      )}
    </>
  );
}
