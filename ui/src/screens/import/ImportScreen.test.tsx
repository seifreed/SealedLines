import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import { App } from "../../App";
import {
  expectAccessible,
  importOf,
  openView,
  requested,
  rowOf,
  show,
  core as state,
} from "../../test/harness";

it("F01: el orden de día y mes se pregunta y no se revisa hasta elegir", async () => {
  state.view = openView(
    importOf({ date_order: null, date_question: [3, 4] }),
    "source",
  );
  const { container } = render(<App />);
  const user = userEvent.setup();
  await screen.findByRole("heading", {
    name: "¿Cómo están escritas las fechas de este archivo?",
  });
  screen.getByText(/origen: WhatsApp \(formato de Android\)/);
  screen.getByText(/Registro 1 · líneas 1–1/);
  expect(
    screen.getByRole<HTMLButtonElement>("button", {
      name: "Revisar tramo continuo",
    }).disabled,
  ).toBe(true);
  expect((await axe.run(container)).violations).toEqual([]);
  await user.click(screen.getByRole("button", { name: "Día 4 del mes 3" }));
  expect(state.actions.at(-1)).toEqual({
    type: "set_date_order",
    day_first: false,
  });
});

it("F01: un chat de Telegram se identifica por su nombre y sin líneas", async () => {
  state.view = openView(
    importOf({
      profile: "telegram",
      date_order: "year_first",
      rows: [rowOf({ header: "2026-12-21T09:15:00", lines: null })],
    }),
    "source",
  );
  render(<App />);
  await screen.findByText(/origen: Telegram Desktop/);
  expect(screen.queryByText(/líneas/)).toBeNull();
  expect(screen.queryByText(/¿Cómo están escritas las fechas/)).toBeNull();
  expect(
    screen.getByRole<HTMLButtonElement>("button", {
      name: "Revisar tramo continuo",
    }).disabled,
  ).toBe(false);
});

it("F01: la pregunta de fechas dice lo que hay en el archivo, marca lo elegido y deja de avisar", async () => {
  const { user } = show(
    openView(importOf({ date_order: null, date_question: [3, 4] }), "source"),
  );
  await screen.findByText(
    "En el archivo aparece la fecha «3/4» y nada en él permite saber qué número es el día. No lo adivinamos: elígelo tú.",
  );
  screen.getByText("Hasta que elijas no se puede revisar ningún tramo.");
  await user.click(screen.getByRole("button", { name: "Día 3 del mes 4" }));
  expect(state.actions.at(-1)).toEqual({
    type: "set_date_order",
    day_first: true,
  });
  state.view = openView(
    importOf({ date_order: "month_day", date_question: [3, 4] }),
    "source",
  );
  await waitFor(() =>
    expect(
      screen
        .getByRole("button", { name: "Día 4 del mes 3" })
        .getAttribute("aria-pressed"),
    ).toBe("true"),
  );
  expect(
    screen
      .getByRole("button", { name: "Día 3 del mes 4" })
      .getAttribute("aria-pressed"),
  ).toBe("false");
  expect(
    screen.queryByText("Hasta que elijas no se puede revisar ningún tramo."),
  ).toBeNull();
  screen.getByText(
    "Las fechas se leen como mes/día/año: el propio archivo lo demuestra.",
  );
  // Si cada persona escribe las fechas a su manera, no se afirma un orden.
  state.view = openView(importOf({ date_by_person: true }), "source");
  await waitFor(() =>
    expect(screen.queryByText(/Las fechas se leen/)).toBeNull(),
  );
  state.view = openView(importOf(), "source");
  await screen.findByText(
    "Las fechas se leen como día/mes/año: el propio archivo lo demuestra.",
  );
  state.view = openView(importOf({ date_order: "year_first" }), "source");
  await screen.findByText("Las fechas se leen como año, mes y día.");
});

