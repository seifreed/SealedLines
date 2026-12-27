import { afterEach, expect, it, vi } from "vitest";

afterEach(() => {
  document.body.replaceChildren();
  vi.resetModules();
});

it("el arranque falla con un mensaje claro si falta el elemento raíz", async () => {
  await expect(import("./main")).rejects.toThrow(
    "Falta el elemento raíz de la interfaz",
  );
});
