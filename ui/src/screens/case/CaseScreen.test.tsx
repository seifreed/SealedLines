import { fireEvent, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { Comparison } from "../../ipc/types";
import {
  caseOf,
  expectAccessible,
  hidden,
  openView as open,
  requested,
  revealed,
  sent,
  show,
  core as state,
} from "../../test/harness";

it.each<[Comparison, string]>([
  [
    "pendiente",
    "El mensaje coincide con el recibo. Falta cotejar el identificador con la fuente.",
  ],
  ["cotejado", "El identificador coincide con el que has introducido."],
  [
    "discrepancia",
    "Los identificadores no coinciden. Se han pausado las peticiones y ampliaciones.",
  ],
])(
  "el cotejo %s permanece visible sin desplegar detalles",
  async (comparison, text) => {
    await show(
      open({
        type: "case",
        case: caseOf({
          receipt_id: "referencia sintética",
          comparison,
          can_exchange: comparison !== "discrepancia",
        }),
      }),
    );
    const result = await screen.findByText(text);
    expect(result.closest("details")).toBeNull();
    expect(
      screen
        .getByRole("region", { name: "Estado del cotejo" })
        .contains(result),
    ).toBe(true);
    expect(
      screen
        .getByLabelText("Identificador recibido por otro canal")
        .closest("details"),
    ).toBeNull();
    expect(
      screen.getByText(
        "Esto no acredita quién escribió el mensaje ni si el chat original estaba completo.",
      ),
    ).toBeTruthy();
    expect(
      screen.getByRole<HTMLButtonElement>("button", {
        name: "Abrir ampliación",
      }).disabled,
    ).toBe(comparison === "discrepancia");
    const user = userEvent.setup();
    screen.getByLabelText("Identificador recibido por otro canal").focus();
    await user.keyboard("referencia{Tab}{Enter}");
    await waitFor(() =>
      expect(state.actions).toContainEqual({
        type: "compare",
        id: "referencia",
      }),
    );
  },
);

it("QR: la petición puede mostrarse como códigos desde su confirmación", async () => {
  await show(
    open({
      type: "case",
      case: caseOf({
        lines: [hidden(1), revealed(2, "A", "Texto ficticio")],
      }),
    }),
  );
  fireEvent.click(
    await screen.findByRole("button", { name: "Pedir este mensaje" }),
  );
  fireEvent.click(screen.getByRole("button", { name: "Mostrar como códigos" }));
  await waitFor(() =>
    expect(sent("request")).toEqual([
      { type: "request", position: 1, codes: true },
    ]),
  );
  // El camino por archivo se conserva.
  fireEvent.click(screen.getByRole("button", { name: "Pedir este mensaje" }));
  fireEvent.click(screen.getByRole("button", { name: "Confirmar" }));
  await waitFor(() =>
    expect(sent("request")[1]).toEqual({
      type: "request",
      position: 1,
      file: "solicitud",
    }),
  );
  fireEvent.click(screen.getByRole("button", { name: "Leer con la cámara" }));
  await waitFor(() => expect(sent("scan_start")).toHaveLength(1));
});

it("lectura: solo se pide el anterior si existe y sigue privado; el identificador escrito se borra al cotejar", async () => {
  const { user } = await show(
    open({
      type: "case",
      case: caseOf({
        lines: [
          revealed(1, "A", "Inicio ficticio"),
          revealed(2, "B", "Segundo ficticio"),
          hidden(3),
          revealed(4, "A", "Cuarto ficticio"),
        ],
        requestable: [3],
        previous: [
          { position: 1, status: "start", request: null },
          { position: 2, status: "visible", request: null },
          { position: 4, status: "eligible", request: 3 },
        ],
        comparison: "cotejado",
      }),
    }),
  );
  await screen.findByText("Cuarto ficticio");
  await expectAccessible();
  const previous = screen.getAllByRole<HTMLButtonElement>("button", {
    name: "Pedir el anterior",
  });
  expect(previous.map((button) => button.disabled)).toEqual([
    true,
    true,
    false,
  ]);
  screen.getByText("Es el inicio del tramo.");
  screen.getByText("El anterior ya es visible.");
  expect(screen.getByText("Contexto de 04").parentElement?.textContent).toBe(
    "Contexto de 04Pedir el anterior",
  );
  await user.click(previous[2] ?? document.body);
  const dialog = screen.getByRole("dialog", { name: "Pedir el anterior a 04" });
  expect(dialog.textContent).toContain(
    "Se solicitará únicamente la posición contigua anterior. «Confirmar» guarda un archivo; también puedes mostrarla como códigos a la cámara de la fuente.",
  );
  await user.click(screen.getByRole("button", { name: "Volver" }));
  expect(screen.queryByRole("dialog")).toBeNull();
  await user.click(previous[2] ?? document.body);
  await user.click(screen.getByRole("button", { name: "Confirmar" }));
  const field = screen.getByLabelText<HTMLInputElement>(
    "Identificador recibido por otro canal",
  );
  expect(screen.getByText("cotejado").tagName).toBe("STRONG");
  expect(
    screen.getByRole<HTMLButtonElement>("button", { name: "Cotejar" }).disabled,
  ).toBe(true);
  await user.type(field, "abc{Enter}");
  await waitFor(() =>
    expect(requested()).toEqual([
      { type: "request", position: 3, file: "solicitud" },
      { type: "compare", id: "abc" },
    ]),
  );
  expect(field.value).toBe("");
});

it("lectura: sin ningún hueco a la vista se sigue pudiendo pedir el anterior a un mensaje visible", async () => {
  const { user } = await show(
    open({
      type: "case",
      case: caseOf({
        lines: [revealed(4, "A", "Cuarto ficticio")],
        requestable: [],
        previous: [{ position: 4, status: "eligible", request: 3 }],
      }),
    }),
  );
  await screen.findByText("Cuarto ficticio");
  expect(
    screen.queryByRole("button", { name: "Pedir este mensaje" }),
  ).toBeNull();
  await user.click(screen.getByRole("button", { name: "Pedir el anterior" }));
  await user.click(screen.getByRole("button", { name: "Confirmar" }));
  await waitFor(() =>
    expect(requested()).toEqual([
      { type: "request", position: 3, file: "solicitud" },
    ]),
  );
});

it("una discrepancia pausa peticiones, ampliaciones y lecturas, y se anuncia como alerta", async () => {
  await show(
    open({
      type: "case",
      case: caseOf({
        lines: [hidden(1), revealed(2, "A", "Texto ficticio")],
        comparison: "discrepancia",
        can_exchange: false,
        requestable: [],
        previous: [{ position: 2, status: "eligible", request: null }],
      }),
    }),
  );
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toContain("Los identificadores no coinciden.");
  for (const name of [
    "Abrir ampliación",
    "Leer con la cámara",
    "Pedir este mensaje",
    "Pedir el anterior",
  ])
    expect(
      screen.getByRole<HTMLButtonElement>("button", { name }).disabled,
    ).toBe(true);
});

it("peticiones locales: se cancelan y se reactivan con confirmación; una satisfecha no ofrece nada", async () => {
  const { user } = await show(
    open({
      type: "case",
      case: caseOf({
        lines: [hidden(1), hidden(2), revealed(3, "A", "Texto ficticio")],
        requests: [
          {
            position: 1,
            state: "pendiente",
            cancellable: true,
            reactivable: false,
          },
          {
            position: 2,
            state: "cancelada",
            cancellable: false,
            reactivable: true,
          },
          {
            position: 3,
            state: "satisfecha",
            cancellable: false,
            reactivable: false,
          },
        ],
      }),
    }),
  );
  await screen.findByRole("heading", { name: "Peticiones locales" });
  expect(
    screen.getByText("Mensaje 03 · satisfecha").parentElement?.textContent,
  ).toBe("Mensaje 03 · satisfecha");
  await user.click(screen.getByRole("button", { name: "Cancelar petición" }));
  expect(
    screen.getByRole("dialog", { name: "Cancelar petición" }).textContent,
  ).toContain(
    "Una respuesta no se incorporará hasta reactivar esta misma petición.",
  );
  await user.click(screen.getByRole("button", { name: "Confirmar" }));
  await user.click(screen.getByRole("button", { name: "Reactivar petición" }));
  expect(
    screen.getByRole("dialog", { name: "Reactivar petición" }).textContent,
  ).toContain(
    "Se conserva el identificador original. Podrás volver a importar su respuesta.",
  );
  expect(
    screen.queryByRole("button", { name: "Mostrar como códigos" }),
  ).toBeNull();
  await user.click(screen.getByRole("button", { name: "Confirmar" }));
  await waitFor(() =>
    expect(requested()).toEqual([
      { type: "cancel_request", position: 1 },
      { type: "reactivate_request", position: 2 },
    ]),
  );
});

it("los permisos llegan decididos: sin ellos no se ofrece pedir, cancelar ni reactivar", async () => {
  await show(
    open({
      type: "case",
      case: caseOf({
        lines: [hidden(1), hidden(2), revealed(3, "A", "Texto ficticio")],
        requests: [
          {
            position: 1,
            state: "pendiente",
            cancellable: false,
            reactivable: false,
          },
          {
            position: 2,
            state: "cancelada",
            cancellable: false,
            reactivable: false,
          },
        ],
        // El núcleo solo admite pedir el primero: el segundo está cancelado.
        requestable: [1],
        previous: [{ position: 3, status: "eligible", request: null }],
      }),
    }),
  );
  await screen.findByRole("heading", { name: "Peticiones locales" });
  expect(
    screen
      .getAllByRole<HTMLButtonElement>("button", { name: "Pedir este mensaje" })
      .map((button) => button.disabled),
  ).toEqual([false, true]);
  expect(
    screen.getByRole<HTMLButtonElement>("button", { name: "Pedir el anterior" })
      .disabled,
  ).toBe(true);
  expect(
    screen.queryByRole("button", { name: "Cancelar petición" }),
  ).toBeNull();
  expect(
    screen.queryByRole("button", { name: "Reactivar petición" }),
  ).toBeNull();
});
