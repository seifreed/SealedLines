import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { DemoPhase, Line } from "../ipc/types";
import {
  demoOf,
  expectAccessible,
  hidden,
  requested,
  revealed,
  show,
  core as state,
  viewOf,
  project,
  type ScreenOf,
} from "../test/harness";

function demo(
  phase: DemoPhase,
  lines: Line[],
  overrides: Partial<ScreenOf<"demo">> = {},
) {
  return viewOf({
    screen: demoOf(phase, { lines, receipt_id: "recibo", ...overrides }),
  });
}

it("F09: el consentimiento ficticio conserva 03 y marca solo 02 como nuevo", async () => {
  await show(
    demo(
      "requested",
      [
        hidden(1),
        revealed(2, "A", "Contexto ficticio"),
        revealed(3, "B", "Ya compartido"),
      ],
      { receipt_id: "recibo ficticio" },
    ),
  );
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
  const view = demo("granted", lines, { receipt_id: "recibo estable" });
  await show(view);
  const user = userEvent.setup();
  for (const [name, different_receipt] of [
    ["Comprobar una copia modificada", false],
    ["Intentar continuar con otro recibo", true],
  ] as const) {
    // Lo que el núcleo responderá a la comprobación.
    state.view = {
      ...view,
      notice: { key: "demo_tampered" },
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
  await waitFor(() =>
    expect(state.actions).toContainEqual({
      type: "demo",
      label: "Ejemplo ficticio",
      other_label: "Otro destinatario ficticio",
      texts: [
        "La cita es el martes.",
        "Voy a denunciar el vertido.",
        "Si haces eso, no vuelvas mañana.",
      ],
    }),
  );
  await user.click(screen.getByRole("button", { name: "Salir del ejemplo" }));
  await waitFor(() => expect(state.actions).toContainEqual({ type: "home" }));
});

it.each([false, true])(
  "la decisión ficticia approve=%s se envía con su botón desde el teclado, sin enseñar los archivos mientras se decide",
  async (approve) => {
    await show(
      demo(
        "requested",
        [
          hidden(1),
          revealed(2, "A", "Propuesta ficticia"),
          revealed(3, "B", "Ya autorizado ficticio"),
        ],
        { files: ["inicial-ficticio.slines"] },
      ),
    );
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
  const { user } = await show(
    demo(
      "delivered",
      [hidden(1), hidden(2), revealed(3, "B", "Amenaza ficticia")],
      {
        files: ["ARCHIVO_FICTICIO_UNO", "ARCHIVO_FICTICIO_DOS"],
      },
    ),
  );
  await screen.findByText("Solo se ha compartido 03. ¿A qué se refiere «eso»?");
  await expectAccessible();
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
  await show(demo("requested", [hidden(1)]));
  await screen.findByRole("heading", {
    name: "La fuente decide sobre el contexto",
  });
  screen.getByText(
    "El 03 ya está autorizado. Se propone añadir solo el 02; el 01 permanece privado.",
  );
  await project(demo("granted", [hidden(1)]));
  await screen.findByText(
    "El mensaje 02 coincide con el recibo inicial. La posición 01 sigue privada.",
  );
});

it("ejemplo: las posiciones de sus textos son las del guion que envía el núcleo", async () => {
  const script = { delivered: 7, requested: 6, withheld: [1, 5] };
  await show(demo("delivered", [hidden(1)], { script }));
  await screen.findByText("Solo se ha compartido 07. ¿A qué se refiere «eso»?");
  screen.getByRole("button", { name: "Pedir el anterior: 06" });
  await project(demo("requested", [hidden(1)], { script }));
  await screen.findByText(
    "El 07 ya está autorizado. Se propone añadir solo el 06; 01 y 05 permanecen privados.",
  );
  screen.getByRole("button", { name: "Compartir solo el 06" });
  await project(demo("granted", [hidden(1)], { script }));
  await screen.findByText(
    "El mensaje 06 coincide con el recibo inicial. Las posiciones 01 y 05 siguen privadas.",
  );
});

it("fuera de la decisión, la lectura del ejemplo no lleva las marcas de la fuente", async () => {
  const lines = [
    hidden(1),
    revealed(2, "A", "Contexto ficticio"),
    revealed(3, "B", "Ya compartido"),
  ];
  await show(demo("granted", lines, { authorized: [3] }));
  await screen.findByText("Ya compartido");
  expect(screen.getAllByText("Nuevo")).toHaveLength(1);
  expect(screen.queryByText("Ya autorizado")).toBeNull();
  expect(screen.queryByText("Solo tú")).toBeNull();
});
