import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import {
  core as state,
  expectAccessible,
  importOf,
  openView,
  plain,
  requested,
  rowOf,
  show,
  project,
} from "../../test/harness";

/** Cuerpo del registro pintado en `row`. */
function bodyOf(row: HTMLElement): HTMLElement {
  const body = row.querySelector<HTMLElement>("p.body");
  if (!body) throw new Error("Falta el cuerpo del registro");
  return body;
}
/** Códigos de caracteres señalados que enseña `row`, en orden. */
function codesOf(row: HTMLElement): (string | null)[] {
  return [...row.querySelectorAll("bdi.marked-code")].map(
    (code) => code.textContent,
  );
}

it("F01: el orden de día y mes se pregunta; si se revisa un tramo sin elegirlo, lo rechaza el núcleo y se lee", async () => {
  const pending = openView(
    importOf({ date_order: null, date_question: [3, 4] }),
    "source",
  );
  await show(pending);
  const user = userEvent.setup();
  await screen.findByRole("heading", {
    name: "¿Cómo están escritas las fechas de este archivo?",
  });
  screen.getByText(/origen: WhatsApp \(formato de Android\)/);
  screen.getByText(/Registro 1 · línea 1/);
  screen.getByText("Hasta que elijas no se puede revisar ningún tramo.");
  await expectAccessible();
  // La interfaz no deduce del orden si se puede revisar: lo pide y el núcleo
  // responde. Su rechazo es lo que la persona lee.
  state.view = { ...pending, error: { key: "import_date_order" } };
  await user.click(
    screen.getByRole("button", { name: "Revisar tramo continuo" }),
  );
  expect(requested()).toEqual([{ type: "prepare_range", start: 1, end: 1 }]);
  expect((await screen.findByRole("alert")).textContent).toBe(
    "Indica antes si las fechas del archivo empiezan por el día o el mes",
  );
  state.view = pending;
  await user.click(screen.getByRole("button", { name: "Día 4 del mes 3" }));
  expect(requested().at(-1)).toEqual({
    type: "set_date_order",
    day_first: false,
  });
});

it("F01: un chat de Telegram se identifica por su nombre y sin líneas", async () => {
  await show(
    openView(
      importOf({
        profile: "telegram",
        date_order: "year_first",
        rows: [rowOf({ header: plain("2026-12-21T09:15:00"), lines: null })],
      }),
      "source",
    ),
  );
  await screen.findByText(/origen: Telegram Desktop/);
  // Un registro sin líneas de origen se titula solo con su número.
  screen.getByText("Registro 1");
  expect(screen.queryByText(/líneas?\b/)).toBeNull();
  expect(screen.queryByText(/¿Cómo están escritas las fechas/)).toBeNull();
  expect(
    screen.getByRole<HTMLButtonElement>("button", {
      name: "Revisar tramo continuo",
    }).disabled,
  ).toBe(false);
});

