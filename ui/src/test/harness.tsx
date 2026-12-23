// Núcleo simulado para las pruebas de la interfaz. Sustituye la API de Tauri:
// ninguna prueba habla con un núcleo real ni usa datos que no sean sintéticos.
import { beforeEach, vi } from "vitest";
import { resetReports } from "../ipc/report";
import type { Action, Screen, View } from "../ipc/types";

/** Proyección sintética: pantalla inicial bloqueada salvo lo que se indique. */
export function viewOf(overrides: Partial<View> = {}): View {
  return {
    mode: null,
    locked: true,
    screen: { type: "home" },
    message: "",
    error: null,
    error_code: null,
    ...overrides,
  };
}

/** Proyección con el almacén abierto en la pantalla indicada. */
export function openView(screen: Screen, mode: View["mode"] = "viewer"): View {
  return viewOf({ mode, locked: false, screen });
}

/** Estado del núcleo simulado. Se reinicia antes de cada prueba. */
export const core = {
  /** Proyección que devuelve la siguiente acción. */
  view: null as View | null,
  /** Acciones aceptadas, en orden. */
  actions: [] as Action[],
  /** Todas las llamadas IPC, con su orden y sus argumentos. */
  calls: [] as [string, unknown][],
  /** Si no es `undefined`, `dispatch` se rechaza con este valor. */
  rejection: undefined as unknown,
  /** Fallo de cualquier orden: promesa rechazada o excepción síncrona. */
  fail: null as "reject" | "throw" | null,
  /** Avisos del núcleo a los que la interfaz se ha suscrito. */
  listeners: new Map<string, () => void>(),
  zoom: vi.fn<(scale: number) => Promise<void>>(),
};

/** El puente rechaza con lo que envía el núcleo: un texto, no un `Error`. */
function rejectWith(reason: unknown): Promise<never> {
  return Promise.reject(reason);
}

function invoke(command: string, args: { action: Action }): Promise<unknown> {
  core.calls.push([command, args]);
  if (core.fail === "throw") throw new Error("Fallo ficticio");
  if (core.fail === "reject")
    return Promise.reject(new Error("Fallo ficticio"));
  if (command !== "dispatch") return Promise.resolve(undefined);
  if (core.rejection !== undefined) return rejectWith(core.rejection);
  core.actions.push(args.action);
  return Promise.resolve(core.view);
}

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(invoke) }));
vi.mock("@tauri-apps/api/webview", () => ({
  getCurrentWebview: () => ({ setZoom: core.zoom }),
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn((name: string, callback: () => void) => {
    core.listeners.set(name, callback);
    return Promise.resolve(() => core.listeners.delete(name));
  }),
}));

beforeEach(() => {
  resetReports();
  core.view = viewOf();
  core.actions = [];
  core.calls = [];
  core.rejection = undefined;
  core.fail = null;
  core.listeners.clear();
  core.zoom.mockReset().mockResolvedValue(undefined);
});
