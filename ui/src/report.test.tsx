import { fireEvent, render, screen } from "@testing-library/react";
import { ErrorBoundary } from "./ErrorBoundary";
import { installGlobalReporting, reportUiError, resetReports } from "./report";

const SENTINEL = "Centinela 9137: texto de una conversación";
const state = vi.hoisted(() => ({
  calls: [] as [string, unknown][],
  fail: null as "reject" | "throw" | null,
}));
vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn((command: string, args: unknown) => {
    state.calls.push([command, args]);
    if (state.fail === "throw") throw new Error("Fallo ficticio");
    return state.fail === "reject"
      ? Promise.reject(new Error("Fallo ficticio"))
      : Promise.resolve(undefined);
  }),
}));
beforeEach(() => {
  resetReports();
  state.calls = [];
  state.fail = null;
});
afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

function Broken(): never {
  throw new Error(SENTINEL);
}

it("la barrera muestra un aviso fijo y notifica solo el tipo", () => {
  // React escribe el error capturado en la consola de pruebas; la aplicación
  // lo desactiva al crear la raíz.
  vi.spyOn(console, "error").mockImplementation(() => {});
  render(
    <ErrorBoundary>
      <Broken />
    </ErrorBoundary>,
  );
  expect(screen.getByRole("alert").textContent).toContain(
    "La pantalla ha dejado de funcionar.",
  );
  expect(screen.getByRole("button", { name: "Recargar" })).toBeTruthy();
  expect(state.calls).toEqual([["report_ui_error", { kind: "render" }]]);
  expect(document.body.textContent).not.toContain("Centinela");
  expect(document.body.innerHTML).not.toContain("Centinela");
  expect(JSON.stringify(state.calls)).not.toContain("Centinela");
});
it("la barrera no altera una interfaz que funciona", () => {
  render(
    <ErrorBoundary>
      <p>Contenido</p>
    </ErrorBoundary>,
  );
  expect(screen.getByText("Contenido")).toBeTruthy();
  expect(screen.queryByRole("alert")).toBeNull();
  expect(state.calls).toEqual([]);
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
it("notificar nunca lanza ni deja rechazos sin atender", async () => {
  const unhandled = vi.fn();
  process.on("unhandledRejection", unhandled);
  try {
    state.fail = "reject";
    expect(() => reportUiError("unhandled_error")).not.toThrow();
    state.fail = "throw";
    expect(() => reportUiError("unhandled_rejection")).not.toThrow();
    await new Promise((resolve) => setTimeout(resolve, 20));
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
  const target = document.createElement("div");
  installGlobalReporting(target as unknown as Window);
  const failure = new Event("error");
  Object.assign(failure, { message: SENTINEL, error: new Error(SENTINEL) });
  fireEvent(target, failure);
  const rejection = new Event("unhandledrejection");
  Object.assign(rejection, { reason: new Error(SENTINEL) });
  fireEvent(target, rejection);
  expect(state.calls).toEqual([
    ["report_ui_error", { kind: "unhandled_error" }],
    ["report_ui_error", { kind: "unhandled_rejection" }],
  ]);
  expect(JSON.stringify(state.calls)).not.toContain("Centinela");
});
