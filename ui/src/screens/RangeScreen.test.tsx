import { screen, waitFor } from "@testing-library/react";
import {
  casesOf,
  emit,
  expectAccessible,
  hidden,
  openView,
  requested,
  revealed,
  show,
  project,
} from "../test/harness";

const range = openView(
  {
    type: "range",
    lines: [revealed(1, "A", "Texto ficticio"), hidden(2)],
    warnings: ["similar_labels"],
  },
  "source",
);

it("F02: la interpretación solo se acepta con las tres comprobaciones marcadas", async () => {
  const { user } = await show(range);
  const accept = await screen.findByRole<HTMLButtonElement>("button", {
    name: "Aceptar interpretación y descartar el archivo",
  });
  await expectAccessible();
  screen.getByText("Hay etiquetas parecidas: no se fusionan participantes");
  screen.getByText("Texto ficticio");
  const checks = screen.getAllByRole<HTMLInputElement>("checkbox");
  expect(checks.map((check) => check.checked)).toEqual([false, false, false]);
  for (const check of checks) {
    expect(accept.disabled).toBe(true);
    await user.click(check);
  }
  expect(accept.disabled).toBe(false);
  // Desmarcar una vuelve a impedirlo.
  await user.click(
    screen.getByLabelText(
      "He comprobado participantes y alias. No hay etiquetas indistinguibles.",
    ),
  );
  expect(accept.disabled).toBe(true);
  await user.click(
    screen.getByLabelText(
      "He comprobado participantes y alias. No hay etiquetas indistinguibles.",
    ),
  );
  await user.click(accept);
  await waitFor(() =>
    expect(requested()).toEqual([
      {
        type: "accept_range",
        boundaries: true,
        participants: true,
        warnings: true,
      },
    ]),
  );
});

it("F02: cambiar de tramo vuelve a la revisión sin búsqueda y descarta lo marcado", async () => {
  const { user } = await show(range);
  await user.click(
    await screen.findByLabelText(
      "He comprobado dónde comienza y termina cada mensaje.",
    ),
  );
  await user.click(screen.getByRole("button", { name: "Cambiar tramo" }));
  await waitFor(() =>
    expect(requested()).toEqual([{ type: "review_page", page: 0, query: "" }]),
  );
  await project(openView(casesOf(), "source"));
  await screen.findByRole("heading", { name: "Tus expedientes" });
  await project(range);
  expect(
    (
      await screen.findByLabelText<HTMLInputElement>(
        "He comprobado dónde comienza y termina cada mensaje.",
      )
    ).checked,
  ).toBe(false);
});

it("F02: la cubierta de privacidad no pierde las comprobaciones marcadas", async () => {
  const { user } = await show(range);
  const first = await screen.findByLabelText<HTMLInputElement>(
    "He comprobado dónde comienza y termina cada mensaje.",
  );
  await user.click(first);
  emit("privacy-cover");
  await waitFor(() => expect(first.isConnected).toBe(false));
  window.dispatchEvent(new Event("focus"));
  const restored = await screen.findByLabelText<HTMLInputElement>(
    "He comprobado dónde comienza y termina cada mensaje.",
  );
  expect(restored.checked).toBe(true);
});
