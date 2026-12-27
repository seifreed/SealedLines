import { fireEvent, screen, waitFor } from "@testing-library/react";
import {
  casesOf,
  emit,
  openView,
  project,
  requested,
  show,
  viewOf,
} from "../test/harness";

const title = () => screen.getByRole("heading", { level: 1 });

it("diálogos: si llega el bloqueo sin cambiar de pantalla, el de coacción se cierra con sus frases y no vuelve", async () => {
  const opened = openView(casesOf({ can_import: true }), "source");
  const { user } = await show(opened);
  await user.click(
    await screen.findByRole("button", { name: "Frase de coacción" }),
  );
  await user.type(
    screen.getByLabelText("Tu frase actual de este almacén"),
    "frase real sintética",
  );
  // Una proyección que el núcleo no emite hoy (al bloquear cambia de pantalla):
  // el diálogo no depende de eso para cerrarse.
  await project({ ...opened, locked: true });
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(document.body.innerHTML).not.toContain("sintética");
  // Cerrado, no escondido: al volver la proyección abierta no reaparece.
  await project(opened);
  expect(screen.queryByRole("dialog")).toBeNull();
  // Y la pantalla vuelve a gestionar su foco, como sin diálogo: si el navegador
  // se lo quita a un control al deshabilitarlo durante su acción, se le devuelve.
  const control = screen.getByRole<HTMLButtonElement>("button", {
    name: "Importar conversación",
  });
  // jsdom no retira el foco de un control deshabilitado: se imita al navegador.
  let blurred = false;
  const observer = new MutationObserver(() => {
    if (!control.closest("fieldset")?.disabled) return;
    control.blur();
    blurred = true;
  });
  observer.observe(document.body, { attributes: true, subtree: true });
  await user.click(control);
  await waitFor(() => expect(requested()).toHaveLength(1));
  observer.disconnect();
  expect(blurred).toBe(true);
  await waitFor(() => expect(document.activeElement).toBe(control));
});

it("diálogos: el desbloqueo sin cambiar de pantalla también cierra el que hubiera", async () => {
  const locked = viewOf({
    mode: "source",
    locked: true,
    screen: { type: "unlock", exists: true },
  });
  const { user } = await show(locked);
  await user.click(
    await screen.findByRole("button", { name: "Borrado de pánico" }),
  );
  expect(screen.getByRole("dialog")).toBeTruthy();
  await project({ ...locked, locked: false });
  expect(screen.queryByRole("dialog")).toBeNull();
});

it("diálogos: mientras hay un panel abierto el foco es suyo; al cerrarse, la pantalla que se descubrió recibe el suyo", async () => {
  const { user } = await show(openView(casesOf()));
  // Con la vista cubierta solo puede abrirse el de pánico, desde la cabecera.
  emit("privacy-cover");
  await user.click(screen.getByRole("button", { name: "Borrado de pánico" }));
  const understood = screen.getByRole("checkbox", {
    name: "Entiendo que se borrará para siempre.",
  });
  understood.focus();
  // La ventana vuelve a tener el foco y la vista se descubre bajo el diálogo.
  fireEvent.focus(window);
  await screen.findByRole("heading", { name: "Tus expedientes" });
  expect(document.activeElement).toBe(understood);
  await user.click(screen.getByRole("button", { name: "Volver sin borrar" }));
  expect(screen.queryByRole("dialog")).toBeNull();
  await waitFor(() => expect(document.activeElement).toBe(title()));
});

it("diálogos: el de pánico se cierra al pedir el borrado, aunque la respuesta deje la misma pantalla", async () => {
  // En el inicio y sin bloqueo: ni la pantalla ni el bloqueo cambian al pedirlo.
  const { user } = await show(viewOf({ locked: false }));
  await user.click(screen.getByRole("button", { name: "Borrado de pánico" }));
  // Antes de pedir nada dice qué destruye, que no se deshace y cómo queda.
  expect(
    Array.from(screen.getByRole("dialog").querySelectorAll("p"), (text) =>
      text.textContent.slice(0, 24),
    ),
  ).toEqual([
    "Vas a destruir los almac",
    "No se puede deshacer y n",
    "Al terminar, la aplicaci",
  ]);
  await user.click(screen.getByRole("checkbox"));
  await user.click(
    screen.getByRole("button", { name: "Borrar los dos almacenes" }),
  );
  await waitFor(() =>
    expect(requested()).toEqual([
      { type: "panic", scope: "all", confirmed: true },
    ]),
  );
  expect(screen.queryByRole("dialog")).toBeNull();
});
