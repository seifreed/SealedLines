import type { View } from "../ipc/types";
import { ImportHelp } from "./import/ImportHelp";

/**
 * Avisos sobre la pantalla: el mensaje vigente, el fallo y la ayuda que el
 * núcleo pide enseñar con él.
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
  return (
    <>
      <div role="status" aria-live="polite" className="notice">
        {message}
      </div>
      {error && (
        <p role="alert" className="error">
          {error}
        </p>
      )}
      {help && <ImportHelp reason={help.reason} limits={limits} />}
    </>
  );
}
