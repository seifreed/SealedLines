import { act, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";

// Sin desmontar, el trabajo que React deja programado corre cuando ya no hay ventana.
async function start(): Promise<void> {
  const { mounted } = await import("./main");
  unmount = () => act(() => mounted.unmount());
}

let unmount: (() => void) | undefined;

afterEach(() => {
  unmount?.();
  unmount = undefined;
  document.body.replaceChildren();
  vi.resetModules();
});

it("el arranque monta la aplicación en el elemento raíz", async () => {
  const root = document.createElement("div");
  root.id = "root";
  document.body.append(root);
  await start();
  await screen.findByRole("heading", { level: 1 });
  expect(root.childElementCount).toBeGreaterThan(0);
});

it("el arranque falla con un mensaje claro si falta el elemento raíz", async () => {
  await expect(import("./main")).rejects.toThrow(
    "Falta el elemento raíz de la interfaz",
  );
});

it("el arranque elige el idioma del sistema si la interfaz lo tiene", async () => {
  vi.spyOn(navigator, "languages", "get").mockReturnValue(["gl-ES", "es"]);
  const root = document.createElement("div");
  root.id = "root";
  document.body.append(root);
  await start();
  await screen.findByRole("combobox", { name: "Lingua" });
  expect(document.documentElement.lang).toBe("gl");
  vi.restoreAllMocks();
  document.documentElement.lang = "es";
});