it("F01: cada registro muestra sus avisos, sus barreras y los caracteres invisibles como códigos", async () => {
  const { user } = show(
    openView(
      importOf({
        total: 3,
        profile: "ios",
        rows: [
          rowOf({
            record: 1,
            first_line: 1,
            last_line: 2,
            lines: [1, 2],
            invisible: true,
            label: null,
            text: "Texto\u200bficticio",
            warnings: ["Contiene caracteres invisibles", "Aviso ficticio"],
          }),
          rowOf({ record: 2, barrier: true, truncated: true }),
        ],
      }),
      "source",
    ),
  );
  await screen.findByText(
    "3 registros · origen: WhatsApp (formato de iPhone). Los eventos y adjuntos son barreras. No se pueden saltar.",
  );
  await expectAccessible();
  const [first, second] = screen.getAllByRole("listitem");
  if (!first || !second) throw new Error("Faltan registros");
  within(first).getByText("Registro 1 · líneas 1–2");
  within(first).getByText("Contiene caracteres invisibles");
  within(first).getByText("Aviso ficticio");
  within(first).getByText("Texto[U+200B]ficticio");
  within(first).getByText("Ver caracteres invisibles como códigos");
  within(second).getByText("Registro 2 · líneas 1–1 · Barrera");
  within(second).getByText(
    "Vista limitada por longitud. Este registro es una barrera; no se ha recortado el archivo.",
  );
  expect(within(second).queryByRole("button")).toBeNull();
  expect(
    within(second).queryByText("Ver caracteres invisibles como códigos"),
  ).toBeNull();
  await user.click(
    within(first).getByRole("button", { name: "Marcar como evento o adjunto" }),
  );
  await waitFor(() =>
    expect(requested()).toEqual([{ type: "mark_barrier", record: 1 }]),
  );
});

it("F01: la búsqueda acompaña a la paginación, el tramo se envía tal cual y la búsqueda no sobrevive a la pantalla", async () => {
  const full = Array.from({ length: 100 }, (_, index) =>
    rowOf({ record: index + 101 }),
  );
  const { user } = show(
    openView(
      importOf({ page: 1, total: 250, rows: full, has_next: true }),
      "source",
    ),
  );
  const search = await screen.findByLabelText<HTMLInputElement>(
    "Buscar en este archivo",
  );
  await user.type(search, "ficticio{Enter}");
  await user.click(screen.getByRole("button", { name: "Siguiente" }));
  await user.click(screen.getByRole("button", { name: "Anterior" }));
  const start = screen.getByLabelText<HTMLInputElement>("Primer registro");
  const end = screen.getByLabelText<HTMLInputElement>(
    "Último registro (incluido)",
  );
  expect([start.max, end.max]).toEqual(["250", "250"]);
  await user.clear(start);
  await user.type(start, "12");
  await user.clear(end);
  await user.type(end, "20");
  expect(end.min).toBe("12");
  await user.click(
    screen.getByRole("button", { name: "Revisar tramo continuo" }),
  );
  await user.click(
    screen.getByRole("button", { name: "Cancelar importación" }),
  );
  await waitFor(() =>
    expect(requested()).toEqual([
      { type: "review_page", page: 0, query: "ficticio" },
      { type: "review_page", page: 2, query: "ficticio" },
      { type: "review_page", page: 0, query: "ficticio" },
      { type: "prepare_range", start: 12, end: 20 },
      { type: "discard" },
    ]),
  );
  // Al volver de otra pantalla la búsqueda está vacía; el tramo elegido sigue.
  state.view = openView({ type: "range", lines: [], warnings: [] }, "source");
  await screen.findByRole("heading", { name: "Confirma la interpretación" });
  state.view = openView(importOf({ total: 250 }), "source");
  expect(
    (await screen.findByLabelText<HTMLInputElement>("Buscar en este archivo"))
      .value,
  ).toBe("");
  expect(screen.getByLabelText<HTMLInputElement>("Primer registro").value).toBe(
    "12",
  );
  expect(
    screen.getByRole<HTMLButtonElement>("button", { name: "Siguiente" })
      .disabled,
  ).toBe(true);
});
