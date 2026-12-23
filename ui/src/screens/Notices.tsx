import type { View } from "../ipc/types";
import { ImportHelp } from "./import/ImportHelp";

/**
 * Avisos sobre la pantalla: el mensaje del núcleo, el fallo y la ayuda que el
 * núcleo pide enseñar con él.
 */
export function Notices({ view, error }: { view: View; error: string | null }) {
  return (
    <>
      <div role="status" aria-live="polite" className="notice">
        {view.message}
      </div>
      {error && (
        <p role="alert" className="error">
          {error}
        </p>
      )}
      {view.help && <ImportHelp reason={view.help.reason} />}
    </>
  );
}
