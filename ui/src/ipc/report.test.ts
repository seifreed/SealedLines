import { core as state } from "../test/harness";
import { installGlobalReporting, reportUiError } from "./report";

const SENTINEL = "Centinela 9137: texto de una conversación";
afterEach(() => {
  vi.useRealTimers();
});

it("el límite admite tres avisos por tipo y minuto", () => {
  vi.useFakeTimers();
  for (let i = 0; i < 10; i++) reportUiError("ipc_rejected");
  expect(state.calls).toHaveLength(3);
  reportUiError("render");
  expect(state.calls).toHaveLength(4);
  vi.advanceTimersByTime(59_000);
  reportUiError("ipc_rejected");
  expect(state.calls).toHaveLength(4);
  vi.advanceTimersByTime(1_001);
  for (let i = 0; i < 10; i++) reportUiError("ipc_rejected");
  expect(state.calls).toHaveLength(7);
  expect(
    state.calls.every(
      ([command, args]) =>
        command === "report_ui_error" &&
        Object.keys(args as object).join() === "kind",
    ),
  ).toBe(true);
});

it("el límite cuenta el minuto exacto: a los 59 999 ms sigue cerrado y a los 60 000 se abre", () => {
  vi.useFakeTimers();
  for (let i = 0; i < 3; i++) reportUiError("render");
  vi.advanceTimersByTime(59_999);
  reportUiError("render");
  expect(state.calls).toHaveLength(3);
  vi.advanceTimersByTime(1);
  reportUiError("render");
  expect(state.calls).toHaveLength(4);
});

it("un aviso que no llega a salir también cuenta para el límite", () => {
  state.fail = "throw";
  for (let i = 0; i < 5; i++) reportUiError("render");
  expect(state.calls).toHaveLength(3);
});

it("notificar nunca lanza ni deja rechazos sin atender", async () => {
  const unhandled = vi.fn();
  process.on("unhandledRejection", unhandled);
  try {
    state.fail = "reject";
    expect(() => {
      reportUiError("unhandled_error");
    }).not.toThrow();
    state.fail = "throw";
    expect(() => {
      reportUiError("unhandled_rejection");
    }).not.toThrow();
    // Una vuelta del bucle de eventos: Node ya habría avisado del rechazo.
    await new Promise((resolve) => setImmediate(resolve));
    expect(unhandled).not.toHaveBeenCalled();
    // El aviso fallido no genera otro aviso.
    expect(state.calls).toEqual([
      ["report_ui_error", { kind: "unhandled_error" }],
      ["report_ui_error", { kind: "unhandled_rejection" }],
    ]);
  } finally {
    process.off("unhandledRejection", unhandled);
  }
});

it("los fallos globales se notifican sin su contenido", () => {
  const listeners = new Map<string, EventListener>();
  const target = {
    onerror: null,
    addEventListener: (type: string, listener: EventListener) =>
      listeners.set(type, listener),
  } as unknown as Window;
  installGlobalReporting(target);
  expect(
    target.onerror?.(SENTINEL, "privado.js", 7, 9, new Error(SENTINEL)),
  ).toBe(true);
  const rejection = new Event("unhandledrejection", { cancelable: true });
  Object.assign(rejection, { reason: new Error(SENTINEL) });
  listeners.get("unhandledrejection")?.(rejection);
  expect(rejection.defaultPrevented).toBe(true);
  expect(state.calls).toEqual([
    ["report_ui_error", { kind: "unhandled_error" }],
    ["report_ui_error", { kind: "unhandled_rejection" }],
  ]);
});
