import { useState } from "react";
import { useMessages } from "../i18n/I18nProvider";
import { reportUiError } from "../ipc/report";
import { setZoom } from "../ipc/webview";

/** Ampliación del texto al 200 %. Si falla, el tamaño anterior se conserva. */
export function useZoom(showError: (message: string) => void) {
  const [largeText, setLargeText] = useState(false);
  const failed = useMessages().errors.zoom;
  async function toggle() {
    try {
      await setZoom(largeText ? 1 : 2);
      setLargeText(!largeText);
    } catch {
      reportUiError("ipc_rejected");
      showError(failed);
    }
  }
  return { largeText, toggle: () => void toggle() };
}
