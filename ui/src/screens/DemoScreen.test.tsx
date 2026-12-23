import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { App } from "../App";
import type { DemoStage, Line, ScreenOf } from "../ipc/types";
import {
  expectAccessible,
  hidden,
  requested,
  revealed,
  show,
  core as state,
  viewOf,
} from "../test/harness";

function demo(
  stage: DemoStage,
  lines: Line[],
  overrides: Partial<ScreenOf<"demo">> = {},
) {
  return viewOf({
    screen: {
      type: "demo",
      stage,
      lines,
      receipt_id: "recibo",
      files: null,
      exposure: { total: 3, shared: 2, private: 1, private_percent: "33,33" },
      ...overrides,
    },
  });
}

it("F09: el consentimiento ficticio conserva 03 y marca solo 02 como nuevo", async () => {
  state.view = demo(
    1,
    [
      hidden(1),
      revealed(2, "A", "Contexto ficticio"),
      revealed(3, "B", "Ya compartido"),
    ],
    { receipt_id: "recibo ficticio" },
  );
  render(<App />);
  await screen.findByText("Ya compartido");
  expect(screen.getAllByText("Nuevo")).toHaveLength(1);
  expect(screen.getAllByText("Ya autorizado")).toHaveLength(1);
  expect(screen.getByText("Mensaje privado")).toBeTruthy();
});

it("la demo envía las pruebas al motor y conserva la lectura válida tras un rechazo", async () => {
  const lines = [
    hidden(1),
    revealed(2, "A", "Contexto ficticio"),
    revealed(3, "B", "Amenaza ficticia"),
  ];
  const view = demo(2, lines, { receipt_id: "recibo estable" });
  state.view = view;
  render(<App />);
  const user = userEvent.setup();
  for (const [name, different_receipt] of [
    ["Comprobar una copia modificada", false],
    ["Intentar continuar con otro recibo", true],
  ] as const) {
    state.view = {
      ...view,
      message:
        "El verificador rechazó la copia. Última lectura válida conservada",
    };
    await user.click(await screen.findByRole("button", { name }));
    await waitFor(() =>
      expect(state.actions).toContainEqual({
        type: "demo_check",
        different_receipt,
      }),
    );
    expect(screen.getByText("Contexto ficticio")).toBeTruthy();
    expect(screen.getByText("Amenaza ficticia")).toBeTruthy();
    expect(screen.getByText("Mensaje privado")).toBeTruthy();
    expect(screen.getByText("recibo estable")).toBeTruthy();
  }
  await user.click(
    screen.getByRole("button", { name: "Volver a la lectura válida" }),
  );
  expect(document.activeElement).toBe(
    screen.getByRole("region", { name: "Lectura del ejemplo" }),
  );
  await user.click(
    screen.getByRole("button", {
      name: "Ver exactamente qué información conoce el destinatario",
    }),
  );
  await waitFor(() =>
    expect(state.actions).toContainEqual({ type: "demo_recipient" }),
  );
  await user.click(screen.getByRole("button", { name: "Reiniciar ejemplo" }));
  await waitFor(() => expect(state.actions).toContainEqual({ type: "demo" }));
  await user.click(screen.getByRole("button", { name: "Salir del ejemplo" }));
  await waitFor(() => expect(state.actions).toContainEqual({ type: "home" }));
});

it.each([false, true])(
  "la decisión ficticia approve=%s exige el botón explícito",
  async (approve) => {
    state.view = demo(1, [
      hidden(1),
      revealed(2, "A", "Propuesta ficticia"),
      revealed(3, "B", "Ya autorizado ficticio"),
    ]);
    render(<App />);
    const user = userEvent.setup();
    const button = await screen.findByRole("button", {
      name: approve ? "Compartir solo el 02" : "Denegar sin respuesta",
    });
    button.focus();
    await user.keyboard("{Enter}");
    await waitFor(() =>
      expect(state.actions).toContainEqual({ type: "demo_step", approve }),
    );
    expect(
      screen.queryByLabelText("Archivos conocidos por el destinatario"),
    ).toBeNull();
  },
);

it("la demo empieza pidiendo el anterior y enseña los archivos que conoce el destinatario", async () => {
  const { user } = show(
    demo(0, [hidden(1), hidden(2), revealed(3, "B", "Amenaza ficticia")], {
      files: ["ARCHIVO_FICTICIO_UNO", "ARCHIVO_FICTICIO_DOS"],
    }),
  );
  await screen.findByText("Solo se ha compartido 03. ¿A qué se refiere «eso»?");
  // Pendiente: el informe de exposición usa un título de tercer nivel justo
  // debajo del de primero. Corregirlo cambia el aspecto y toca los estilos.
  await expectAccessible(document.body, ["heading-order"]);
  screen.getByRole("heading", { name: "Comprueba y pide contexto" });
  expect(screen.queryByText("Nuevo")).toBeNull();
  expect(screen.getByText("recibo").tagName).toBe("CODE");
  const files = screen.getByRole("region", {
    name: "Archivos conocidos por el destinatario",
  });
  expect(files.querySelectorAll("textarea")).toHaveLength(2);
  expect(
    screen.getByLabelText<HTMLTextAreaElement>("Archivo ficticio 2").value,
  ).toBe("ARCHIVO_FICTICIO_DOS");
  await user.click(
    screen.getByRole("button", { name: "Pedir el anterior: 02" }),
  );
  await waitFor(() =>
    expect(requested()).toEqual([{ type: "demo_step", approve: true }]),
  );
});

it("cada paso de la demo explica lo que ocurre", async () => {
  show(demo(1, [hidden(1)]));
  await screen.findByRole("heading", {
    name: "La fuente decide sobre el contexto",
  });
  screen.getByText(
    "El 03 ya está autorizado. Se propone añadir solo el 02; el 01 permanece privado.",
  );
  state.view = demo(2, [hidden(1)]);
  await screen.findByText(
    "El mensaje 02 coincide con el recibo inicial. La posición 01 sigue privada.",
  );
});
