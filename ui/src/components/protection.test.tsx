import { fireEvent, screen, waitFor } from "@testing-library/react";
import type { View } from "../ipc/types";
import {
  expectAccessible,
  requested as sent,
  show,
  viewOf,
} from "../test/harness";

/** Pinta la aplicación sobre una proyección sintética y da su teclado. */
async function open(view: Partial<View>) {
  return (await show(viewOf(view))).user;
}
it("pánico: desde el bloqueo exige confirmar y se maneja con teclado", async () => {
  const user = await open({
    mode: "source",
    screen: { type: "unlock", exists: true },
  });
  const opener = await screen.findByRole("button", {
    name: "Borrado de pánico",
  });
  opener.focus();
  await user.keyboard("{Enter}");
  const dialog = screen.getByRole("dialog", { name: "Borrado de pánico" });
  expect(dialog.textContent).toContain("No se puede deshacer");
  expect(dialog.textContent).toContain("no forense");
  const current = screen.getByRole("button", {
    name: "Borrar solo «Preparar una entrega»",
  });
  const all = screen.getByRole("button", { name: "Borrar los dos almacenes" });
  expect(current).toHaveProperty("disabled", true);
  expect(all).toHaveProperty("disabled", true);
  await expectAccessible();

  // Escape cancela sin enviar nada y devuelve el foco.
  fireEvent(dialog, new Event("cancel", { cancelable: true }));
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(document.activeElement).toBe(opener);
  expect(sent()).toEqual([]);

  await user.keyboard("{Enter}");
  screen
    .getByRole("checkbox", {
      name: "Entiendo que se borrará para siempre.",
    })
    .focus();
  await user.keyboard(" ");
  screen
    .getByRole("button", { name: "Borrar solo «Preparar una entrega»" })
    .focus();
  await user.keyboard("{Enter}");
  await waitFor(() =>
    expect(sent()).toEqual([
      { type: "panic", scope: "current", confirmed: true },
    ]),
  );
  expect(screen.queryByRole("dialog")).toBeNull();
});
it("pánico: sin modo elegido solo ofrece borrar los dos almacenes", async () => {
  const user = await open({});
  await user.click(
    await screen.findByRole("button", { name: "Borrado de pánico" }),
  );
  expect(screen.queryByRole("button", { name: /Borrar solo/ })).toBeNull();
  await user.click(screen.getByRole("button", { name: "Volver sin borrar" }));
  expect(screen.queryByRole("dialog")).toBeNull();
  await user.click(screen.getByRole("button", { name: "Borrado de pánico" }));
  await user.click(screen.getByRole("checkbox"));
  await user.click(
    screen.getByRole("button", { name: "Borrar los dos almacenes" }),
  );
  await waitFor(() =>
    expect(sent()).toEqual([{ type: "panic", scope: "all", confirmed: true }]),
  );
});
it("coacción: solo con el almacén abierto, explica las consecuencias y no retiene las frases", async () => {
  const user = await open({
    mode: "viewer",
    locked: false,
    screen: { type: "cases", page: 0, cases: [], has_next: false },
  });
  await user.click(
    await screen.findByRole("button", { name: "Frase de coacción" }),
  );
  const dialog = screen.getByRole("dialog", { name: "Frase de coacción" });
  expect(dialog.textContent).toContain("No hay aviso ni marcha atrás");
  expect(dialog.textContent).toContain("ya copió el almacén");
  await expectAccessible();
  await user.type(
    screen.getByLabelText("Tu frase actual de este almacén"),
    "frase real sintética",
  );
  await user.type(
    screen.getByLabelText("Frase de coacción (distinta de la tuya)"),
    "frase de coacción sintética",
  );
  await user.type(
    screen.getByLabelText("Repite la frase de coacción"),
    "frase de coacción sintética{Enter}",
  );
  await waitFor(() =>
    expect(sent()).toEqual([
      {
        type: "set_duress",
        current: "frase real sintética",
        phrase: "frase de coacción sintética",
        confirmation: "frase de coacción sintética",
      },
    ]),
  );
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(document.body.innerHTML).not.toContain("sintética");

  // Al reabrir, los campos están vacíos; quitarla no pide nada más.
  await user.click(screen.getByRole("button", { name: "Frase de coacción" }));
  expect(
    screen.getByLabelText("Tu frase actual de este almacén"),
  ).toHaveProperty("value", "");
  await user.click(
    screen.getByRole("button", { name: "Quitar la frase de coacción" }),
  );
  await waitFor(() => expect(sent()).toContainEqual({ type: "clear_duress" }));
});
it("coacción: la pantalla de desbloqueo no la ofrece", async () => {
  await open({ mode: "source", screen: { type: "unlock", exists: true } });
  await screen.findByRole("button", { name: "Desbloquear" });
  expect(
    screen.queryByRole("button", { name: "Frase de coacción" }),
  ).toBeNull();
});
