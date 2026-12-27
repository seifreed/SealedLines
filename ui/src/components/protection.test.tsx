import {
  act,
  fireEvent,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import {
  casesOf,
  core,
  emit,
  expectAccessible,
  importOf,
  openView,
  project,
  requested as sent,
  settled,
  show,
  viewOf,
  type View,
} from "../test/harness";

/** Pinta la aplicación sobre una proyección sintética y da su teclado. */
async function open(view: Partial<View>) {
  return (await show(viewOf(view))).user;
}
it("pánico: desde el bloqueo exige confirmar y se maneja con teclado", async () => {
  const user = await open({
    mode: "source",
    screen: { type: "unlock", exists: true },
  });
  const opener = await screen.findByRole("button", {
    name: "Borrado de pánico",
  });
  opener.focus();
  await user.keyboard("{Enter}");
  const dialog = screen.getByRole("dialog", { name: "Borrado de pánico" });
  expect(dialog.textContent).toContain("No se puede deshacer");
  expect(dialog.textContent).toContain("no forense");
  const current = screen.getByRole("button", {
    name: "Borrar solo «Preparar una entrega»",
  });
  const all = screen.getByRole("button", { name: "Borrar los dos almacenes" });
  expect(current).toHaveProperty("disabled", true);
  expect(all).toHaveProperty("disabled", true);
  await expectAccessible();

  // Escape cancela sin enviar nada y devuelve el foco, que estaba dentro.
  expect(dialog.contains(document.activeElement)).toBe(true);
  fireEvent(dialog, new Event("cancel", { cancelable: true }));
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(document.activeElement).toBe(opener);
  expect(sent()).toEqual([]);

  await user.keyboard("{Enter}");
  screen
    .getByRole("checkbox", {
      name: "Entiendo que se borrará para siempre.",
    })
    .focus();
  await user.keyboard(" ");
  screen
    .getByRole("button", { name: "Borrar solo «Preparar una entrega»" })
    .focus();
  await user.keyboard("{Enter}");
  await waitFor(() =>
    expect(sent()).toEqual([
      { type: "panic", scope: "current", confirmed: true },
    ]),
  );
  expect(screen.queryByRole("dialog")).toBeNull();
});
it("pánico: sin modo elegido solo ofrece borrar los dos almacenes", async () => {
  const user = await open({});
  await user.click(
    await screen.findByRole("button", { name: "Borrado de pánico" }),
  );
  expect(screen.queryByRole("button", { name: /Borrar solo/ })).toBeNull();
  await user.click(screen.getByRole("button", { name: "Volver sin borrar" }));
  expect(screen.queryByRole("dialog")).toBeNull();
  await user.click(screen.getByRole("button", { name: "Borrado de pánico" }));
  await user.click(screen.getByRole("checkbox"));
  await user.click(
    screen.getByRole("button", { name: "Borrar los dos almacenes" }),
  );
  await waitFor(() =>
    expect(sent()).toEqual([{ type: "panic", scope: "all", confirmed: true }]),
  );
});
const UNFINISHED =
  "Hay un borrado de pánico sin completar: lo que pediste destruir puede seguir en este equipo. Repite el borrado";

/** Abre el diálogo de pánico y marca que se entiende lo que se borra. */
async function readyToWipe(user: Awaited<ReturnType<typeof open>>) {
  await user.click(
    await screen.findByRole("button", { name: "Borrado de pánico" }),
  );
  await user.click(screen.getByRole("checkbox"));
  return screen.getByRole("button", { name: "Borrar los dos almacenes" });
}

it("pánico: un borrado sin completar se dice con su motivo y sigue a la vista en las consultas", async () => {
  const user = await open({ mode: "viewer", locked: false, screen: casesOf() });
  const unfinished = viewOf({ notice: { key: "wipe_unfinished" } });
  core.view = {
    ...unfinished,
    error: { key: "vault_busy" },
    error_code: "VAULT_LOCKED",
  };
  await user.click(await readyToWipe(user));
  await screen.findByText(UNFINISHED);
  expect(screen.getByRole("alert").textContent).toContain(
    "El almacén está abierto en otra sesión",
  );
  // La consulta siguiente ya no trae el motivo, pero sí el aviso.
  await project(unfinished);
  expect(screen.getByRole("status").textContent).toBe(UNFINISHED);
  await expectAccessible();
});

it("pánico: un borrado sin completar se dice aunque el núcleo bloquee antes de responder", async () => {
  const user = await open({ mode: "viewer", locked: false, screen: casesOf() });
  let answer: (view: View) => void = () => undefined;
  // Lo que el núcleo dice desde que el borrado falló, lo pida quien lo pida.
  const unfinished = viewOf({ notice: { key: "wipe_unfinished" } });
  core.answer = (action) =>
    action.type === "panic"
      ? new Promise<View>((resolve) => (answer = resolve))
      : Promise.resolve(unfinished);
  // Sin el teclado ficticio, que esperaría a que el núcleo respondiera.
  fireEvent.click(await readyToWipe(user));
  await settled();
  expect(sent()).toEqual([{ type: "panic", scope: "all", confirmed: true }]);
  // La sesión se revoca mientras el borrado sobrescribe archivos: la
  // interfaz vacía la pantalla y descarta la respuesta que está en curso.
  emit("privacy-lock");
  expect(screen.getByRole("status").textContent).toBe(
    "Almacén bloqueado. Vuelve a elegir el modo.",
  );
  await act(() => {
    answer({
      ...unfinished,
      error: { key: "vault_busy" },
      error_code: "VAULT_LOCKED",
    });
    return Promise.resolve();
  });
  await settled();
  expect(screen.queryByRole("alert")).toBeNull();
  expect(screen.getByRole("status").textContent).not.toBe(UNFINISHED);
  // La consulta siguiente lo trae, y se pinta aunque la vista esté retirada.
  emit("vault-status");
  await settled();
  expect(screen.getByRole("status").textContent).toBe(UNFINISHED);
});

it("coacción: solo con el almacén abierto, explica las consecuencias y no retiene las frases", async () => {
  const user = await open({
    mode: "viewer",
    locked: false,
    screen: casesOf(),
  });
  await user.click(
    await screen.findByRole("button", { name: "Frase de coacción" }),
  );
  const dialog = screen.getByRole("dialog", { name: "Frase de coacción" });
  expect(dialog.textContent).toContain("No hay aviso ni marcha atrás");
  expect(dialog.textContent).toContain("ya copió el almacén");
  await expectAccessible();
  await user.type(
    screen.getByLabelText("Tu frase actual de este almacén"),
    "frase real sintética",
  );
  await user.type(
    screen.getByLabelText("Frase de coacción (distinta de la tuya)"),
    "frase de coacción sintética",
  );
  await user.type(
    screen.getByLabelText("Repite la frase de coacción"),
    "frase de coacción sintética{Enter}",
  );
  await waitFor(() =>
    expect(sent()).toEqual([
      {
        type: "set_duress",
        current: "frase real sintética",
        phrase: "frase de coacción sintética",
        confirmation: "frase de coacción sintética",
      },
    ]),
  );
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(document.body.innerHTML).not.toContain("sintética");

  // Al reabrir, los campos están vacíos.
  await user.click(screen.getByRole("button", { name: "Frase de coacción" }));
  expect(
    screen.getByLabelText("Tu frase actual de este almacén"),
  ).toHaveProperty("value", "");
});

const CURRENT = "Tu frase actual de este almacén";
const PHRASE = "Frase de coacción (distinta de la tuya)";
const CONFIRMATION = "Repite la frase de coacción";
const REAL = "frase real sintética";
const COERCED = "frase de coacción sintética";

/** Almacén abierto en la lista de expedientes, con el diálogo de coacción. */
async function openDuress() {
  const user = await open({ mode: "viewer", locked: false, screen: casesOf() });
  await user.click(
    await screen.findByRole("button", { name: "Frase de coacción" }),
  );
  return user;
}

/** Lo escrito en los tres campos del diálogo, en orden. */
const written = () =>
  [CURRENT, PHRASE, CONFIRMATION].map(
    (label) => screen.getByLabelText<HTMLInputElement>(label).value,
  );

/** Escribe las tres frases sin enviar el formulario. */
async function typePhrases(
  user: Awaited<ReturnType<typeof openDuress>>,
  current = REAL,
  phrase = COERCED,
) {
  await user.type(screen.getByLabelText(CURRENT), current);
  await user.type(screen.getByLabelText(PHRASE), phrase);
  await user.type(screen.getByLabelText(CONFIRMATION), phrase);
}

/** Ninguna frase queda en el documento: ni en un campo ni en su marcado. */
function expectNoPhrases() {
  expect(document.body.innerHTML).not.toContain("sintética");
  for (const input of document.querySelectorAll("input"))
    expect(input.value).not.toContain("sintética");
}

it("coacción: quitarla pide confirmación y se maneja con teclado", async () => {
  const user = await openDuress();
  await typePhrases(user);
  screen.getByRole("button", { name: "Quitar la frase de coacción" }).focus();
  await user.keyboard("{Enter}");
  // Se pregunta antes de enviar nada, y lo escrito ya no está.
  const confirm = screen.getByRole("dialog", {
    name: "Quitar la frase de coacción",
  });
  expect(screen.getAllByRole("dialog")).toEqual([confirm]);
  expect(confirm.textContent).toContain("dejará de funcionar");
  expect(confirm.textContent).toContain("no indica si había una");
  expectNoPhrases();
  expect(sent()).toEqual([]);
  await expectAccessible();

  // Volver, con el teclado o con Escape, no quita nada.
  within(confirm).getByRole("button", { name: "Volver" }).focus();
  await user.keyboard("{Enter}");
  expect(screen.queryByRole("dialog")).toBeNull();
  await user.click(screen.getByRole("button", { name: "Frase de coacción" }));
  expect(written()).toEqual(["", "", ""]);
  await user.click(
    screen.getByRole("button", { name: "Quitar la frase de coacción" }),
  );
  fireEvent(
    screen.getByRole("dialog", { name: "Quitar la frase de coacción" }),
    new Event("cancel", { cancelable: true }),
  );
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(sent()).toEqual([]);

  // Solo confirmar la quita.
  await user.click(screen.getByRole("button", { name: "Frase de coacción" }));
  await user.click(
    screen.getByRole("button", { name: "Quitar la frase de coacción" }),
  );
  screen.getByRole("button", { name: "Confirmar" }).focus();
  await user.keyboard("{Enter}");
  await waitFor(() => expect(sent()).toEqual([{ type: "clear_duress" }]));
  expect(screen.queryByRole("dialog")).toBeNull();
});

it("coacción: un rechazo se lee en el diálogo, retira la frase del almacén y conserva la nueva", async () => {
  const user = await openDuress();
  const opened = openView(casesOf());
  core.view = { ...opened, error: { key: "duress_current" } };
  await typePhrases(user, "frase equivocada sintética");
  await user.keyboard("{Enter}");
  const dialog = await screen.findByRole("dialog", {
    name: "Frase de coacción",
  });
  const alert = await within(dialog).findByRole("alert");
  expect(alert.textContent).toBe("La frase actual del almacén no es correcta");
  // Solo hay que volver a escribir la frase del almacén, y el foco está ahí.
  expect(written()).toEqual(["", COERCED, COERCED]);
  expect(document.activeElement).toBe(screen.getByLabelText(CURRENT));
  await expectAccessible();

  // El reintento envía la nueva tal como estaba; al aceptarla, todo se vacía.
  core.view = opened;
  await user.keyboard(`${REAL}{Enter}`);
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(sent()).toEqual([
    {
      type: "set_duress",
      current: "frase equivocada sintética",
      phrase: COERCED,
      confirmation: COERCED,
    },
    {
      type: "set_duress",
      current: REAL,
      phrase: COERCED,
      confirmation: COERCED,
    },
  ]);
  expectNoPhrases();
  await user.click(screen.getByRole("button", { name: "Frase de coacción" }));
  expect(written()).toEqual(["", "", ""]);
  expect(within(screen.getByRole("dialog")).queryByRole("alert")).toBeNull();
});

it("coacción: si la nueva repite la frase del almacén, un rechazo no conserva ninguna", async () => {
  const user = await openDuress();
  core.view = { ...openView(casesOf()), error: { key: "duress_same" } };
  await typePhrases(user, REAL, REAL);
  await user.keyboard("{Enter}");
  const alert = await within(screen.getByRole("dialog")).findByRole("alert");
  expect(alert.textContent).toContain("debe ser distinta");
  expect(written()).toEqual(["", "", ""]);
  expectNoPhrases();
});

it("coacción: si la repetición es la frase del almacén, un rechazo tampoco conserva ninguna", async () => {
  const user = await openDuress();
  core.view = { ...openView(casesOf()), error: { key: "duress_write" } };
  // La nueva es distinta; quien se equivoca al repetirla escribe la suya.
  await user.type(screen.getByLabelText(CURRENT), REAL);
  await user.type(screen.getByLabelText(PHRASE), COERCED);
  await user.type(screen.getByLabelText(CONFIRMATION), REAL);
  await user.keyboard("{Enter}");
  await within(screen.getByRole("dialog")).findByRole("alert");
  expect(written()).toEqual(["", "", ""]);
  expectNoPhrases();
});

it("coacción: si llega el bloqueo sin cambiar de pantalla, el diálogo y sus frases salen del documento", async () => {
  const user = await openDuress();
  await typePhrases(user);
  // El núcleo ha bloqueado y proyecta la misma pantalla: nada más lo cierra.
  await project(viewOf({ mode: "viewer", locked: true, screen: casesOf() }));
  expect(screen.queryByRole("dialog")).toBeNull();
  expectNoPhrases();
});

it("coacción: si el núcleo no responde, el diálogo sigue abierto, lo dice y no conserva ninguna frase", async () => {
  const user = await openDuress();
  await typePhrases(user);
  core.rejection = "Fallo ficticio";
  await user.keyboard("{Enter}");
  const dialog = screen.getByRole("dialog", { name: "Frase de coacción" });
  const alert = await within(dialog).findByRole("alert");
  // El texto propio de la interfaz, no el motivo de un rechazo del adaptador.
  expect(alert.textContent).toBe(
    "No se pudo completar la operación. Vuelve a abrir el almacén.",
  );
  expect(alert.textContent).not.toContain("Fallo ficticio");
  expect(written()).toEqual(["", "", ""]);
  expectNoPhrases();
});

it("coacción: espera el resultado con el diálogo abierto y no admite otro envío entretanto", async () => {
  const user = await openDuress();
  let answer: (view: View) => void = () => undefined;
  const opened = openView(casesOf());
  core.answer = (action) =>
    action.type === "set_duress"
      ? new Promise<View>((resolve) => (answer = resolve))
      : Promise.resolve(opened);
  await typePhrases(user);
  fireEvent.submit(screen.getByLabelText(CURRENT));
  await settled();
  const dialog = screen.getByRole("dialog", { name: "Frase de coacción" });
  for (const name of [
    "Guardar frase de coacción",
    "Quitar la frase de coacción",
  ])
    expect(within(dialog).getByRole("button", { name })).toHaveProperty(
      "disabled",
      true,
    );
  expect(written()).toEqual([REAL, COERCED, COERCED]);
  fireEvent.submit(screen.getByLabelText(CURRENT));
  await settled();
  expect(sent()).toHaveLength(1);
  // Cubrir la vista mientras espera lo cierra; la respuesta no lo reabre.
  emit("privacy-cover");
  expect(screen.queryByRole("dialog")).toBeNull();
  expectNoPhrases();
  await act(() => {
    answer({ ...opened, error: { key: "duress_write" } });
    return Promise.resolve();
  });
  await settled();
  expect(screen.queryByRole("dialog")).toBeNull();
  expectNoPhrases();
});

it("coacción: volver, cubrir, bloquear y cambiar de pantalla no dejan ninguna frase", async () => {
  const closes: [string, (dialog: HTMLElement) => Promise<void> | void][] = [
    [
      "volver",
      (dialog) =>
        fireEvent.click(within(dialog).getByRole("button", { name: "Volver" })),
    ],
    [
      "escape",
      (dialog) => {
        fireEvent(dialog, new Event("cancel", { cancelable: true }));
      },
    ],
    ["cubrir", () => emit("privacy-cover")],
    ["bloquear", () => emit("privacy-lock")],
    ["otra pantalla", () => project(openView(importOf()))],
  ];
  for (const [name, close] of closes) {
    const user = await openDuress();
    // También tras un rechazo, con la frase nueva conservada.
    core.view = { ...openView(casesOf()), error: { key: "duress_current" } };
    await typePhrases(user);
    await user.keyboard("{Enter}");
    await within(screen.getByRole("dialog")).findByRole("alert");
    await user.keyboard(REAL);
    expect(written(), name).toEqual([REAL, COERCED, COERCED]);
    await close(screen.getByRole("dialog"));
    expect(screen.queryByRole("dialog"), name).toBeNull();
    expectNoPhrases();
    document.body.replaceChildren();
  }
});
it("coacción: la pantalla de desbloqueo no la ofrece", async () => {
  await open({ mode: "source", screen: { type: "unlock", exists: true } });
  await screen.findByRole("button", { name: "Desbloquear" });
  expect(
    screen.queryByRole("button", { name: "Frase de coacción" }),
  ).toBeNull();
});
