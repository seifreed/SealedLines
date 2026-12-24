// Hallazgo: el rechazo de una acción y su ayuda se perdían cuando otro
// intercambio se cruzaba con ella. Aquí el núcleo simulado es fiel: responde
// a cada acción cuando la prueba lo decide y, como el real, una consulta de
// estado no repite el fallo de la acción anterior.
import { act, fireEvent, renderHook, screen } from "@testing-library/react";
import type { Action } from "../ipc/types";
import {
  core,
  emit,
  importOf,
  openView,
  settled,
  show,
  type View,
} from "../test/harness";
import { useController } from "./useController";

const cases = openView(
  { type: "cases", page: 0, cases: [], has_next: false },
  "source",
);
const IMPORT = { type: "import", filter: "Filtro ficticio" } as const;
/** Lo que el núcleo responde a una importación que no pudo leer el archivo. */
const refused: View = {
  ...cases,
  error: { key: "import_header" },
  error_code: "IMPORT_HEADER",
  help: { topic: "import", reason: "header" },
};

/**
 * Núcleo que retiene cada respuesta hasta que la prueba la suelta. A una
 * consulta responde con el estado vigente, sin fallo; a una acción, con lo
 * que la prueba le dé.
 */
function heldCore(state: View) {
  const waiting: { action: Action; release: (view: View) => void }[] = [];
  const current = { state };
  core.answer = (action) =>
    new Promise<View>((resolve) => {
      waiting.push({ action, release: resolve });
    });
  /** Suelta la respuesta más antigua de ese tipo. */
  const answer = async (type: Action["type"], view?: View) => {
    const index = waiting.findIndex((held) => held.action.type === type);
    const [held] = waiting.splice(index, index < 0 ? 0 : 1);
    if (!held) throw new Error(`Nadie espera ${type}`);
    if (view)
      current.state = { ...view, error: null, error_code: null, help: null };
    await act(async () => {
      held.release(view ?? current.state);
      await Promise.resolve();
    });
  };
  const inFlight = () => waiting.map((held) => held.action.type);
  return { answer, inFlight };
}

/** Deja pasar `ms` de reloj ficticio con sus sondeos. */
const elapse = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));

/** Con el reloj detenido no hay más sondeo que el que la prueba deja pasar. */
function stopClock() {
  vi.useFakeTimers();
  return () => {
    vi.useRealTimers();
  };
}

async function mount(state: View) {
  onTestFinished(stopClock());
  const held = heldCore(state);
  const { result } = renderHook(() => useController());
  await elapse(0);
  await held.answer("status");
  return { result, ...held };
}

it("intercambios: el rechazo de una acción y su ayuda sobreviven al sondeo", async () => {
  const { result, answer } = await mount(cases);
  act(() => result.current.send(IMPORT));
  await answer("import", refused);
  expect(result.current.view.error).toEqual(refused.error);
  for (let poll = 0; poll < 3; poll++) {
    await elapse(1000);
    await answer("status");
  }
  expect(result.current.view.error).toEqual(refused.error);
  expect(result.current.view.help).toEqual(refused.help);
});

it("intercambios: no se consulta el estado mientras hay una acción de la persona en curso", async () => {
  const { result, inFlight } = await mount(cases);
  act(() => result.current.send(IMPORT));
  await elapse(3000);
  emit("vault-status");
  await act(() => result.current.act({ type: "interact" }, "probe"));
  expect(inFlight()).toEqual(["import"]);
});

it("intercambios: refrescar espera a la acción en curso y no pisa su resultado", async () => {
  const { result, answer, inFlight } = await mount(cases);
  act(() => result.current.send(IMPORT));
  let refreshed: boolean | null = null;
  act(() => {
    void result.current.refresh().then((applied) => {
      refreshed = applied;
    });
  });
  await elapse(0);
  expect(inFlight()).toEqual(["import"]);
  await answer("import", refused);
  expect(inFlight()).toEqual(["status"]);
  expect(refreshed).toBeNull();
  await answer("status");
  expect(refreshed).toBe(true);
  expect(result.current.view.error).toEqual(refused.error);
  expect(result.current.view.help).toEqual(refused.help);
});

it("intercambios: una consulta que estaba en vuelo no pisa la acción que la persona pidió después", async () => {
  const { result, answer } = await mount(cases);
  await elapse(1000);
  // El sondeo está en vuelo cuando la persona pulsa.
  act(() => result.current.send(IMPORT));
  expect(result.current.busy).toBe(true);
  await answer("status");
  // La consulta termina y la acción sigue viva: la interfaz sigue ocupada.
  expect(result.current.busy).toBe(true);
  await answer("import", refused);
  expect(result.current.busy).toBe(false);
  expect(result.current.view.error).toEqual(refused.error);
  await elapse(1000);
  await answer("status");
  expect(result.current.view.error).toEqual(refused.error);
});

