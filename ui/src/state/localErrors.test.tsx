// Hallazgo: un fallo propio de la interfaz (ampliar, copiar) duraba menos de un
// segundo porque lo borraba el sondeo. Aquí el reloj es ficticio: se ve pasar
// el sondeo y lo que retira, o no, cada fallo.
import { act, renderHook, screen } from "@testing-library/react";
import { casesOf, core, emit, openView, show, viewOf } from "../test/harness";
import { useController } from "./useController";

/** El fallo de un gesto local, tal como lo guarda la interfaz: sin texto. */
const OWN = { kind: "gesture", gesture: "zoom" } as const;
const cases = openView(casesOf());
const polls = () => core.actions.filter(({ type }) => type === "status").length;

/** Deja pasar `ms` de reloj ficticio con sus sondeos y sus respuestas. */
const elapse = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));

async function mount() {
  const hook = renderHook(() => useController());
  await elapse(0);
  return hook.result;
}

beforeEach(() => {
  vi.useFakeTimers();
  core.view = cases;
});
afterEach(() => {
  vi.useRealTimers();
});

it("un fallo propio sobrevive al sondeo y a los intercambios de fondo", async () => {
  const result = await mount();
  act(() => {
    result.current.showError("zoom");
  });
  await elapse(5000);
  expect(polls()).toBeGreaterThanOrEqual(5);
  expect(result.current.notes.error).toEqual(OWN);
  await act(() => result.current.act({ type: "interact" }, "probe"));
  emit("vault-status");
  await elapse(0);
  expect(result.current.notes.error).toEqual(OWN);
});

it("un fallo propio se retira con la siguiente acción de la persona", async () => {
  const result = await mount();
  act(() => {
    result.current.showError("zoom");
  });
  await elapse(2000);
  await act(() => result.current.act({ type: "list", page: 0 }));
  expect(result.current.notes.error).toBeNull();
});

it("un fallo propio se retira cuando el sondeo trae otra pantalla o el bloqueo", async () => {
  const result = await mount();
  act(() => {
    result.current.showError("zoom");
  });
  core.view = openView({ type: "home" });
  await elapse(1000);
  expect(result.current.view.screen.type).toBe("home");
  expect(result.current.notes.error).toBeNull();
  act(() => {
    result.current.showError("zoom");
  });
  core.view = { ...openView({ type: "home" }), locked: true };
  await elapse(1000);
  expect(result.current.notes.error).toBeNull();
  // Desbloquear no saca a nadie de donde vio el fallo.
  act(() => {
    result.current.showError("zoom");
  });
  core.view = openView({ type: "home" });
  await elapse(1000);
  expect(result.current.notes.error).toEqual(OWN);
  act(() => {
    result.current.showLocked();
  });
  expect(result.current.notes.error).toBeNull();
});

it("un fallo propio se retira cuando el gesto que falló sale bien", async () => {
  const result = await mount();
  act(() => {
    result.current.showError("zoom");
  });
  act(() => {
    result.current.showError(null);
  });
  expect(result.current.notes.error).toBeNull();
});

it("que un gesto salga bien no retira el rechazo de un intercambio: el núcleo sigue sin responder", async () => {
  const result = await mount();
  core.rejection = { key: "task_failed" };
  await act(() => result.current.act({ type: "list", page: 0 }));
  const rejected = result.current.notes;
  act(() => {
    result.current.showError(null);
  });
  expect(result.current.notes).toBe(rejected);
});

it("el rechazo de un intercambio deja de pintarse en cuanto el núcleo vuelve a responder", async () => {
  const result = await mount();
  core.rejection = { key: "task_failed" };
  await act(() => result.current.act({ type: "list", page: 0 }));
  expect(result.current.notes.error).toEqual({
    kind: "exchange",
    rejection: { key: "task_failed" },
  });
  core.rejection = undefined;
  await elapse(1000);
  expect(result.current.notes.error).toBeNull();
});

