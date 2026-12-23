import { getCurrentWebview } from "@tauri-apps/api/webview";

/** Ampliación nativa de la ventana: 1 es el 100 % y 2 el 200 %. */
export function setZoom(scale: number): Promise<void> {
  return getCurrentWebview().setZoom(scale);
}
