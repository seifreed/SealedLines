// Núcleo simulado para las pruebas de la interfaz. Sustituye la API de Tauri:
// ninguna prueba habla con un núcleo real ni usa datos que no sean sintéticos.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { act, render } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import { beforeEach, expect, vi } from "vitest";
import { App } from "../App";
import type { CoreEvent } from "../ipc/events";
import { resetReports } from "../ipc/report";
import type {
  Action,
  CaseView,
  DemoPhase,
  Exposure,
  Line,
  Preview,
  ReviewRow,
  Screen,
  ScreenOf,
  Segment,
  View as ReadView,
  WireView,
} from "../ipc/types";

/**
 * Las pruebas hacen de núcleo: escriben la proyección como viaja, con los
 * campos que la interfaz no lee (`error_code`) a la vista.
 */
export type View = WireView;
export type { Screen, ScreenOf };

/**
 * La misma proyección tal como la tiene la interfaz al recibirla: los datos
 * no cambian, solo el tipo de lo que no lee. Es lo que hace `dispatch` al
 * dar tipo a la respuesta del núcleo; por eso aquí hace falta afirmarlo.
 */
export const received = (view: View): ReadView => view as unknown as ReadView;

/** Proyección sintética: pantalla inicial bloqueada salvo lo que se indique. */
export function viewOf(overrides: Partial<View> = {}): View {
  return {
    mode: null,
    locked: true,
    screen: { type: "home" },
    notice: null,
    error: null,
    error_code: null,
    help: null,
    limits: {
      phrase_min_chars: 15,
      phrase_max_bytes: 512,
      label_max_chars: 64,
      import_max_bytes: 10 * 1024 * 1024,
      import_max_records: 50_000,
      scan_max_pixels: 1_000_000,
    },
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
  /** Lo que tarda el núcleo en responder a `dispatch`; nulo, nada. */
  latency: null as (() => Promise<void>) | null,
  /**
   * Si no es nulo, responde a cada acción en lugar de `view`: la prueba
   * decide qué proyección da el núcleo a cada una y cuándo.
   */
  answer: null as ((action: Action) => Promise<View>) | null,
  /** Si no es `undefined`, `dispatch` se rechaza con este valor. */
  rejection: undefined as unknown,
  /** Fallo de cualquier orden: promesa rechazada o excepción síncrona. */
  fail: null as "reject" | "throw" | null,
  /** Avisos del núcleo a los que la interfaz se ha suscrito. */
  listeners: new Map<string, () => void>(),
  /** Cada alta y cada baja de un aviso, en orden: `+nombre` y `-nombre`. */
  subscriptions: [] as string[],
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
  if (core.answer) return core.answer(args.action);
  const answer = core.view;
  return core.latency
    ? core.latency().then(() => answer)
    : Promise.resolve(answer);
}

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(invoke) }));
vi.mock("@tauri-apps/api/webview", () => ({
  getCurrentWebview: () => ({ setZoom: core.zoom }),
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn((name: string, callback: () => void) => {
    if (core.fail) return Promise.reject(new Error("Fallo ficticio"));
    core.listeners.set(name, callback);
    core.subscriptions.push(`+${name}`);
    // Cada baja retira solo su propia suscripción, como hace Tauri.
    return Promise.resolve(() => {
      core.subscriptions.push(`-${name}`);
      if (core.listeners.get(name) === callback) core.listeners.delete(name);
    });
  }),
}));

beforeEach(() => {
  resetReports();
  core.view = viewOf();
  core.actions = [];
  core.calls = [];
  core.rejection = undefined;
  core.latency = null;
  core.answer = null;
  core.fail = null;
  core.listeners.clear();
  core.subscriptions = [];
  core.zoom.mockReset().mockResolvedValue(undefined);
});

