import { listen } from "@tauri-apps/api/event";
import { reportUiError } from "./report";

/** Avisos que el núcleo emite sin que la interfaz los pida. */
export type CoreEvent =
  "privacy-lock" | "privacy-cover" | "privacy-focus" | "vault-status";

/**
 * Escucha un aviso del núcleo y devuelve cómo dejar de escucharlo. Un fallo al
 * suscribirse solo se anota con su tipo; cancelar nunca lanza.
 */
export function subscribe(name: CoreEvent, handler: () => void): () => void {
  const subscription = listen(name, handler);
  subscription.catch(() => {
    reportUiError("ipc_rejected");
  });
  return () => {
    void subscription.then(
      (stop) => {
        stop();
      },
      () => undefined,
    );
  };
}
