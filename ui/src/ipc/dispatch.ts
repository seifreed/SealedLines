import { invoke } from "@tauri-apps/api/core";
import type { Rejection } from "./text";
import type { Action, View } from "./types";

/**
 * Única puerta hacia el núcleo: envía una acción y devuelve su proyección.
 * El núcleo decide; la interfaz solo pinta lo que recibe.
 */
export function dispatch(action: Action): Promise<View> {
  return invoke<View>("dispatch", { action });
}

/** Las claves con las que el adaptador rechaza una llamada. */
const REJECTIONS = new Set<string>(
  Object.keys({
    unauthorized_window: true,
    task_failed: true,
    controller_poisoned: true,
    monitor_unavailable: true,
  } satisfies Record<Rejection["key"], true>),
);

const isRejection = (error: object): error is Rejection =>
  "key" in error && typeof error.key === "string" && REJECTIONS.has(error.key);

/**
 * El motivo con el que el adaptador rechazó una llamada, si lo que lanzó
 * `dispatch` es uno de los suyos; nulo ante cualquier otro fallo.
 */
export function rejectionOf(error: unknown): Rejection | null {
  return typeof error === "object" && error !== null && isRejection(error)
    ? error
    : null;
}
