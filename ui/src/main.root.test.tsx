import { afterEach, expect, it, vi } from "vitest";
import { core } from "./test/harness";

afterEach(() => {
  document.body.replaceChildren();
  vi.resetModules();
});

it("el arranque falla con un mensaje claro si falta el elemento raíz", async () => {
  await expect(import("./main")).rejects.toThrow(
    "Falta el elemento raíz de la interfaz",
  );
});

it("el arranque registra un error no capturado solo por su tipo", async () => {
  const sentinel = "Centinela 4471: texto de una conversación";
  let onUncaughtError: ((error: unknown, info: unknown) => void) | undefined;
  vi.doMock("react-dom/client", () => ({
    createRoot: (
      _container: Element,
      options: {
        onUncaughtError: (error: unknown, info: unknown) => void;
      },
    ) => {
      onUncaughtError = options.onUncaughtError;
      return { render: vi.fn() };
    },
  }));
  const root = document.createElement("div");
  root.id = "root";
  document.body.append(root);
  await import("./main");
  onUncaughtError?.(new Error(sentinel), {});
  expect(
    core.calls.filter(([command]) => command === "report_ui_error"),
  ).toEqual([["report_ui_error", { kind: "unhandled_error" }]]);
  expect(document.body.textContent).not.toContain(sentinel);
});
