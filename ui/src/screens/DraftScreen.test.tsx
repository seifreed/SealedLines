import { fireEvent, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import {
  expectAccessible,
  hidden,
  openView,
  requested,
  revealed,
  sent,
  show,
  core as state,
} from "../test/harness";

it("F03: ninguna posición está marcada y no se exporta sin selección", async () => {
  const draft = openView(
    { type: "draft", lines: [revealed(1, "A", "Mensaje sintético")] },
    "source",
  );
  await show(draft);
  const check = await screen.findByRole("checkbox");
  expect((check as HTMLInputElement).checked).toBe(false);
  const preview = screen.getByRole<HTMLButtonElement>("button", {
    name: "Ver como destinatario",
  });
  // Sin selección decide el núcleo: el borrador viaja tal cual, su rechazo
  // se pinta y la pantalla sigue siendo el borrador.
  state.view = {
    ...draft,
    error: { key: "review_draft" },
    error_code: "UI_INPUT",
  };
  fireEvent.click(preview);
  expect((await screen.findByRole("alert")).textContent).toBe(
    "Revisa la etiqueta del destinatario y elige al menos un mensaje",
  );
  expect(sent("preview_initial")).toEqual([
    { type: "preview_initial", label: "", slots: [] },
  ]);
  screen.getByRole("checkbox");
  state.view = draft;
  fireEvent.change(screen.getByLabelText("Etiqueta privada del destinatario"), {
    target: { value: "Redacción A" },
  });
  check.focus();
  await userEvent.setup().keyboard(" ");
  fireEvent.click(preview);
  await waitFor(() =>
    expect(state.actions).toContainEqual({
      type: "preview_initial",
      label: "Redacción A",
      slots: [1],
    }),
  );
});

it("F03: las posiciones elegidas viajan ordenadas, se pueden desmarcar y el borrador es accesible", async () => {
  const { user } = await show(
    openView(
      {
        type: "draft",
        lines: [
          revealed(1, "A", "Primero ficticio"),
          revealed(2, "B", "Segundo ficticio"),
          revealed(3, "A", "Tercero ficticio"),
        ],
      },
      "source",
    ),
  );
  await screen.findByText("Vas a compartir 0 de 3 mensajes.");
  await expectAccessible();
  await user.click(screen.getByLabelText("Compartir mensaje 03"));
  await user.click(screen.getByLabelText("Compartir mensaje 01"));
  await user.click(screen.getByLabelText("Compartir mensaje 02"));
  await user.click(screen.getByLabelText("Compartir mensaje 02"));
  screen.getByText("Vas a compartir 2 de 3 mensajes.");
  // Una etiqueta en blanco no basta: lo dice el núcleo, no el botón.
  const preview = screen.getByRole<HTMLButtonElement>("button", {
    name: "Ver como destinatario",
  });
  await user.type(
    screen.getByLabelText("Etiqueta privada del destinatario"),
    "   ",
  );
  expect(preview.disabled).toBe(false);
  await user.type(
    screen.getByLabelText("Etiqueta privada del destinatario"),
    "Redacción B",
  );
  await user.click(preview);
  await user.click(screen.getByRole("button", { name: "Descartar borrador" }));
  await waitFor(() =>
    expect(requested()).toEqual([
      { type: "preview_initial", label: "   Redacción B", slots: [1, 3] },
      { type: "discard" },
    ]),
  );
});

it("F03: la etiqueta admite 64 caracteres contados como el núcleo, no 64 unidades UTF-16", async () => {
  await show(openView({ type: "draft", lines: [hidden(1)] }, "source"));
  const label = await screen.findByLabelText<HTMLInputElement>(
    "Etiqueta privada del destinatario",
  );
  // Cada emoji es un carácter para el núcleo y dos unidades para `maxLength`.
  const emoji = "\u{1F512}";
  fireEvent.change(label, { target: { value: emoji.repeat(64) } });
  expect(label.value).toBe(emoji.repeat(64));
  // Lo que pasa del límite se recorta, se teclee o se pegue.
  fireEvent.change(label, { target: { value: `${emoji.repeat(64)}ab` } });
  expect(label.value).toBe(emoji.repeat(64));
  fireEvent.change(label, { target: { value: "a".repeat(70) } });
  expect(label.value).toBe("a".repeat(64));
  fireEvent.click(
    screen.getByRole("button", { name: "Ver como destinatario" }),
  );
  await waitFor(() =>
    expect(sent("preview_initial")).toEqual([
      { type: "preview_initial", label: "a".repeat(64), slots: [] },
    ]),
  );
});

it("F03: las posiciones elegidas viajan en orden numérico, también con dos cifras", async () => {
  const { user } = await show(
    openView(
      {
        type: "draft",
        lines: [9, 10, 11].map((position) =>
          revealed(position, "A", `Texto ficticio ${String(position)}`),
        ),
      },
      "source",
    ),
  );
  await screen.findByText("Vas a compartir 0 de 3 mensajes.");
  await user.click(screen.getByLabelText("Compartir mensaje 10"));
  await user.click(screen.getByLabelText("Compartir mensaje 09"));
  await user.click(screen.getByLabelText("Compartir mensaje 11"));
  await user.click(
    screen.getByRole("button", { name: "Ver como destinatario" }),
  );
  await waitFor(() =>
    expect(sent("preview_initial")).toEqual([
      { type: "preview_initial", label: "", slots: [9, 10, 11] },
    ]),
  );
});
