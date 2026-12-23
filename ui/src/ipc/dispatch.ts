import { invoke } from "@tauri-apps/api/core";
import type { Action, View } from "./types";

/**
 * Única puerta hacia el núcleo: envía una acción y devuelve su proyección.
 * El núcleo decide; la interfaz solo pinta lo que recibe.
 */
export function dispatch(action: Action): Promise<View> {
  return invoke<View>("dispatch", { action });
}
