import type { View } from "../ipc/types";
import { importReadFailure } from "../lib/rules";
import { ImportHelp } from "./import/ImportHelp";

/** Avisos sobre la pantalla: el mensaje del núcleo, el fallo y su ayuda. */
export function Notices({ view, error }: { view: View; error: string | null }) {
  const unread = importReadFailure(view.error_code);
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
      {unread && <ImportHelp code={unread} />}
    </>
  );
}
