import { useRef, useState } from "react";
import { reportUiError } from "../ipc/report";
import { setZoom } from "../ipc/webview";
import type { ShowError } from "./useController";

/** Escalas de la vista: la habitual y la ampliada. */
const ZOOM = { normal: 1, large: 2 } as const;
/** Una escala de la vista, como porcentaje. */
const PERCENT = 100;

/**
 * Ampliación del texto. Si falla, el tamaño anterior se conserva. Un cambio
 * no se pide mientras otro espera respuesta: dos respuestas cruzadas podrían
 * anunciar un fallo sobre un tamaño que sí cambió.
 */
export function useZoom(showError: ShowError) {
  const [largeText, setLargeText] = useState(false);
  const changing = useRef(false);
  const next = largeText ? ZOOM.normal : ZOOM.large;
  async function toggle() {
    if (changing.current) return;
    changing.current = true;
    try {
      await setZoom(next);
      setLargeText(!largeText);
      showError(null);
    } catch {
      reportUiError("ipc_rejected");
      showError("zoom");
    } finally {
      changing.current = false;
    }
  }
  return {
    largeText,
    /** Tamaño al que pasaría el texto, en porcentaje. */
    nextPercent: next * PERCENT,
    toggle: () => void toggle(),
  };
}