/** Hueco sintético en la posición indicada. */
export const hidden = (position: number): Line => ({
  kind: "private",
  position,
});
/** Texto sin caracteres señalados, como lo entrega el núcleo. */
export const plain = (text: string): Segment[] => (text ? [{ text }] : []);
/** Mensaje visible sintético. */
export const revealed = (
  position: number,
  alias: string,
  text: string,
): Line => ({
  kind: "revealed",
  position,
  alias: plain(alias),
  text: plain(text),
});

/**
 * Expediente sintético con un hueco y sin peticiones ni salidas. Los permisos
 * los decide el núcleo: cada prueba indica los que su caso necesita.
 */
export function caseOf(overrides: Partial<CaseView> = {}): CaseView {
  return {
    receipt_id: "RECIBO_FICTICIO",
    label: null,
    lines: [hidden(1)],
    authorized: [],
    comparison: "pendiente",
    requests: [],
    operations: [],
    new_positions: [],
    can_exchange: true,
    can_share_again: false,
    requestable: [1],
    previous: [],
    recipient: [],
    ...overrides,
  };
}

/**
 * Lista de expedientes sintética: la primera página, vacía y sin otra detrás.
 * Importar es un permiso del núcleo: lo indica la prueba que lo necesita.
 */
export function casesOf(
  overrides: Partial<ScreenOf<"cases">> = {},
): ScreenOf<"cases"> {
  return {
    type: "cases",
    page: 0,
    cases: [],
    has_next: false,
    can_import: false,
    ...overrides,
  };
}

/**
 * Clase de salida que el núcleo dice de una vista con ese propósito: la
 * entrega inicial, la ampliación que se concede o, para una entrada, ninguna.
 */
const OUTPUT_OF = {
  initial: "initial",
  grant: "grant",
  retry: "initial",
  delivery: null,
} as const satisfies Record<Preview["purpose"], Preview["output"]>;

/** Revisión sintética de una salida inicial, sin cuerpos. */
export function previewOf(overrides: Partial<Preview> = {}): Preview {
  const purpose = overrides.purpose ?? "initial";
  return {
    exposure: null,
    id: "ticket",
    purpose,
    output: OUTPUT_OF[purpose],
    receipt_id: "RECIBO_FICTICIO",
    label: "Destino ficticio",
    lines: [],
    cumulative: [],
    authorized: [],
    positions: [2],
    all_visible: false,
    previously_denied: false,
    ...overrides,
  };
}

/** Informe de exposición sintético. */
export function exposureOf(counts: Exposure): Exposure {
  return { ...counts };
}

/** Pantalla sintética del ejemplo ficticio en la etapa indicada. */
export function demoOf(
  phase: DemoPhase,
  overrides: Partial<ScreenOf<"demo">> = {},
): ScreenOf<"demo"> {
  return {
    type: "demo",
    phase,
    lines: [],
    receipt_id: "RECIBO_FICTICIO",
    files: null,
    exposure: exposureOf({
      total: 3,
      shared: 2,
      private: 1,
      private_hundredths: 3333,
    }),
    // Lo que el núcleo señala en cada paso del ejemplo.
    authorized: phase === "requested" ? [3] : [],
    proposed: phase === "delivered" ? [] : [2],
    script: { delivered: 3, requested: 2, withheld: [1] },
    ...overrides,
  };
}

/** Registro sintético de un archivo importado. */
export function rowOf(overrides: Partial<ReviewRow> = {}): ReviewRow {
  return {
    record: 1,
    header: plain("3/4/26, 9:15 - "),
    label: plain("Iris"),
    text: plain("Texto ficticio"),
    barrier: false,
    warnings: [],
    truncated: false,
    lines: [1, 1],
    ...overrides,
  };
}

/** Pantalla de importación sintética con un registro. */
export function importOf(
  overrides: Partial<ScreenOf<"import">> = {},
): ScreenOf<"import"> {
  return {
    type: "import",
    page: 0,
    query: "",
    total: 1,
    profile: "android",
    date_order: "day_month",
    date_by_person: false,
    date_question: null,
    rows: [rowOf()],
    has_next: false,
    bounds: { first: 1, last: overrides.total ?? 1 },
    ...overrides,
  };
}

