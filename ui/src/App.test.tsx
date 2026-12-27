import {
  act,
  fireEvent,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import {
  casesOf,
  caseOf,
  emit,
  expectAccessible,
  openView,
  previewOf,
  revealed,
  show,
  core as state,
  project,
  settled,
  viewOf,
} from "./test/harness";

const draft = openView(
  { type: "draft", lines: [revealed(1, "A", "Mensaje sintético")] },
  "source",
);

it("V24: el tamaño cambia con la API nativa y un fallo conserva la acción", async () => {
  await show();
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

it("V22: cubrir retira el contenido del DOM", async () => {
  await show(
    openView({
      type: "case",
      case: caseOf({
        receipt_id: "id",
        lines: [revealed(3, "B", "MARCADOR_SOLO_VISIBLE")],
      }),
    }),
  );
  await screen.findByText("MARCADOR_SOLO_VISIBLE");
  emit("privacy-cover");
  expect(screen.queryByText("MARCADOR_SOLO_VISIBLE")).toBeNull();
});

it("V22: la vista cubierta es accesible y solo se descubre cuando el núcleo responde", async () => {
  await show(draft);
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

/**
 * El núcleo retiene cada respuesta hasta que la prueba llama a `respond`, que
 * las suelta todas: también la de un sondeo que se hubiera cruzado y la de
 * la pregunta que esperaba detrás de él.
 */
function slowCore() {
  const waiting: (() => void)[] = [];
  state.latency = () =>
    new Promise((resolve) => {
      waiting.push(resolve);
    });
  return async () => {
    while (waiting.length > 0) {
      for (const answer of waiting.splice(0)) answer();
      await settled();
    }
  };
}

const MARKER = "MARCADOR_SOLO_VISIBLE";
const marked = openView({
  type: "case",
  case: caseOf({ label: "RÓTULO_FICTICIO", lines: [revealed(3, "B", MARKER)] }),
});

/** Nada del expediente está en el documento. */
function expectCovered() {
  screen.getByRole("heading", { name: "Vista cubierta" });
  expect(document.body.textContent).not.toContain(MARKER);
  expect(document.body.textContent).not.toContain("RÓTULO_FICTICIO");
}

it.each([
  [
    "la ventana pierde el foco",
    () => fireEvent.blur(window),
    () => fireEvent.focus(window),
  ],
  [
    "el núcleo pide cubrir",
    () => {
      emit("privacy-cover");
    },
    () => {
      emit("privacy-focus");
    },
  ],
])(
  "V22: si %s otra vez mientras el núcleo responde, la vista sigue cubierta",
  async (_, cover, focus) => {
    await show(marked);
    await screen.findByText(MARKER);
    cover();
    const respond = slowCore();
    focus();
    await settled();
    cover();
    await respond();
    expectCovered();
    // Con el foco de vuelta se pregunta otra vez, y esa respuesta sí descubre.
    focus();
    await settled();
    expectCovered();
    await respond();
    await screen.findByText(MARKER);
  },
);

it.each(["privacy-cover", "privacy-lock"] as const)(
  "V22: con %s el contenido sale del documento antes de devolver el control",
  async (name) => {
    await show(marked);
    await screen.findByText(MARKER);
    // Dentro de `act` nada se pinta hasta salir, salvo lo que se pinta en el acto.
    act(() => {
      state.listeners.get(name)?.();
      expect(document.body.textContent).not.toContain(MARKER);
      expect(document.body.textContent).not.toContain("RÓTULO_FICTICIO");
    });
  },
);

it("V22: con la vista cubierta y el núcleo sin responder, el pánico sigue al alcance", async () => {
  const { user } = await show(marked);
  await screen.findByText(MARKER);
  emit("privacy-cover");
  // El núcleo no responde: se pide descubrir la vista y sigue cubierta.
  state.rejection = "Fallo ficticio";
  await user.click(screen.getByRole("button", { name: "Volver a esta vista" }));
  await waitFor(() =>
    expect(state.calls).toContainEqual([
      "report_ui_error",
      { kind: "ipc_rejected" },
    ]),
  );
  expectCovered();
  await user.click(screen.getByRole("button", { name: "Borrado de pánico" }));
  const dialog = screen.getByRole("dialog", { name: "Borrado de pánico" });
  expectCovered();
  await expectAccessible();
  state.rejection = undefined;
  await user.click(
    within(dialog).getByLabelText("Entiendo que se borrará para siempre."),
  );
  await user.click(
    within(dialog).getByRole("button", { name: "Borrar los dos almacenes" }),
  );
  await waitFor(() =>
    expect(state.actions).toContainEqual({
      type: "panic",
      scope: "all",
      confirmed: true,
    }),
  );
  expect(screen.queryByRole("dialog")).toBeNull();
});

it("V22: cubrir cierra el diálogo abierto y descubrir no lo devuelve", async () => {
  const { user } = await show(openView({ type: "case", case: caseOf() }));
  await user.click(
    await screen.findByRole("button", { name: "Pedir este mensaje" }),
  );
  screen.getByRole("dialog", { name: "Pedir el mensaje 01" });
  emit("privacy-cover");
  expect(screen.queryByRole("dialog")).toBeNull();
  emit("privacy-focus");
  await screen.findByRole("button", { name: "Pedir este mensaje" });
  expect(screen.queryByRole("dialog")).toBeNull();
});

it("V24: un segundo cambio de tamaño no se pide mientras el primero espera respuesta", async () => {
  const { user } = await show();
  let answer: () => void = () => undefined;
  state.zoom.mockImplementationOnce(
    () =>
      new Promise((resolve) => {
        answer = resolve;
      }),
  );
  const zoom = screen.getByRole("button", { name: "Ampliar al 200 %" });
  await user.click(zoom);
  await user.click(zoom);
  expect(state.zoom).toHaveBeenCalledExactlyOnceWith(2);
  await act(async () => {
    answer();
    await Promise.resolve();
  });
  await user.click(
    await screen.findByRole("button", { name: "Volver al 100 %" }),
  );
  expect(state.zoom).toHaveBeenLastCalledWith(1);
});

it("V22: la cubierta conserva lo marcado; revisar la entrega lo descarta y bloquear borra lo escrito", async () => {
  await show(draft);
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
  // Revisar la entrega y volver descarta la selección, pero no la etiqueta:
  // el borrador sigue siendo el mismo.
  await project(openView({ type: "preview", preview: previewOf() }, "source"));
  await screen.findByRole("heading", { name: "Lo que podrá leer" });
  await project(draft);
  expect((await screen.findByRole<HTMLInputElement>("checkbox")).checked).toBe(
    false,
  );
  expect(screen.getByLabelText<HTMLInputElement>(label).value).toBe(
    "Redacción A",
  );
  // El bloqueo del núcleo borra también la etiqueta.
  emit("privacy-lock");
  await screen.findByText("Almacén bloqueado. Vuelve a elegir el modo.");
  // El núcleo responde bloqueado; después la persona vuelve a abrir.
  await project(viewOf());
  await project(draft);
  expect(await screen.findByLabelText<HTMLInputElement>(label)).toHaveProperty(
    "value",
    "",
  );
});

it("los diálogos no sobreviven a un cambio de pantalla ni a la pérdida de foco", async () => {
  const { user } = await show(openView(casesOf()));
  await user.click(
    await screen.findByRole("button", { name: "Borrado de pánico" }),
  );
  screen.getByRole("dialog", { name: "Borrado de pánico" });
  await project(openView({ type: "case", case: caseOf() }));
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
  const { user } = await show(openView(casesOf()));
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
  vi.useFakeTimers();
  try {
    const sentinel = "Centinela 7421: texto de una conversación";
    state.rejection = new Error(sentinel);
    await show();
    screen.getByText(
      "No se pudo completar la operación. Vuelve a abrir el almacén.",
    );
    const reports = state.calls.filter(([command]) => command !== "dispatch");
    expect(reports).toEqual([["report_ui_error", { kind: "ipc_rejected" }]]);
    expect(JSON.stringify(state.calls)).not.toContain("Centinela");
    expect(document.body.textContent).not.toContain("Centinela");
  } finally {
    vi.useRealTimers();
  }
});

it("una operación correcta no notifica nada", async () => {
  await show();
  await screen.findByText("Da el contexto.", { exact: false });
  expect(state.calls.length).toBeGreaterThan(0);
  expect(state.calls.every(([command]) => command === "dispatch")).toBe(true);
});
