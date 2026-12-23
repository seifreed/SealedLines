import { render, screen } from "@testing-library/react";
import { reportUiError } from "../ipc/report";
import { core as state } from "../test/harness";
import { ErrorBoundary } from "./ErrorBoundary";

const SENTINEL = "Centinela 9137: texto de una conversación";
afterEach(() => {
  vi.restoreAllMocks();
});

function Broken(): never {
  throw new Error(SENTINEL);
}

it("la barrera muestra un aviso fijo y notifica solo el tipo", () => {
  // React escribe el error capturado en la consola de pruebas; la aplicación
  // lo desactiva al crear la raíz.
  vi.spyOn(console, "error").mockImplementation(() => undefined);
  render(
    <ErrorBoundary onError={() => reportUiError("render")}>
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
    <ErrorBoundary onError={() => reportUiError("render")}>
      <p>Contenido</p>
    </ErrorBoundary>,
  );
  expect(screen.getByText("Contenido")).toBeTruthy();
  expect(screen.queryByRole("alert")).toBeNull();
  expect(state.calls).toEqual([]);
});