it("F01: la pregunta de fechas dice lo que hay en el archivo, marca lo elegido y deja de avisar", async () => {
  const { user } = await show(
    openView(importOf({ date_order: null, date_question: [3, 4] }), "source"),
  );
  await screen.findByText(
    "En el archivo aparece la fecha «3/4» y nada en él permite saber qué número es el día. No lo adivinamos: elígelo tú.",
  );
  screen.getByText("Hasta que elijas no se puede revisar ningún tramo.");
  await user.click(screen.getByRole("button", { name: "Día 3 del mes 4" }));
  expect(requested().at(-1)).toEqual({
    type: "set_date_order",
    day_first: true,
  });
  await project(
    openView(
      importOf({ date_order: "month_day", date_question: [3, 4] }),
      "source",
    ),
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
  // Y al revés: cada botón dice si el orden vigente es el suyo.
  await project(
    openView(
      importOf({ date_order: "day_month", date_question: [3, 4] }),
      "source",
    ),
  );
  await waitFor(() =>
    expect(
      screen
        .getByRole("button", { name: "Día 3 del mes 4" })
        .getAttribute("aria-pressed"),
    ).toBe("true"),
  );
  expect(
    screen
      .getByRole("button", { name: "Día 4 del mes 3" })
      .getAttribute("aria-pressed"),
  ).toBe("false");
  await project(
    openView(
      importOf({ date_order: "month_day", date_question: [3, 4] }),
      "source",
    ),
  );
  screen.getByText(
    "Las fechas se leen como mes/día/año: el propio archivo lo demuestra.",
  );
  // Si cada persona escribe las fechas a su manera, no se afirma un orden.
  await project(openView(importOf({ date_by_person: true }), "source"));
  await waitFor(() =>
    expect(screen.queryByText(/Las fechas se leen/)).toBeNull(),
  );
  await project(openView(importOf(), "source"));
  await screen.findByText(
    "Las fechas se leen como día/mes/año: el propio archivo lo demuestra.",
  );
  await project(openView(importOf({ date_order: "year_first" }), "source"));
  await screen.findByText("Las fechas se leen como año, mes y día.");
});

it("F01: cada registro muestra sus avisos, sus barreras y los caracteres invisibles como códigos", async () => {
  const { user } = await show(
    openView(
      importOf({
        total: 3,
        profile: "ios",
        rows: [
          rowOf({
            record: 1,
            lines: [1, 2],
            label: null,
            text: [{ text: "Texto" }, { code: "U+200B" }, { text: "ficticio" }],
            warnings: ["invisible", "edited"],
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
  within(first).getByText("Hay caracteres invisibles o bidireccionales");
  within(first).getByText(
    "Mensaje editado: se conserva el texto exportado, con su marca",
  );
  // El cuerpo enseña el código en su sitio, sin el carácter.
  expect(bodyOf(first).textContent).toBe("Texto[U+200B]ficticio");
  expect(codesOf(first)).toEqual(["[U+200B]"]);
  within(second).getByText("Registro 2 · línea 1 · Barrera");
  within(second).getByText(
    "Vista limitada por longitud. Este registro es una barrera; no se ha recortado el archivo.",
  );
  expect(within(second).queryByRole("button")).toBeNull();
  // El registro que no lo lleva no enseña ningún código.
  expect(bodyOf(second).textContent).toBe("Texto ficticio");
  expect(codesOf(second)).toEqual([]);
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
  const page = (query: string) =>
    openView(
      importOf({ page: 1, query, total: 250, rows: full, has_next: true }),
      "source",
    );
  const { user } = await show(page(""));
  const search = await screen.findByLabelText<HTMLInputElement>(
    "Buscar en este archivo",
  );
  await user.type(search, "ficticio");
  // El núcleo devuelve la lista con la búsqueda que la produjo. Se prepara con
  // el texto ya escrito: una vista que llegara a media escritura la sustituiría.
  state.view = page("ficticio");
  await user.type(search, "{Enter}");
  expect(search.value).toBe("ficticio");
  await user.click(screen.getByRole("button", { name: "Siguiente" }));
  await user.click(screen.getByRole("button", { name: "Anterior" }));
  const start = screen.getByLabelText<HTMLInputElement>("Primer registro");
  const end = screen.getByLabelText<HTMLInputElement>(
    "Último registro (incluido)",
  );
  // Los extremos admitidos son los que envía el núcleo, en los dos campos.
  expect([start.min, start.max]).toEqual(["1", "250"]);
  expect([end.min, end.max]).toEqual(["1", "250"]);
  expect([start.value, end.value]).toEqual(["1", "1"]);
  await user.clear(start);
  await user.type(start, "12");
  await user.clear(end);
  await user.type(end, "20");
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
  await project(openView({ type: "range", lines: [], warnings: [] }, "source"));
  await screen.findByRole("heading", { name: "Confirma la interpretación" });
  await project(openView(importOf({ total: 250 }), "source"));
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

it("F01: pasar de página pide la búsqueda que produjo la lista, no lo que haya tecleado sin enviar", async () => {
  const { user } = await show(
    openView(importOf({ query: "iris", total: 250, has_next: true }), "source"),
  );
  const search = await screen.findByLabelText<HTMLInputElement>(
    "Buscar en este archivo",
  );
  // El campo enseña la búsqueda vigente.
  expect(search.value).toBe("iris");
  await user.clear(search);
  await user.type(search, "sin enviar");
  await user.click(screen.getByRole("button", { name: "Siguiente" }));
  expect(requested()).toEqual([
    { type: "review_page", page: 1, query: "iris" },
  ]);
  // Lo tecleado sigue en el campo: es de esta misma lista.
  expect(search.value).toBe("sin enviar");
});

it("F01: cuando el núcleo cambia la búsqueda vigente, el campo la enseña y olvida lo tecleado", async () => {
  const { user } = await show(
    openView(importOf({ query: "iris", total: 250 }), "source"),
  );
  const search = await screen.findByLabelText<HTMLInputElement>(
    "Buscar en este archivo",
  );
  await user.type(search, " y algo más");
  // El núcleo rehace la lista sin filtro, como al marcar una barrera.
  await project(openView(importOf({ query: "", total: 250 }), "source"));
  expect(search.value).toBe("");
});

it("F01: el tramo empieza y se acota donde dice el núcleo, no donde suponga la interfaz", async () => {
  const { user } = await show(
    openView(importOf({ total: 40, bounds: { first: 3, last: 17 } }), "source"),
  );
  const start =
    await screen.findByLabelText<HTMLInputElement>("Primer registro");
  const end = screen.getByLabelText<HTMLInputElement>(
    "Último registro (incluido)",
  );
  expect([start.min, start.max, start.value]).toEqual(["3", "17", "3"]);
  expect([end.min, end.max, end.value]).toEqual(["3", "17", "3"]);
  // Sin tocar nada, se pide el tramo que propone el núcleo.
  await user.click(
    screen.getByRole("button", { name: "Revisar tramo continuo" }),
  );
  expect(requested()).toEqual([{ type: "prepare_range", start: 3, end: 3 }]);
});

it("F01: si ningún registro puede entrar en un tramo, el formulario queda vacío y no se puede enviar", async () => {
  await show(openView(importOf({ total: 2, bounds: null }), "source"));
  const start =
    await screen.findByLabelText<HTMLInputElement>("Primer registro");
  const end = screen.getByLabelText<HTMLInputElement>(
    "Último registro (incluido)",
  );
  // Ni un 1–1 inventado ni límites supuestos: no hay tramo que proponer.
  expect([start.value, start.min, start.max]).toEqual(["", "", ""]);
  expect([end.value, end.min, end.max]).toEqual(["", "", ""]);
  const prepare = screen.getByRole<HTMLButtonElement>("button", {
    name: "Revisar tramo continuo",
  });
  expect(prepare.disabled).toBe(true);
  // Enviar el formulario por otra vía tampoco pide un tramo sin extremos.
  const form = prepare.closest("form");
  if (!form) throw new Error("Falta el formulario del tramo");
  fireEvent.submit(form);
  expect(requested()).toEqual([]);
});

it("F01: los caracteres invisibles se pintan como los señala el núcleo, sin buscarlos en el texto", async () => {
  await show(
    openView(
      importOf({
        rows: [
          rowOf({
            record: 1,
            // El núcleo señala un código: se pinta ese, donde lo pone.
            text: [{ text: "Uno" }, { code: "U+2063" }, { text: "dos" }],
          }),
          // Un trozo de texto se pinta tal cual llega: la interfaz no busca
          // caracteres ni convierte en código lo que el núcleo no señaló.
          rowOf({ record: 2, text: plain("Tres\u200bcuatro") }),
        ],
      }),
      "source",
    ),
  );
  const [first, second] = await screen.findAllByRole("listitem");
  if (!first || !second) throw new Error("Faltan registros");
  expect(bodyOf(first).textContent).toBe("Uno[U+2063]dos");
  expect(codesOf(first)).toEqual(["[U+2063]"]);
  expect(bodyOf(second).textContent).toBe("Tres\u200bcuatro");
  expect(codesOf(second)).toEqual([]);
});

it("F01: la cabecera y la etiqueta de un registro también se pintan por trozos, con el código y sin el carácter", async () => {
  await show(
    openView(
      importOf({
        total: 2,
        rows: [
          rowOf({
            record: 1,
            header: [{ code: "U+200E" }, { text: "3/4/26, 9:15 - " }],
            label: [
              { text: "Ir" },
              { code: "U+202E" },
              { text: "i" },
              { code: "U+200B" },
              { text: "s" },
            ],
          }),
          rowOf({ record: 2 }),
        ],
      }),
      "source",
    ),
  );
  const [first, second] = await screen.findAllByRole("listitem");
  if (!first || !second) throw new Error("Faltan registros");
  const heading = first.querySelector("small");
  expect(heading?.textContent).toBe(
    "[U+200E]3/4/26, 9:15 -  Ir[U+202E]i[U+200B]s",
  );
  expect(codesOf(first)).toEqual(["[U+200E]", "[U+202E]", "[U+200B]"]);
  // Cada código va aislado de la dirección del texto que lo rodea.
  for (const code of first.querySelectorAll("bdi.marked-code")) {
    expect(code.getAttribute("dir")).toBe("ltr");
  }
  // Nada de lo pintado en la fila lleva un carácter señalado.
  expect(first.textContent).not.toMatch(/[\u200b-\u200f\u202a-\u202e]/);
  // La cabecera y la etiqueta van separadas por un espacio, como antes.
  expect(second.querySelector("small")?.textContent).toBe(
    "3/4/26, 9:15 -  Iris",
  );
  expect(codesOf(second)).toEqual([]);
});

it("F01: el número de registros se escribe como las demás cifras del idioma", async () => {
  await show(openView(importOf({ total: 50_000 }), "source"));
  // La misma cifra que da el rechazo por tamaño y la ayuda: «50 000».
  await screen.findByText(/^50 000 registros · origen:/);
});
