import { useState } from "react";
import { useMessages } from "../i18n/I18nProvider";
import { reportUiError } from "../ipc/report";
import { setZoom } from "../ipc/webview";
import type { ShowError } from "./useController";

/** Escalas de la vista: la habitual y la ampliada. */
const ZOOM = { normal: 1, large: 2 } as const;
/** Una escala de la vista, como porcentaje. */
const PERCENT = 100;

/** Ampliación del texto. Si falla, el tamaño anterior se conserva. */
export function useZoom(showError: ShowError) {
  const [largeText, setLargeText] = useState(false);
  const failed = useMessages().errors.zoom;
  const next = largeText ? ZOOM.normal : ZOOM.large;
  async function toggle() {
    try {
      await setZoom(next);
      setLargeText(!largeText);
      showError(null);
    } catch {
      reportUiError("ipc_rejected");
      showError(failed);
    }
  }
  return {
    largeText,
    /** Tamaño al que pasaría el texto, en porcentaje. */
    nextPercent: next * PERCENT,
    toggle: () => void toggle(),
  };
}
