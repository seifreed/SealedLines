import { fireEvent, screen, waitFor } from "@testing-library/react";
import {
  casesOf,
  caseOf,
  core,
  emit,
  hidden,
  importOf,
  openView,
  project,
  requested,
  revealed,
  rowOf,
  settled,
  show,
} from "../test/harness";
import { heldCore } from "../test/held";

const cases = openView(casesOf({ can_import: true }), "source");
const range = openView(
  { type: "range", lines: [revealed(1, "A", "Texto ficticio")], warnings: [] },
  "source",
);
const title = () => screen.getByRole("heading", { level: 1 });

it("foco: al cambiar de pantalla va al título de la pantalla nueva, que no entra en el tabulador", async () => {
  const { user } = await show(cases);
  // La primera proyección del núcleo ya es una pantalla nueva.
  expect(document.activeElement).toBe(title());
  core.view = range;
  await user.click(
    screen.getByRole("button", { name: "Importar conversación" }),
  );
  await waitFor(() => expect(document.activeElement).toBe(title()));
  expect(title().textContent).toBe("Confirma la interpretación");
  expect(title().tabIndex).toBe(-1);
  // El titular de una pantalla no lleva el aspecto de un título menor.
  expect(title().hasAttribute("class")).toBe(false);
  // También cuando el cambio lo trae el núcleo por su cuenta.
  await project(cases);
  expect(title().textContent).toBe("Tus expedientes");
  expect(document.activeElement).toBe(title());
});

it("foco: una actualización de la misma pantalla no lo mueve", async () => {
  const { user } = await show(range);
  const [first] = screen.getAllByRole("checkbox");
  if (!first) throw new Error("Faltan las comprobaciones");
  await user.click(first);
  expect(document.activeElement).toBe(first);
  await project({ ...range, notice: { key: "vault_open" } });
  const notice = await screen.findByText(
    "Almacén abierto. La frase no tiene recuperación remota",
  );
  // El aviso se anuncia sin interrumpir ni quitar el foco.
  expect(notice.getAttribute("role")).toBe("status");
  expect(notice.getAttribute("aria-live")).toBe("polite");
  expect(document.activeElement).toBe(first);
  // Una acción que deja la misma pantalla tampoco: el control la conserva.
  const change = screen.getByRole("button", { name: "Cambiar tramo" });
  await user.click(change);
  await waitFor(() => expect(requested()).toHaveLength(1));
  expect(document.activeElement).toBe(change);
});

it("foco: si el control que lo tenía desaparece con la respuesta, va al título", async () => {
  const review = (barrier: boolean) =>
    openView(importOf({ rows: [rowOf({ barrier })] }), "source");
  const { user } = await show(review(false));
  core.view = review(true);
  await user.click(
    screen.getByRole("button", { name: "Marcar como evento o adjunto" }),
  );
  await waitFor(() =>
    expect(
      screen.queryByRole("button", { name: "Marcar como evento o adjunto" }),
    ).toBeNull(),
  );
  await waitFor(() => expect(document.activeElement).toBe(title()));
});

it("foco: si el navegador se lo quita al control al deshabilitarlo, se le devuelve", async () => {
  const { user } = await show(range);
  const change = screen.getByRole<HTMLButtonElement>("button", {
    name: "Cambiar tramo",
  });
  // jsdom no retira el foco de un control deshabilitado: se imita al navegador.
  let blurred = false;
  const observer = new MutationObserver(() => {
    if (!change.closest("fieldset")?.disabled) return;
    change.blur();
    blurred = true;
  });
  observer.observe(document.body, { attributes: true, subtree: true });
  await user.click(change);
  await waitFor(() => expect(requested()).toHaveLength(1));
  observer.disconnect();
  expect(blurred).toBe(true);
  await waitFor(() => expect(document.activeElement).toBe(change));
});

