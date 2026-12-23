import { useCoreText } from "../i18n/I18nProvider";
import type { View } from "../ipc/types";
import { ImportHelp } from "./import/ImportHelp";

/**
 * Avisos sobre la pantalla: el mensaje vigente, el fallo y la ayuda que el
 * núcleo pide enseñar con él. Los textos del núcleo se dan en el idioma activo.
 */
export function Notices({
  message,
  error,
  help,
  limits,
}: {
  message: string;
  error: string | null;
  help: View["help"];
  limits: View["limits"];
}) {
  const core = useCoreText();
  return (
    <>
      <div role="status" aria-live="polite" className="notice">
        {core(message)}
      </div>
      {error && (
        <p role="alert" className="error">
          {core(error)}
        </p>
      )}
      {help && <ImportHelp reason={help.reason} limits={limits} />}
    </>
  );
}