/** Acciones aceptadas de un tipo, en orden. */
export const sent = (type: Action["type"]): Action[] =>
  core.actions.filter((action) => action.type === type);
/** Acciones que ha pedido la persona: sin el sondeo ni la señal de actividad. */
export const requested = (): Action[] =>
  core.actions.filter(
    (action) => action.type !== "status" && action.type !== "interact",
  );

/** Vueltas de la cola de microtareas que agotan un intercambio simulado. */
const TURNS = 20;

/**
 * Espera a que la interfaz haya pintado lo que el núcleo simulado ya ha
 * respondido. No depende del reloj ni de la velocidad de la máquina: el núcleo
 * simulado responde con promesas ya resueltas, así que basta con vaciar la
 * cola de microtareas dentro de `act`.
 */
export async function settled(): Promise<void> {
  await act(async () => {
    for (let turn = 0; turn < TURNS; turn++) await Promise.resolve();
  });
}

/** La interfaz tiene una acción de la persona en curso y no admite gestos. */
const busy = () => document.querySelector('[aria-busy="true"]') !== null;

/**
 * Espera a que termine la acción en curso, si la hay: resuelve cuando la
 * interfaz deja de anunciarse ocupada. Mira el estado del documento, no el
 * reloj, así que no depende de la velocidad de la máquina.
 */
export function idle(): Promise<void> {
  if (!busy()) return Promise.resolve();
  return new Promise((resolve) => {
    const observer = new MutationObserver(() => {
      if (busy()) return;
      observer.disconnect();
      resolve();
    });
    observer.observe(document, {
      subtree: true,
      attributes: true,
      attributeFilter: ["aria-busy"],
      childList: true,
    });
  });
}

/**
 * Pinta la aplicación sobre la proyección indicada, o sobre la vigente, con un
 * teclado ficticio. Resuelve cuando la pantalla de esa proyección está pintada.
 */
export async function show(view?: View) {
  if (view) core.view = view;
  const rendered = render(<App />);
  await settled();
  return { user: userEvent.setup(), ...rendered };
}

/** El núcleo emite un aviso por su cuenta. */
export function emit(name: CoreEvent): void {
  act(() => core.listeners.get(name)?.());
}

/**
 * El núcleo pasa a otra proyección por su cuenta y avisa a la interfaz, como
 * hace el adaptador con `vault-status`. Resuelve cuando está pintada, sin
 * esperar al sondeo periódico.
 */
export async function project(view: View): Promise<void> {
  core.view = view;
  emit("vault-status");
  await settled();
}

/** El documento real de la aplicación: de él salen el idioma y el título. */
const page = new DOMParser().parseFromString(
  readFileSync(join(import.meta.dirname, "../../index.html"), "utf8"),
  "text/html",
);

/**
 * Comprobación automática de accesibilidad del documento completo, con el
 * idioma y el título de `ui/index.html`: así corren también las reglas de
 * página (idioma, título, orden de los títulos, puntos de referencia) y se
 * exige un único `h1` y un único `main`. jsdom no calcula
 * colores: el contraste se comprueba aparte, con `npm run accessibility`. No
 * admite excepciones: un incumplimiento se corrige en el componente.
 */
export async function expectAccessible(): Promise<void> {
  document.documentElement.lang = page.documentElement.lang;
  document.title = page.title;
  const result = await axe.run(document, {
    rules: { "color-contrast": { enabled: false } },
  });
  expect(result.violations.map((violation) => violation.id)).toEqual([]);
  expect(result.passes.map((rule) => rule.id)).toEqual(
    expect.arrayContaining([
      "html-has-lang",
      "document-title",
      "heading-order",
      "region",
    ]),
  );
  // axe deja sin decidir en jsdom sus dos reglas de «uno por página».
  expect(document.querySelectorAll("h1")).toHaveLength(1);
  expect(document.querySelectorAll("main")).toHaveLength(1);
}
