// Lo que cada pantalla dice y cómo lo marca: los textos fijos que acompañan a
// lo que proyecta el núcleo, y los atributos que deciden cómo se lee, se
// escribe o se anuncia. Los textos se toman del catálogo de referencia.
import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { es } from "../i18n/es";
import {
  caseOf,
  casesOf,
  demoOf,
  hidden,
  importOf,
  openView as open,
  previewOf,
  project,
  requested,
  revealed,
  rowOf,
  show,
  viewOf,
} from "../test/harness";

const shown = (text: string) => screen.getByText(text);
const field = (name: string | RegExp) =>
  screen.getByLabelText<HTMLInputElement>(name);

it("inicio: dice qué es, lo que promete y que todo pasa en el dispositivo", async () => {
  await show(viewOf());
  shown(es.home.eyebrow);
  shown(es.home.intro);
  shown(es.home.promise);
  // Al llegar, nada ha pedido el foco todavía.
  expect(document.activeElement).toBe(document.body);
});

it("almacén: dice de qué modo es el que se abre", async () => {
  await show(
    viewOf({ mode: "source", screen: { type: "unlock", exists: true } }),
  );
  shown(es.unlock.eyebrow);
});

it("borrador: explica la etiqueta y no deja que el navegador la complete", async () => {
  await show(
    open(
      { type: "draft", lines: [revealed(1, "A", "Texto ficticio")] },
      "source",
    ),
  );
  shown(es.draft.eyebrow);
  shown(es.draft.labelNote);
  const label = field(es.draft.label);
  expect(label.placeholder).toBe(es.draft.placeholder);
  expect(label.getAttribute("autocomplete")).toBe("off");
});

it("tramo: avisa de lo que seguirá visible antes de aceptar", async () => {
  await show(open({ type: "range", lines: [], warnings: [] }, "source"));
  shown(es.range.note);
});

it("importación: se anuncia como revisión en memoria, busca con su botón y no corrige lo tecleado", async () => {
  const { user } = await show(
    open(
      importOf({ date_order: null, date_question: [3, 4], rows: [rowOf()] }),
      "source",
    ),
  );
  shown(es.review.eyebrow);
  // La pregunta de las fechas es una región con su título por nombre.
  screen.getByRole("region", { name: es.review.dateQuestion.title });
  const search = field(es.review.search);
  expect(search.getAttribute("spellcheck")).toBe("false");
  await user.type(search, "iris");
  await user.click(
    screen.getByRole("button", { name: es.review.searchSubmit }),
  );
  expect(requested()).toEqual([
    { type: "review_page", page: 0, query: "iris" },
  ]);
  // Un registro entero no dice que se haya recortado, y su texto toma la
  // dirección de lo escrito.
  expect(screen.queryByText(es.review.truncated)).toBeNull();
  expect(shown("Texto ficticio").closest("p")?.getAttribute("dir")).toBe(
    "auto",
  );
  // Los extremos del tramo son números obligatorios.
  for (const name of [es.review.first, es.review.last]) {
    expect(field(name).type).toBe("number");
    expect(field(name).required).toBe(true);
  }
});

it("ejemplo: se anuncia como ficticio y cada etapa ofrece solo sus pasos", async () => {
  const lines = [hidden(1), revealed(2, "A", "Contexto ficticio")];
  const buttons = () =>
    screen.getAllByRole("button").map((button) => button.textContent);
  const own = [es.demo.leave];
  await show(viewOf({ screen: demoOf("delivered", { lines }) }));
  shown(es.demo.eyebrow);
  expect(buttons().slice(-2)).toEqual(["Pedir el anterior: 02", ...own]);
  expect(screen.queryByRole("button", { name: es.demo.deny })).toBeNull();
  expect(screen.queryByRole("button", { name: es.demo.tampered })).toBeNull();
  await project(viewOf({ screen: demoOf("requested", { lines }) }));
  expect(buttons().slice(-3)).toEqual([
    es.demo.deny,
    "Compartir solo el 02",
    ...own,
  ]);
  expect(screen.queryByRole("button", { name: es.demo.tampered })).toBeNull();
  await project(
    viewOf({
      screen: demoOf("granted", { lines, files: ["archivo-ficticio"] }),
    }),
  );
  expect(buttons().slice(-5)).toEqual([
    es.demo.tampered,
    es.demo.otherReceipt,
    es.demo.backToReading,
    es.demo.restart,
    ...own,
  ]);
  expect(
    screen.queryByRole("button", { name: /Pedir el anterior/ }),
  ).toBeNull();
  // Los archivos que conoce el destinatario se explican y no se editan.
  const files = screen.getByRole("region", { name: es.demo.filesLabel });
  within(files).getByText(es.demo.filesNote);
  expect(
    within(files).getByLabelText<HTMLTextAreaElement>("Archivo ficticio 1")
      .readOnly,
  ).toBe(true);
});

