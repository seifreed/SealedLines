import { act, screen } from "@testing-library/react";
import type * as ReactDomClient from "react-dom/client";
import type { Root } from "react-dom/client";
import { afterEach, expect, it, vi } from "vitest";

// Las raíces que monta el arranque. El módulo no las publica: se recogen al
// crearlas, y lo demás de `react-dom/client` es lo de verdad.
const roots = vi.hoisted((): Root[] => []);

vi.mock("react-dom/client", async (original) => {
  const real = await original<typeof ReactDomClient>();
  return {
    ...real,
    createRoot: (...given: Parameters<typeof real.createRoot>): Root => {
      const root = real.createRoot(...given);
      roots.push(root);
      return root;
    },
  };
});

afterEach(() => {
  // Sin desmontar, el trabajo que React deja programado corre cuando ya no hay ventana.
  for (const root of roots.splice(0)) {
    act(() => {
      root.unmount();
    });
  }
  vi.restoreAllMocks();
  document.documentElement.lang = "es";
  document.body.replaceChildren();
  vi.resetModules();
});

function addRoot(): HTMLElement {
  const root = document.createElement("div");
  root.id = "root";
  document.body.append(root);
  return root;
}

/**
 * Carga el módulo de arranque y espera a que React haya pintado y ejecutado
 * sus efectos. Sin esto el arranque pinta por su cuenta, fuera de la prueba:
 * el idioma de `<html>` se anota en un efecto posterior al pintado, y que ya
 * estuviera puesto al mirarlo dependía de la carga de la máquina.
 */
const start = () => act(() => import("./main"));

it("el arranque monta la aplicación en el elemento raíz", async () => {
  const root = addRoot();
  await start();
  screen.getByRole("heading", { level: 1 });
  expect(root.childElementCount).toBeGreaterThan(0);
  expect(roots).toHaveLength(1);
});

it("el arranque falla con un mensaje claro si falta el elemento raíz", async () => {
  vi.resetModules();
  await expect(import("./main")).rejects.toThrow(
    "Falta el elemento raíz de la interfaz",
  );
  expect(roots).toHaveLength(0);
});

it("el arranque elige el idioma del sistema si la interfaz lo tiene", async () => {
  vi.spyOn(navigator, "languages", "get").mockReturnValue(["gl-ES", "es"]);
  addRoot();
  await start();
  screen.getByRole("combobox", { name: "Lingua" });
  expect(document.documentElement.lang).toBe("gl");
});
