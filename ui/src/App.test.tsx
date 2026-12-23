import {
  act,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import { App, Lines, ExposureReport } from "./App";
import { resetReports } from "./report";
import type { Action, Comparison, View } from "./types";
const state = vi.hoisted(() => ({
  view: null as View | null,
  actions: [] as Action[],
  calls: [] as [string, unknown][],
  rejection: undefined as unknown,
  listeners: new Map<string, () => void>(),
  zoom: vi.fn<(scale: number) => Promise<void>>(),
}));
vi.mock("@tauri-apps/api/webview", () => ({
  getCurrentWebview: () => ({ setZoom: state.zoom }),
}));
vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async (command: string, args: { action: Action }) => {
    state.calls.push([command, args]);
    if (command !== "dispatch") return undefined;
    if (state.rejection !== undefined) throw state.rejection;
    state.actions.push(args.action);
    return state.view;
  }),
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async (name: string, callback: () => void) => {
    state.listeners.set(name, callback);
    return () => state.listeners.delete(name);
  }),
}));
beforeEach(() => {
  resetReports();
  state.actions = [];
  state.calls = [];
  state.rejection = undefined;
  state.zoom.mockReset().mockResolvedValue(undefined);
  state.listeners.clear();
  state.view = {
    mode: null,
    locked: true,
    screen: { type: "home" },
    message: "",
    error: null,
    error_code: null,
  };
});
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
it("V23 V24: un hueco solo contiene posición y estado privado", () => {
  render(
    <Lines
      lines={[
        { kind: "private", position: 1 },
        {
          kind: "revealed",
          position: 3,
          alias: "B",
          text: "<b>Texto literal</b> https://invalid.test",
        },
      ]}
    />,
  );
  const rows = screen.getAllByRole("listitem");
  expect(rows[0]?.textContent).toBe("01Mensaje privado");
  expect(rows[0]?.querySelector("[title],input,textarea")).toBeNull();
  expect(screen.queryByRole("link")).toBeNull();
  expect(
    screen.getByText("<b>Texto literal</b> https://invalid.test"),
  ).toBeTruthy();
  expect(document.querySelector("b")).toBeNull();
});
it("inicio ofrece ambos modos y ejemplo ficticio", async () => {
  render(<App />);
  await screen.findByText("Da el contexto.", { exact: false });
  fireEvent.click(screen.getByRole("button", { name: "Preparar una entrega" }));
  await waitFor(() =>
    expect(state.actions).toContainEqual({
      type: "select_mode",
      mode: "source",
    }),
  );
  expect(
    screen.getByRole("button", {
      name: "Probar con una conversación ficticia",
    }),
  ).toBeTruthy();
});
it("F03: ninguna posición está marcada y no se exporta sin selección", async () => {
  state.view = {
    mode: "source",
    locked: false,
    screen: {
      type: "draft",
      lines: [
        {
          kind: "revealed",
          position: 1,
          alias: "A",
          text: "Mensaje sintético",
        },
      ],
    },
    message: "",
    error: null,
    error_code: null,
  };
  render(<App />);
  const check = await screen.findByRole("checkbox");
  expect((check as HTMLInputElement).checked).toBe(false);
  const preview = screen.getByRole("button", {
    name: "Ver como destinatario",
  }) as HTMLButtonElement;
  expect(preview.disabled).toBe(true);
  fireEvent.change(screen.getByLabelText("Etiqueta privada del destinatario"), {
    target: { value: "Redacción A" },
  });
  check.focus();
  await userEvent.setup().keyboard(" ");
  expect(preview.disabled).toBe(false);
  fireEvent.click(preview);
  await waitFor(() =>
    expect(state.actions).toContainEqual({
      type: "preview_initial",
      label: "Redacción A",
      slots: [1],
    }),
  );
});
it("V17: compartir todo requiere confirmación adicional", async () => {
  state.view = {
    mode: "source",
    locked: false,
    screen: {
      type: "preview",
      preview: {
        exposure: null,
        id: "ticket",
        purpose: "initial",
        receipt_id: "public",
        label: "Destino",
        lines: [],
        cumulative: [],
        positions: [1],
        all_visible: true,
        previously_denied: false,
      },
    },
    message: "",
    error: null,
    error_code: null,
  };
  render(<App />);
  const button = await screen.findByRole("button", {
    name: "Confirmar y elegir dónde guardar",
  });
  expect((button as HTMLButtonElement).disabled).toBe(true);
  fireEvent.click(screen.getByRole("checkbox"));
  fireEvent.click(button);
  await waitFor(() =>
    expect(state.actions).toContainEqual({
      type: "commit",
      preview_id: "ticket",
      confirm_all: true,
    }),
  );
});
it("V22: cubrir y bloquear retiran el contenido del DOM", async () => {
  state.view = {
    mode: "viewer",
    locked: false,
    screen: {
      type: "case",
      case: {
        receipt_id: "id",
        label: null,
        lines: [
          {
            kind: "revealed",
            position: 3,
            alias: "B",
            text: "MARCADOR_SOLO_VISIBLE",
          },
        ],
        authorized: [],
        comparison: "pendiente",
        requests: [],
        operations: [],
        new_positions: [],
      },
    },
    message: "",
    error: null,
    error_code: null,
  };
  render(<App />);
  await screen.findByText("MARCADOR_SOLO_VISIBLE");
  act(() => state.listeners.get("privacy-cover")?.());
  expect(screen.queryByText("MARCADOR_SOLO_VISIBLE")).toBeNull();
  act(() => state.listeners.get("privacy-lock")?.());
  expect(screen.queryByText("MARCADOR_SOLO_VISIBLE")).toBeNull();
});
it("F05: una previsualización de entrega no muestra cuerpos ni alias", async () => {
  state.view = {
    mode: "viewer",
    locked: false,
    screen: {
      type: "preview",
      preview: {
        exposure: null,
        id: "ticket",
        purpose: "delivery",
        receipt_id: "public",
        label: null,
        lines: [],
        cumulative: [],
        positions: [3],
        all_visible: false,
        previously_denied: false,
      },
    },
    message: "",
    error: null,
    error_code: null,
  };
  render(<App />);
  await screen.findByRole("button", { name: "Guardar y mostrar mensajes" });
  expect(screen.queryByLabelText("Mensajes")).toBeNull();
});
it("F01: un archivo no reconocido explica qué se esperaba y que nada se guardó", async () => {
  state.view = {
    mode: "source",
    locked: false,
    screen: { type: "cases", page: 0, cases: [] },
    message: "",
    error: "El archivo no tiene el formato de una conversación exportada",
    error_code: "IMP_HEADER",
  };
  const { container } = render(<App />);
  await screen.findByRole("heading", {
    name: "No hemos podido leer este archivo",
  });
  expect(screen.getByRole("alert").textContent).not.toContain("IMP_");
  expect(container.textContent).not.toContain("IMP_HEADER");
  screen.getByText(/No reconocemos este archivo como una conversación/);
  screen.getByText(/elige la opción sin archivos multimedia/);
  screen.getByText(/result\.json/, { selector: "p" });
  screen.getByText("No se ha guardado nada.");
  screen.getByRole("button", { name: "Importar conversación" });
  const results = await axe.run(container);
  expect(results.violations).toEqual([]);
});
it("F01: un fallo que no es de lectura no muestra la ayuda de exportación", async () => {
  state.view = {
    mode: "source",
    locked: false,
    screen: { type: "cases", page: 0, cases: [] },
    message: "",
    error: "El tramo cruza un evento",
    error_code: "IMP_BARRIER",
  };
  render(<App />);
  await screen.findByRole("alert");
  expect(
    screen.queryByRole("heading", {
      name: "No hemos podido leer este archivo",
    }),
  ).toBeNull();
});
it("F01: el orden de día y mes se pregunta y no se revisa hasta elegir", async () => {
  const row = {
    record: 1,
    first_line: 1,
    last_line: 1,
    header: "3/4/26, 9:15 - ",
    label: "Iris",
    text: "Texto ficticio",
    barrier: false,
    warnings: [],
    truncated: false,
  };
  state.view = {
    mode: "source",
    locked: false,
    screen: {
      type: "import",
      page: 0,
      total: 1,
      profile: "android",
      date_order: null,
      date_by_person: false,
      date_question: [3, 4],
      rows: [row],
    },
    message: "",
    error: null,
    error_code: null,
  };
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
  state.view = {
    mode: "source",
    locked: false,
    screen: {
      type: "import",
      page: 0,
      total: 1,
      profile: "telegram",
      date_order: "year_first",
      date_by_person: false,
      date_question: null,
      rows: [
        {
          record: 1,
          first_line: 1,
          last_line: 1,
          header: "2026-12-21T09:15:00",
          label: "Iris",
          text: "Texto ficticio",
          barrier: false,
          warnings: [],
          truncated: false,
        },
      ],
    },
    message: "",
    error: null,
    error_code: null,
  };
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
it("V24: estructura accesible automática de la pantalla inicial", async () => {
  render(<App />);
  await screen.findByRole("button", { name: "Preparar una entrega" });
  const result = await axe.run(document.body, {
    rules: { "color-contrast": { enabled: false } },
  });
  expect(result.violations.map((v) => v.id)).toEqual([]);
});
it("F09: el consentimiento ficticio conserva 03 y marca solo 02 como nuevo", async () => {
  state.view = {
    mode: null,
    locked: true,
    screen: {
      type: "demo",
      receipt_id: "recibo ficticio",
      exposure: { total: 3, shared: 2, private: 1, private_percent: "33,33" },
      files: null,
      stage: 1,
      lines: [
        { kind: "private", position: 1 },
        {
          kind: "revealed",
          position: 2,
          alias: "A",
          text: "Contexto ficticio",
        },
        { kind: "revealed", position: 3, alias: "B", text: "Ya compartido" },
      ],
    },
    message: "",
    error: null,
    error_code: null,
  };
  render(<App />);
  await screen.findByText("Ya compartido");
  expect(screen.getAllByText("Nuevo")).toHaveLength(1);
  expect(screen.getAllByText("Ya autorizado")).toHaveLength(1);
  expect(screen.getByText("Mensaje privado")).toBeTruthy();
});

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
    state.view = {
      mode: "viewer",
      locked: false,
      message: "",
      error: null,
      error_code: null,
      screen: {
        type: "case",
        case: {
          receipt_id: "referencia sintética",
          label: null,
          lines: [{ kind: "private", position: 1 }],
          authorized: [],
          comparison,
          requests: [],
          operations: [],
          new_positions: [],
        },
      },
    };
    render(<App />);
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
    expect(screen.queryByText("Lectura comprobada")).toBeNull();
    expect(
      (
        screen.getByRole("button", {
          name: "Abrir ampliación",
        }) as HTMLButtonElement
      ).disabled,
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

it("informe de exposición: porcentaje de huecos y aviso de cuerpos", () => {
  render(
    <ExposureReport
      report={{ total: 256, shared: 3, private: 253, private_percent: "98,83" }}
    />,
  );
  expect(screen.getByText("98,83 %")).toBeTruthy();
  expect(screen.getByText("253")).toBeTruthy();
  expect(screen.getByText(/no una medida de anonimato/)).toBeTruthy();
});
it("la demo envía las pruebas al motor y conserva la lectura válida tras un rechazo", async () => {
  const lines = [
    { kind: "private" as const, position: 1 },
    {
      kind: "revealed" as const,
      position: 2,
      alias: "A",
      text: "Contexto ficticio",
    },
    {
      kind: "revealed" as const,
      position: 3,
      alias: "B",
      text: "Amenaza ficticia",
    },
  ];
  state.view = {
    mode: null,
    locked: true,
    message: "",
    error: null,
    error_code: null,
    screen: {
      type: "demo",
      stage: 2,
      lines,
      receipt_id: "recibo estable",
      files: null,
      exposure: { total: 3, shared: 2, private: 1, private_percent: "33,33" },
    },
  };
  render(<App />);
  const user = userEvent.setup();
  for (const [name, different_receipt] of [
    ["Comprobar una copia modificada", false],
    ["Intentar continuar con otro recibo", true],
  ] as const) {
    state.view = {
      ...state.view!,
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
    state.view = {
      mode: null,
      locked: true,
      message: "",
      error: null,
      error_code: null,
      screen: {
        type: "demo",
        stage: 1,
        receipt_id: "recibo",
        files: null,
        exposure: { total: 3, shared: 2, private: 1, private_percent: "33,33" },
        lines: [
          { kind: "private", position: 1 },
          {
            kind: "revealed",
            position: 2,
            alias: "A",
            text: "Propuesta ficticia",
          },
          {
            kind: "revealed",
            position: 3,
            alias: "B",
            text: "Ya autorizado ficticio",
          },
        ],
      },
    };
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