it("foco: con un diálogo abierto no se le quita; al cerrarse va al título nuevo", async () => {
  const viewer = openView({
    type: "case",
    case: caseOf({ lines: [hidden(1)] }),
  });
  const { user } = await show(viewer);
  await user.click(screen.getByRole("button", { name: "Borrado de pánico" }));
  const dialog = screen.getByRole("dialog", { name: "Borrado de pánico" });
  const understood = screen.getByRole("checkbox", {
    name: "Entiendo que se borrará para siempre.",
  });
  understood.focus();
  // Misma pantalla, otra proyección: el diálogo sigue y conserva el foco.
  await project({ ...viewer, notice: { key: "vault_open" } });
  expect(dialog.isConnected).toBe(true);
  expect(document.activeElement).toBe(understood);
  // Mientras la vista está cubierta tampoco se mueve nada.
  emit("privacy-cover");
  await project(cases);
  expect(screen.queryByRole("heading", { name: "Tus expedientes" })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Volver a esta vista" }));
  await waitFor(() => expect(document.activeElement).toBe(title()));
  expect(title().textContent).toBe("Tus expedientes");
});

it("foco: al descubrir la vista va al título de la pantalla, que es la misma de antes", async () => {
  const { user } = await show(range);
  const [first] = screen.getAllByRole("checkbox");
  if (!first) throw new Error("Faltan las comprobaciones");
  await user.click(first);
  // La cubierta retira la pantalla, y con ella el control que tenía el foco.
  fireEvent.blur(window);
  expect(first.isConnected).toBe(false);
  fireEvent.focus(window);
  await waitFor(() => expect(document.activeElement).toBe(title()));
  expect(title().textContent).toBe("Confirma la interpretación");
});

it("foco: al arrancar no se le quita a nadie, y una actualización con el foco en el documento no lo lleva al título", async () => {
  await show(cases);
  // Llegar a la primera pantalla sí lo lleva al título; se suelta a mano.
  title().blur();
  expect(document.activeElement).toBe(document.body);
  await project({ ...cases, notice: { key: "vault_open" } });
  await screen.findByText(
    "Almacén abierto. La frase no tiene recuperación remota",
  );
  expect(document.activeElement).toBe(document.body);
});

it("foco: tras un fallo al salir del inicio se devuelve al modo elegido", async () => {
  const { user } = await show();
  const mode = screen.getByRole("button", { name: "Comprobar una entrega" });
  mode.focus();
  core.rejection = new Error("Fallo ficticio");
  await user.click(mode);
  await screen.findByText(/No se pudo completar la operación/);
  expect(document.activeElement).toBe(mode);
});

it("foco: si durante la acción la persona lo lleva a otro sitio, al terminar se queda donde lo puso", async () => {
  await show(range);
  const held = heldCore(range);
  const change = screen.getByRole<HTMLButtonElement>("button", {
    name: "Cambiar tramo",
  });
  change.focus();
  fireEvent.click(change);
  await settled();
  expect(held.inFlight()).toEqual(["review_page"]);
  const elsewhere = screen.getByRole("combobox", { name: "Idioma" });
  elsewhere.focus();
  await held.answer("review_page", range);
  expect(document.activeElement).toBe(elsewhere);
});

it("foco: si la pantalla se vuelve a pintar durante la acción, sigue sabiendo a quién devolvérselo", async () => {
  await show(range);
  const held = heldCore(range);
  const change = screen.getByRole<HTMLButtonElement>("button", {
    name: "Cambiar tramo",
  });
  change.focus();
  fireEvent.click(change);
  await settled();
  // El navegador se lo quita al deshabilitarlo, y después cambia el idioma.
  change.blur();
  fireEvent.change(screen.getByRole("combobox", { name: "Idioma" }), {
    target: { value: "en" },
  });
  await held.answer("review_page", range);
  expect(document.activeElement).toBe(change);
});

it("foco: tras descubrir la vista, la siguiente acción en la misma pantalla lo devuelve a su control y no al título", async () => {
  await show(range);
  fireEvent.blur(window);
  fireEvent.focus(window);
  await waitFor(() => expect(document.activeElement).toBe(title()));
  const held = heldCore(range);
  const change = screen.getByRole<HTMLButtonElement>("button", {
    name: "Cambiar tramo",
  });
  change.focus();
  fireEvent.click(change);
  await settled();
  change.blur();
  await held.answer("review_page", range);
  expect(document.activeElement).toBe(change);
});
