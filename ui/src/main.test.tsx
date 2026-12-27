// El arranque: monta la aplicación en `#root` y deja que de un fallo solo
// salga su tipo, nunca su texto.
import { act, cleanup, screen } from "@testing-library/react";
import { core as state, settled } from "./test/harness";

const SENTINEL = "Centinela 4471: texto de una conversación";

async function start() {
  const root = document.createElement("div");
  root.id = "root";
  document.body.append(root);
  vi.resetModules();
  await act(async () => {
    await import("./main");
  });
  await settled();
  return root;
}

const reports = () =>
  state.calls.filter(([command]) => command === "report_ui_error");

afterEach(() => {
  cleanup();
  document.getElementById("root")?.remove();
  vi.restoreAllMocks();
});

it("arranque: pinta la aplicación en el idioma del sistema y no notifica nada", async () => {
  vi.spyOn(navigator, "languages", "get").mockReturnValue(["gl-ES", "en"]);
  const root = await start();
  expect(root.querySelector("h1")).not.toBeNull();
  screen.getByRole("combobox", { name: "Lingua" });
  expect(document.documentElement.lang).toBe("gl");
  expect(reports()).toEqual([]);
});

it("arranque: un fallo al pintar una pantalla deja el aviso fijo, se notifica como «render» y no se escribe en la consola", async () => {
  vi.spyOn(navigator, "languages", "get").mockReturnValue(["es"]);
  const logged = vi.spyOn(console, "error").mockImplementation(() => undefined);
  // Una proyección que ninguna pantalla sabe pintar, con texto dentro.
  state.view = {
    ...state.view,
    screen: { type: SENTINEL },
  } as unknown as typeof state.view;
  await start();
  expect((await screen.findByRole("alert")).textContent).toContain(
    "La pantalla ha dejado de funcionar.",
  );
  expect(reports()).toEqual([["report_ui_error", { kind: "render" }]]);
  expect(logged).not.toHaveBeenCalled();
  expect(document.body.innerHTML).not.toContain("Centinela");
});
