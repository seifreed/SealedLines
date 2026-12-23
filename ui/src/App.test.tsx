import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { App } from "./App";
import {
  caseOf,
  emit,
  expectAccessible,
  openView,
  revealed,
  show,
  core as state,
} from "./test/harness";

const draft = openView(
  { type: "draft", lines: [revealed(1, "A", "Mensaje sintético")] },
  "source",
);

it("V24: el tamaño cambia con la API nativa y un fallo conserva la acción", async () => {
  render(<App />);
  const user = userEvent.setup();
  await user.click(
    await screen.findByRole("button", { name: "Ampliar al 200 %" }),
  );
  expect(state.zoom).toHaveBeenLastCalledWith(2);
  await screen.findByRole("button", { name: "Volver al 100 %" });
  state.zoom.mockRejectedValueOnce(new Error("Fallo ficticio"));
  await user.click(screen.getByRole("button", { name: "Volver al 100 %" }));
  await screen.findByText("No se pudo cambiar el tamaño. Vuelve a intentarlo.");
  expect(state.calls.filter(([command]) => command !== "dispatch")).toEqual([
    ["report_ui_error", { kind: "ipc_rejected" }],
  ]);
  expect(screen.getByRole("button", { name: "Volver al 100 %" })).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "Volver al 100 %" }));
  expect(state.zoom).toHaveBeenLastCalledWith(1);
  await screen.findByRole("button", { name: "Ampliar al 200 %" });
});

it("V22: cubrir y bloquear retiran el contenido del DOM", async () => {
  state.view = openView({
    type: "case",
    case: caseOf({
      receipt_id: "id",
      lines: [revealed(3, "B", "MARCADOR_SOLO_VISIBLE")],
    }),
  });
  render(<App />);
  await screen.findByText("MARCADOR_SOLO_VISIBLE");
  emit("privacy-cover");
  expect(screen.queryByText("MARCADOR_SOLO_VISIBLE")).toBeNull();
  emit("privacy-lock");
  expect(screen.queryByText("MARCADOR_SOLO_VISIBLE")).toBeNull();
});

it("V22: la vista cubierta es accesible y solo se descubre cuando el núcleo responde", async () => {
  show(draft);
  await screen.findByRole("checkbox");
  emit("privacy-cover");
  await screen.findByRole("heading", { name: "Vista cubierta" });
  await expectAccessible();
  // Si el núcleo no responde, la vista sigue cubierta.
  state.rejection = "Fallo ficticio";
  fireEvent.click(screen.getByRole("button", { name: "Volver a esta vista" }));
  await waitFor(() =>
    expect(state.calls).toContainEqual([
      "report_ui_error",
      { kind: "ipc_rejected" },
    ]),
  );
  screen.getByRole("heading", { name: "Vista cubierta" });
  expect(screen.queryByRole("checkbox")).toBeNull();
  state.rejection = undefined;
  fireEvent.click(screen.getByRole("button", { name: "Volver a esta vista" }));
  await screen.findByRole("checkbox");
});

it("V22: la cubierta conserva lo marcado; cambiar de pantalla lo descarta y bloquear borra lo escrito", async () => {
  show(draft);
  const label = "Etiqueta privada del destinatario";
  fireEvent.click(await screen.findByRole("checkbox"));
  fireEvent.change(screen.getByLabelText(label), {
    target: { value: "Redacción A" },
  });
  // Perder y recuperar el foco cubre y descubre: nada de lo marcado se pierde.
  fireEvent.blur(window);
  expect(screen.queryByRole("checkbox")).toBeNull();
  fireEvent.focus(window);
  expect((await screen.findByRole<HTMLInputElement>("checkbox")).checked).toBe(
    true,
  );
  expect(screen.getByLabelText<HTMLInputElement>(label).value).toBe(
    "Redacción A",
  );
  // Otra pantalla descarta la selección, pero no la etiqueta ya escrita.
  state.view = openView(
    { type: "cases", page: 0, cases: [], has_next: false },
    "source",
  );
  await screen.findByRole("heading", { name: "Tus expedientes" });
  state.view = draft;
  expect((await screen.findByRole<HTMLInputElement>("checkbox")).checked).toBe(
    false,
  );
  expect(screen.getByLabelText<HTMLInputElement>(label).value).toBe(
    "Redacción A",
  );
  // El bloqueo del núcleo borra también la etiqueta.
  emit("privacy-lock");
  await screen.findByText("Almacén bloqueado. Vuelve a elegir el modo.");
  expect(await screen.findByLabelText<HTMLInputElement>(label)).toHaveProperty(
    "value",
    "",
  );
});

it("los diálogos no sobreviven a un cambio de pantalla ni a la pérdida de foco", async () => {
  const { user } = show(
    openView({ type: "cases", page: 0, cases: [], has_next: false }),
  );
  await user.click(
    await screen.findByRole("button", { name: "Borrado de pánico" }),
  );
  screen.getByRole("dialog", { name: "Borrado de pánico" });
  state.view = openView({ type: "case", case: caseOf() });
  await screen.findByRole("button", { name: "Pedir este mensaje" });
  expect(screen.queryByRole("dialog")).toBeNull();
  await user.click(screen.getByRole("button", { name: "Pedir este mensaje" }));
  screen.getByRole("dialog", { name: "Pedir el mensaje 01" });
  fireEvent.blur(window);
  expect(screen.queryByRole("dialog")).toBeNull();
  fireEvent.focus(window);
  await screen.findByRole("button", { name: "Pedir este mensaje" });
  expect(screen.queryByRole("dialog")).toBeNull();
});

it("la cabecera bloquea y sale del modo a través del núcleo", async () => {
  const { user } = show(
    openView({ type: "cases", page: 0, cases: [], has_next: false }),
  );
  await user.click(await screen.findByRole("button", { name: "Bloquear" }));
  await user.click(screen.getByRole("button", { name: "Salir del modo" }));
  await user.click(
    screen.getByRole("button", { name: "SealedLines · ir al inicio" }),
  );
  await waitFor(() =>
    expect(state.actions.filter((a) => a.type !== "status")).toEqual([
      { type: "lock" },
      { type: "home" },
      { type: "home" },
    ]),
  );
  expect(screen.getByText("Almacén abierto")).toBeTruthy();
  expect(screen.getByText("Comprobar una entrega")).toBeTruthy();
});

it("un rechazo del núcleo se notifica solo con su tipo", async () => {
  const sentinel = "Centinela 7421: texto de una conversación";
  state.rejection = new Error(sentinel);
  render(<App />);
  await screen.findByText(
    "No se pudo completar la operación. Vuelve a abrir el almacén.",
  );
  const reports = state.calls.filter(([command]) => command !== "dispatch");
  expect(reports).toEqual([["report_ui_error", { kind: "ipc_rejected" }]]);
  expect(JSON.stringify(state.calls)).not.toContain("Centinela");
  expect(document.body.textContent).not.toContain("Centinela");
});

it("una operación correcta no notifica nada", async () => {
  render(<App />);
  await screen.findByText("Da el contexto.", { exact: false });
  expect(state.calls.length).toBeGreaterThan(0);
  expect(state.calls.every(([command]) => command === "dispatch")).toBe(true);
});