it("revisión: una sola línea ya tiene su lista, y la confirmación de exponerlo todo no pasa a otra vista", async () => {
  const lines = [revealed(2, "A", "Contexto ficticio")];
  const first = previewOf({
    id: "a",
    purpose: "grant",
    lines,
    cumulative: lines,
    all_visible: true,
  });
  const { user } = await show(
    open({ type: "preview", preview: first }, "source"),
  );
  await screen.findByRole("heading", { name: es.preview.output });
  screen.getByRole("heading", { name: es.preview.cumulative });
  const all = () => screen.getByRole<HTMLInputElement>("checkbox");
  await user.click(all());
  expect(all().checked).toBe(true);
  await project(
    open({ type: "preview", preview: { ...first, id: "b" } }, "source"),
  );
  expect(all().checked).toBe(false);
});

it("expediente de quien comprueba: marca lo nuevo, explica el cotejo y no corrige ni completa el identificador", async () => {
  await show(
    open({
      type: "case",
      case: caseOf({
        label: "Etiqueta ficticia",
        lines: [
          revealed(1, "A", "Uno ficticio"),
          revealed(2, "B", "Dos ficticio"),
        ],
        new_positions: [2],
        requestable: [],
        requests: [
          {
            position: 2,
            state: "satisfecha",
            cancellable: false,
            reactivable: false,
          },
        ],
      }),
    }),
  );
  const title = await screen.findByRole("heading", {
    name: "Etiqueta ficticia",
  });
  expect(title.className).toBe("title-section");
  expect(screen.getAllByText(es.lines.added)).toHaveLength(1);
  shown(es.caseFile.comparison.channel);
  const received = field(es.caseFile.comparison.received);
  expect(received.getAttribute("autocomplete")).toBe("off");
  expect(received.getAttribute("spellcheck")).toBe("false");
  // Una sola petición ya tiene su lista.
  screen.getByRole("heading", { name: es.caseFile.requests.title });
  // Lo que acredita la firma, con el identificador entero y sin editar.
  shown(es.caseFile.checked.scope);
  shown(es.caseFile.checked.channel);
  expect(
    screen.getByLabelText<HTMLTextAreaElement>(es.caseFile.checked.identifier)
      .readOnly,
  ).toBe(true);
  const copied = screen
    .getAllByRole("status")
    .find((status) => status.closest("details"));
  expect(copied?.getAttribute("aria-live")).toBe("polite");
});

it("expediente sin peticiones: no pinta su lista; con salidas, no dice que no las haya y cada botón dice de cuál es", async () => {
  await show(
    open(
      {
        type: "case",
        case: caseOf({
          can_share_again: true,
          recipient: [hidden(1)],
          operations: [
            {
              name: "inicial",
              kind: "initial",
              written: true,
              retryable: true,
            },
          ],
        }),
      },
      "source",
    ),
  );
  await screen.findByRole("heading", { name: es.caseFile.operations.title });
  expect(
    screen.queryByRole("heading", { name: es.caseFile.requests.title }),
  ).toBeNull();
  expect(screen.queryByText(es.caseFile.operations.empty)).toBeNull();
  const retry = screen.getByRole("button", {
    name: es.caseFile.operations.retry,
  });
  const described = document.getElementById(
    retry.getAttribute("aria-describedby") ?? "",
  );
  expect(described?.textContent).toBe(es.caseFile.operations.initial.written);
  // Lo ya autorizado, con su título y lo que supone compartir de nuevo.
  screen.getByRole("heading", { name: es.caseFile.authorized.title });
  shown(es.caseFile.authorized.shareAgainNote);
});

it("expediente: pedir el anterior también se puede mostrar como códigos", async () => {
  const { user } = await show(
    open({
      type: "case",
      case: caseOf({
        lines: [hidden(1), revealed(2, "A", "Dos ficticio")],
        previous: [{ position: 2, status: "eligible", request: 1 }],
      }),
    }),
  );
  await user.click(
    await screen.findByRole("button", { name: es.caseFile.previous.ask }),
  );
  await user.click(screen.getByRole("button", { name: es.confirm.codes }));
  await waitFor(() =>
    expect(requested()).toEqual([
      { type: "request", position: 1, codes: true },
    ]),
  );
});

it("expedientes: la lista sigue ofreciendo lo suyo tras abrir y cerrar la cámara", async () => {
  await show(open(casesOf()));
  fireEvent.click(await screen.findByRole("button", { name: es.cases.scan }));
  await waitFor(() => expect(requested()).toEqual([{ type: "scan_start" }]));
});