it("intercambios: una consulta adelantada que responde después de la acción se descarta", async () => {
  const imported = openView(importOf(), "source");
  const { result, answer } = await mount(cases);
  await elapse(1000);
  act(() => result.current.send(IMPORT));
  // El núcleo atendió antes la consulta: su respuesta llega después de la
  // de la acción y con el estado que había antes de ella.
  await answer("import", imported);
  await answer("status", cases);
  expect(result.current.view.screen.type).toBe("import");
});

it("intercambios: con dos acciones de la persona a la vez, la interfaz sigue ocupada hasta la última", async () => {
  const { result, answer } = await mount(cases);
  act(() => {
    result.current.send(IMPORT);
    result.current.send({ type: "lock" });
  });
  expect(result.current.busy).toBe(true);
  await answer("lock");
  expect(result.current.busy).toBe(true);
  await answer("import", refused);
  expect(result.current.busy).toBe(false);
  expect(result.current.view.error).toEqual(refused.error);
});

it("intercambios: el fallo se retira con la siguiente acción de la persona", async () => {
  const { result, answer } = await mount(cases);
  act(() => result.current.send(IMPORT));
  await answer("import", refused);
  act(() => result.current.send({ type: "list", page: 0 }));
  await answer("list", cases);
  expect(result.current.view.error).toBeNull();
  expect(result.current.view.help).toBeNull();
});

it("intercambios: el fallo se retira cuando una consulta trae el bloqueo", async () => {
  const { result, answer } = await mount(cases);
  act(() => result.current.send(IMPORT));
  await answer("import", refused);
  await elapse(1000);
  await answer("status", {
    ...cases,
    locked: true,
    screen: { type: "unlock", exists: true },
  });
  expect(result.current.view.locked).toBe(true);
  expect(result.current.view.error).toBeNull();
  expect(result.current.view.help).toBeNull();
});

it("intercambios: la persona lee el rechazo y la ayuda aunque la ventana recupere el foco durante la acción", async () => {
  await show(cases);
  const held = heldCore(cases);
  // Sin el teclado ficticio, que espera a que la acción termine.
  fireEvent.click(
    screen.getByRole("button", { name: "Importar conversación" }),
  );
  // El diálogo nativo quita el foco y, al cerrarse, lo devuelve.
  act(() => {
    window.dispatchEvent(new Event("blur"));
  });
  emit("privacy-focus");
  await settled();
  expect(held.inFlight()).toEqual(["import"]);
  await held.answer("import", refused);
  await held.answer("status");
  await settled();
  expect(screen.getByRole("alert").textContent).toContain(
    "conversación exportada",
  );
  expect(
    screen.getByRole("heading", { name: "No hemos podido leer este archivo" }),
  ).toBeTruthy();
});

it("intercambios: refrescar dice que no si el adaptador rechaza la consulta", async () => {
  const { result } = await mount(cases);
  core.answer = null;
  core.rejection = { key: "task_failed" };
  let refreshed: boolean | null = null;
  await act(async () => {
    refreshed = await result.current.refresh();
  });
  expect(refreshed).toBe(false);
  expect(result.current.notes.error).toEqual({
    kind: "exchange",
    rejection: { key: "task_failed" },
  });
});

it("intercambios: el rechazo de una acción anterior al bloqueo no se enseña", async () => {
  const { result } = await mount(cases);
  let fail: (reason: unknown) => void = () => undefined;
  core.answer = () =>
    new Promise<View>((_, reject) => {
      fail = reject;
    });
  let applied: boolean | null = null;
  act(() => {
    void result.current.act(IMPORT).then((outcome) => {
      applied = outcome;
    });
  });
  await act(async () => {
    result.current.showLocked();
    fail({ key: "task_failed" });
    await Promise.resolve();
  });
  expect(applied).toBe(false);
  expect(result.current.notes).toEqual({ error: null, locked: true });
  expect(result.current.busy).toBe(false);
});

it("intercambios: si una acción se cruza con la consulta de refrescar, se vuelve a preguntar después", async () => {
  const { result, answer, inFlight } = await mount(cases);
  let refreshed: boolean | null = null;
  act(() => {
    void result.current.refresh().then((applied) => {
      refreshed = applied;
    });
  });
  await elapse(0);
  act(() => result.current.send(IMPORT));
  expect(inFlight()).toEqual(["status", "import"]);
  // La consulta ya no vale: se descarta y se espera a la acción.
  await answer("status");
  expect(refreshed).toBeNull();
  await answer("import", refused);
  expect(inFlight()).toEqual(["status"]);
  await answer("status");
  expect(refreshed).toBe(true);
  expect(result.current.view.error).toEqual(refused.error);
});
