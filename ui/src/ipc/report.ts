import { invoke } from "@tauri-apps/api/core";

/** Lista cerrada que acepta el núcleo. No existe forma de enviar texto libre. */
export type UiErrorKind =
  "render" | "unhandled_error" | "unhandled_rejection" | "ipc_rejected";

const LIMIT = 3;
const WINDOW_MS = 60_000;
// Solo en memoria: nada de esto se guarda entre sesiones.
const sent = new Map<UiErrorKind, number[]>();

/**
 * Anota en el registro local que la interfaz ha fallado, solo con el tipo.
 * El mensaje y la traza del error se descartan a propósito: pueden contener
 * texto de la conversación. Nunca lanza ni rechaza.
 */
export function reportUiError(kind: UiErrorKind): void {
  try {
    const now = Date.now();
    const recent = (sent.get(kind) ?? []).filter((at) => now - at < WINDOW_MS);
    sent.set(kind, recent);
    if (recent.length >= LIMIT) return;
    recent.push(now);
    void invoke("report_ui_error", { kind }).catch(() => undefined);
  } catch {
    // Avisar de un fallo no puede provocar otro.
  }
}

/** Fallos que escapan de React. No se lee `message` ni `reason`. */
export function installGlobalReporting(target: Window = window): void {
  // `Window.onerror` must return true to suppress the browser's default console output.
  target.onerror = () => {
    reportUiError("unhandled_error");
    return true;
  };
  target.addEventListener("unhandledrejection", (event) => {
    event.preventDefault();
    reportUiError("unhandled_rejection");
  });
}

/** Vacía el límite de envíos. Solo para pruebas. */
export function resetReports(): void {
  sent.clear();
}
