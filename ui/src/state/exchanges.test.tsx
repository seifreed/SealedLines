// Hallazgo: el rechazo de una acción y su ayuda se perdían cuando otro
// intercambio se cruzaba con ella. Aquí el núcleo simulado es fiel: responde
// a cada acción cuando la prueba lo decide y, como el real, una consulta de
// estado no repite el fallo de la acción anterior.
import { act, fireEvent, screen } from "@testing-library/react";
import {
  casesOf,
  core,
  emit,
  importOf,
  openView,
  received,
  settled,
  show,
  type View,
} from "../test/harness";
import { elapse, heldCore, mountController as mount } from "../test/held";
import { afterAnswer } from "./exchanges";

const cases = openView(casesOf({ can_import: true }), "source");
const IMPORT = { type: "import", filter: "Filtro ficticio" } as const;
/** Lo que el núcleo responde a una importación que no pudo leer el archivo. */
const refused: View = {
  ...cases,
  error: { key: "import_header" },
  error_code: "IMPORT_HEADER",
  help: { topic: "import", reason: "header" },
};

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
    result.current.send({ type: "list", page: 1 });
  });
  expect(result.current.busy).toBe(true);
  await answer("import", refused);
  expect(result.current.busy).toBe(true);
  expect(result.current.view.error).toEqual(refused.error);
  await answer("list", cases);
  expect(result.current.busy).toBe(false);
  expect(result.current.view.error).toBeNull();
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

// Lo que la interfaz repite por la persona (las imágenes de la cámara) no es
// ni una acción suya ni una consulta: `stream`.
const FRAME = {
  type: "scan_frame",
  width: 1,
  height: 1,
  luma: "AA==",
} as const;

it("intercambios: lo que la interfaz repite por la persona no la ocupa, y su respuesta es un resultado", async () => {
  const { result, answer } = await mount(cases);
  act(() => result.current.send(IMPORT));
  await answer("import", refused);
  let applied: boolean | null = null;
  act(() => {
    void result.current.act(FRAME, "stream").then((outcome) => {
      applied = outcome;
    });
  });
  // En vuelo, la pantalla sigue admitiendo gestos.
  expect(result.current.busy).toBe(false);
  // Una consulta que calla deja a la vista el fallo de la acción anterior;
  // esta respuesta es el resultado de lo último que se envió y lo sustituye.
  await answer("scan_frame", cases);
  expect(applied).toBe(true);
  expect(result.current.view.error).toBeNull();
  expect(result.current.view.help).toBeNull();
});

it("intercambios: lo que la interfaz repite por la persona no retira el fallo de un gesto suyo", async () => {
  const { result, answer } = await mount(cases);
  act(() => {
    result.current.showError("copy");
  });
  act(() => void result.current.act(FRAME, "stream"));
  await answer("scan_frame", cases);
  expect(result.current.notes.error).toEqual({
    kind: "gesture",
    gesture: "copy",
  });
});

it("intercambios: lo que la interfaz repite por la persona no sale mientras hay otro intercambio en curso", async () => {
  const { result, answer, inFlight } = await mount(cases);
  await elapse(1000);
  expect(inFlight()).toEqual(["status"]);
  let applied: boolean | null = null;
  await act(async () => {
    applied = await result.current.act(FRAME, "stream");
  });
  expect(applied).toBe(false);
  expect(inFlight()).toEqual(["status"]);
  // Tampoco con una acción de la persona en curso.
  await answer("status");
  act(() => result.current.send(IMPORT));
  await act(async () => {
    applied = await result.current.act(FRAME, "stream");
  });
  expect(applied).toBe(false);
  expect(inFlight()).toEqual(["import"]);
});

it("intercambios: con una imagen y una acción en vuelo a la vez, el sondeo tampoco sale", async () => {
  const { result, inFlight } = await mount(cases);
  act(() => void result.current.act(FRAME, "stream"));
  act(() => result.current.send(IMPORT));
  await elapse(1000);
  expect(inFlight()).toEqual(["scan_frame", "import"]);
});

it("intercambios: dos peticiones de refrescar a la vez; la que no llegó a salir vuelve a preguntar y también responde", async () => {
  const { result, answer, inFlight } = await mount(cases);
  const refreshed: boolean[] = [];
  const ask = () =>
    void result.current.refresh().then((answered) => {
      refreshed.push(answered);
    });
  act(() => {
    ask();
    ask();
  });
  await elapse(0);
  expect(inFlight()).toEqual(["status"]);
  await answer("status");
  expect(refreshed).toEqual([true]);
  expect(inFlight()).toEqual(["status"]);
  await answer("status");
  expect(refreshed).toEqual([true, true]);
});

it("intercambios: lo que una consulta trae dicho sustituye a lo anterior; solo si calla del todo sigue a la vista", () => {
  const quiet = received(cases);
  const shown = received({ ...cases, error: { key: "no_case" } });
  const helped = received({
    ...cases,
    help: { topic: "import", reason: "size" },
  });
  const other = received({ ...cases, error: { key: "no_draft" } });
  // Calla: el fallo de la última acción sigue a la vista.
  expect(afterAnswer(shown, quiet, "probe").error).toEqual(shown.error);
  expect(afterAnswer(helped, quiet, "probe").help).toEqual(helped.help);
  // Trae una ayuda o un fallo propios: son lo que hay ahora.
  expect(afterAnswer(shown, helped, "probe")).toBe(helped);
  expect(afterAnswer(shown, other, "probe")).toBe(other);
  // El resultado de una acción, aunque calle, retira lo anterior.
  expect(afterAnswer(shown, quiet, "person")).toBe(quiet);
});