it("el aviso de bloqueo sustituye al del núcleo hasta su siguiente respuesta", async () => {
  const result = await mount();
  const projection = result.current.view;
  act(() => {
    result.current.showLocked();
  });
  expect(result.current.notes.locked).toBe(true);
  // No se fabrica una proyección con ese aviso: el del núcleo no cambia.
  expect(result.current.view).not.toBe(projection);
  expect(result.current.view.notice).toBeNull();
  expect(result.current.view.locked).toBe(true);
  // El núcleo que avisa de un bloqueo responde bloqueado a la consulta.
  core.view = viewOf({ notice: { key: "locked" } });
  await elapse(1000);
  expect(result.current.notes.locked).toBe(false);
  expect(result.current.view.notice).toEqual({ key: "locked" });
});

it("sin almacén abierto, un bloqueo del núcleo no anuncia nada: no había qué bloquear", async () => {
  core.view = viewOf();
  const result = await mount();
  expect(result.current.view.locked).toBe(true);
  act(() => {
    result.current.showLocked();
  });
  expect(result.current.notes.locked).toBe(false);
  // Tampoco al repetirse el aviso con la pantalla ya en blanco.
  act(() => {
    result.current.showLocked();
  });
  expect(result.current.notes.locked).toBe(false);
});

it("el núcleo pide refrescar el estado y la interfaz no espera al sondeo", async () => {
  const result = await mount();
  const before = polls();
  core.view = openView({ type: "home" });
  emit("vault-status");
  await elapse(0);
  expect(polls()).toBe(before + 1);
  expect(result.current.view.screen.type).toBe("home");
});

it("en la aplicación, el aviso de zoom fallido sigue a la vista tras varios sondeos", async () => {
  vi.useRealTimers();
  const { user } = await show(cases);
  core.zoom.mockRejectedValueOnce(new Error("Fallo ficticio"));
  vi.useFakeTimers({ shouldAdvanceTime: true });
  await user.click(screen.getByRole("button", { name: "Ampliar al 200 %" }));
  const text = "No se pudo cambiar el tamaño. Vuelve a intentarlo.";
  expect((await screen.findByRole("alert")).textContent).toBe(text);
  await elapse(4000);
  expect(screen.getByRole("alert").textContent).toBe(text);
  // Ampliar de nuevo, ya sin fallo, lo retira.
  await user.click(screen.getByRole("button", { name: "Ampliar al 200 %" }));
  await screen.findByRole("button", { name: "Volver al 100 %" });
  expect(screen.queryByRole("alert")).toBeNull();
});

it("en la aplicación, lo que dice la interfaz por su cuenta va antes que el motivo del núcleo", async () => {
  vi.useRealTimers();
  const refused = { ...cases, error: { key: "no_case" } as const };
  const { user } = await show(refused);
  expect((await screen.findByRole("alert")).textContent).toBe(
    "Abre un expediente",
  );
  // Con el rechazo del núcleo a la vista, falla un gesto propio: se lee ese.
  core.zoom.mockRejectedValueOnce(new Error("Fallo ficticio"));
  await user.click(screen.getByRole("button", { name: "Ampliar al 200 %" }));
  await screen.findByText("No se pudo cambiar el tamaño. Vuelve a intentarlo.");
  expect(screen.getAllByRole("alert")).toHaveLength(1);
  expect(screen.getByRole("alert").textContent).toBe(
    "No se pudo cambiar el tamaño. Vuelve a intentarlo.",
  );
});

it("un fallo propio sobrevive al sondeo también con el almacén bloqueado, que no es salir de donde se está", async () => {
  core.view = viewOf();
  const result = await mount();
  act(() => {
    result.current.showError("zoom");
  });
  await elapse(3000);
  expect(result.current.view.locked).toBe(true);
  expect(result.current.notes.error).toEqual(OWN);
});

it("el sondeo pregunta cada segundo exacto, y al desmontar deja de preguntar y de escuchar al núcleo", async () => {
  const hook = renderHook(() => useController());
  // Antes de la primera respuesta, la interfaz no dice nada por su cuenta.
  expect(hook.result.current.notes).toEqual({ error: null, locked: false });
  await elapse(0);
  expect(polls()).toBe(1);
  await elapse(999);
  expect(polls()).toBe(1);
  await elapse(1);
  expect(polls()).toBe(2);
  hook.unmount();
  await elapse(5000);
  expect(polls()).toBe(2);
  expect(core.subscriptions).toEqual(["+vault-status", "-vault-status"]);
});
