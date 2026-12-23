import { useState } from "react";
import { reportUiError } from "../ipc/report";
import { setZoom } from "../ipc/webview";

const ZOOM_FAILED = "No se pudo cambiar el tamaño. Vuelve a intentarlo.";

/** Ampliación del texto al 200 %. Si falla, el tamaño anterior se conserva. */
export function useZoom(showError: (message: string) => void) {
  const [largeText, setLargeText] = useState(false);
  async function toggle() {
    try {
      await setZoom(largeText ? 1 : 2);
      setLargeText(!largeText);
    } catch {
      reportUiError("ipc_rejected");
      showError(ZOOM_FAILED);
    }
  }
  return { largeText, toggle: () => void toggle() };
}
