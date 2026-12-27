// Auditoría 6, hallazgo 1: la respuesta de una acción anterior, si llegaba
// después de la del bloqueo, volvía a pintar el almacén abierto. Las
// respuestas se atienden en el orden en que se pidieron, y lo que la persona
// retira de la vista (bloquear, borrar) sale en el acto y no vuelve solo.
import {
  act,
  cleanup,
  fireEvent,
  screen,
  within,
} from "@testing-library/react";
import {
  caseOf,
  casesOf,
  core,
  emit,
  importOf,
  openView,
  received,
  revealed,
  settled,
  show,
  viewOf,
  type View,
} from "../test/harness";
import { elapse, heldCore, mountController as mount } from "../test/held";

const cases = openView(casesOf({ can_import: true }), "source");
const IMPORT = { type: "import", filter: "Filtro ficticio" } as const;
/** Lo que el núcleo responde a una importación que no pudo leer el archivo. */
const refused: View = {
  ...cases,
  error: { key: "import_header" },
  error_code: "IMPORT_HEADER",
  help: { topic: "import", reason: "header" },
};

const MARKER = "MARCADOR_SOLO_VISIBLE";
const marked = openView({
  type: "case",
  case: caseOf({ lines: [revealed(1, "A", MARKER)] }),
});
/** Lo que el núcleo responde cuando ha bloqueado. */
const locked = viewOf({
  mode: "source",
  screen: { type: "unlock", exists: true },
});

it("intercambios: la respuesta de una acción anterior no pisa la del bloqueo que la persona pidió después", async () => {
  const { result, answer } = await mount(cases);
  act(() => {
    result.current.send(IMPORT);
    result.current.send({ type: "lock" });
  });
  await answer("lock", locked);
  expect(result.current.view.locked).toBe(true);
  // La importación se atendió antes que el bloqueo y su respuesta llega tarde.
  await answer("import", openView(importOf(), "source"));
  expect(result.current.view.locked).toBe(true);
  expect(result.current.view.screen.type).toBe("unlock");
  expect(result.current.busy).toBe(false);
});

it("intercambios: entre dos acciones cualesquiera, la respuesta de la primera no pisa la de la segunda", async () => {
  const second = openView(casesOf({ page: 1 }), "source");
  const { result, answer } = await mount(cases);
  act(() => {
    result.current.send(IMPORT);
    result.current.send({ type: "list", page: 1 });
  });
  await answer("list", second);
  await answer("import", refused);
  expect(result.current.view).toBe(second);
});

it.each(["lock", "home"] as const)(
  "intercambios: pedido «%s», la respuesta de lo anterior ya no pinta nada aunque llegue antes",
  async (type) => {
    const { result, answer } = await mount(cases);
    act(() => {
      result.current.send(IMPORT);
      result.current.send({ type });
    });
    await answer("import", openView(importOf(), "source"));
    expect(result.current.view.screen.type).not.toBe("import");
    expect(result.current.busy).toBe(true);
    await answer(type, locked);
    expect(result.current.view).toBe(locked);
  },
);

it("intercambios: salir del modo no retira la vista antes de la respuesta del núcleo", async () => {
  const { result, answer } = await mount(cases);
  act(() => result.current.send({ type: "home" }));
  expect(result.current.view).toBe(cases);
  expect(result.current.busy).toBe(true);
  await answer("home", viewOf());
  expect(result.current.view).not.toBe(cases);
});

it("intercambios: el fallo de una acción anterior a lo último atendido no se enseña", async () => {
  const { result, answer, fail } = await mount(cases);
  act(() => {
    result.current.send(IMPORT);
    result.current.send({ type: "list", page: 0 });
  });
  await answer("list", cases);
  await fail("import");
  expect(result.current.notes.error).toBeNull();
  // Ni se anota en el registro: no es un fallo que la persona vaya a ver.
  expect(core.calls.filter(([command]) => command !== "dispatch")).toEqual([]);
});

/** Todas las ordenaciones de `items`. */
function permutations<T>(items: readonly T[]): T[][] {
  if (items.length < 2) return [[...items]];
  return items.flatMap((item, at) =>
    permutations(items.filter((_, other) => other !== at)).map((rest) => [
      item,
      ...rest,
    ]),
  );
}

/** Todas las listas de `length` elementos tomados de `items`. */
function tuples<T>(items: readonly T[], length: number): T[][] {
  if (length === 0) return [[]];
  return tuples(items, length - 1).flatMap((head) =>
    items.map((item) => [...head, item]),
  );
}

/** Acciones de la persona que pueden cruzarse: una cualquiera y las que cierran. */
const KINDS = ["list", "home", "lock"] as const;
type Kind = (typeof KINDS)[number];
const closes = (kind: Kind) => kind !== "list";
/** Lo que el núcleo responde a cada una; cada respuesta es reconocible. */
const answerTo = (kind: Kind, order: number): View =>
  kind === "lock"
    ? { ...locked }
    : openView(casesOf({ page: order }), "source");

/**
 * Pide `kinds` en ese orden, con una consulta ya en vuelo si `probing`, y
 * deja llegar las respuestas en el orden `arrival` (índices de petición; el
 * de la consulta es -1). Devuelve qué respuesta quedó a la vista tras cada
 * llegada: su índice, o nulo si no es ninguna de las pedidas.
 */
async function race(
  kinds: readonly Kind[],
  arrival: readonly number[],
  probing: boolean,
) {
  const { result } = await mount(cases);
  const sent: { order: number; release: (view: View) => void }[] = [];
  const views = kinds.map(answerTo);
  let order = -1;
  core.answer = () =>
    new Promise<View>((resolve) => {
      sent.push({ order, release: resolve });
    });
  if (probing) await elapse(1000);
  act(() => {
    for (const [index, type] of kinds.entries()) {
      order = index;
      result.current.send(type === "list" ? { type, page: index } : { type });
    }
  });
  expect(sent).toHaveLength(arrival.length);
  const shown: (number | null)[] = [];
  for (const index of arrival) {
    const held = sent.find((flight) => flight.order === index);
    await act(async () => {
      held?.release(views[index] ?? marked);
      await Promise.resolve();
    });
    // La consulta que estaba en vuelo responde `marked`: nunca se pinta.
    expect(result.current.view).not.toBe(received(marked));
    const at = views.findIndex(
      (view) => received(view) === result.current.view,
    );
    shown.push(at < 0 ? null : at);
  }
  expect(result.current.busy).toBe(false);
  return shown;
}

const RACES = [2, 3].flatMap((length) =>
  tuples(KINDS, length).flatMap((kinds) =>
    [false, true].flatMap((probing) =>
      permutations([
        ...(probing ? [-1] : []),
        ...kinds.map((_, index) => index),
      ]).map((arrival) => ({ kinds, arrival, probing })),
    ),
  ),
);

// Las carreras se reparten en tandas: son más de setecientos montajes, y en
// una sola prueba no caben en el plazo de un equipo lento o cargado.
const BATCH = 60;
const BATCHES = Array.from(
  { length: Math.ceil(RACES.length / BATCH) },
  (_, batch) => batch,
);
const racesOf = (batch: number) =>
  RACES.slice(batch * BATCH, (batch + 1) * BATCH);

it("intercambios: entre todas las tandas se prueban todas las carreras, cada una una vez", () => {
  expect(RACES.length).toBeGreaterThan(700);
  expect(BATCHES.flatMap(racesOf)).toEqual(RACES);
});

it.each(BATCHES)(
  "intercambios: lleguen en el orden que lleguen, las respuestas se pintan en el orden en que se pidieron y gana la última (tanda %i)",
  async (batch) => {
    const races = racesOf(batch);
    expect(races.length).toBeGreaterThan(0);
    for (const { kinds, arrival, probing } of races) {
      const shown = await race(kinds, arrival, probing);
      const context = `${kinds.join(",")} · llegan ${arrival.join(",")}`;
      const painted = shown.filter((index) => index !== null);
      // Nunca se pinta una respuesta más antigua que la que ya está a la vista.
      expect(painted, context).toEqual([...painted].sort((a, b) => a - b));
      // Nada anterior a lo último que cierra (bloqueo, salir del modo) pinta.
      const closing = kinds.findLastIndex(closes);
      expect(Math.min(...painted), context).toBeGreaterThanOrEqual(closing);
      // Al final queda la respuesta de lo último que se pidió.
      expect(shown.at(-1), context).toBe(kinds.length - 1);
      cleanup();
    }
  },
);

it("intercambios: bloquear retira la vista en el acto y, si el núcleo no responde, sigue vacía y se dice", async () => {
  const { result, answer, fail } = await mount(marked);
  expect(result.current.view.screen.type).toBe("case");
  act(() => result.current.send({ type: "lock" }));
  expect(result.current.view.screen.type).toBe("home");
  // Todavía no consta que esté bloqueado: la cabecera sigue ofreciéndolo.
  expect(result.current.view.locked).toBe(false);
  await fail("lock");
  expect(result.current.notes.error).toEqual({
    kind: "exchange",
    rejection: { key: "task_failed" },
  });
  // El núcleo sigue abierto y lo dice en cada sondeo: no se repinta nada.
  for (let poll = 0; poll < 3; poll++) {
    await elapse(1000);
    await answer("status", marked);
    expect(result.current.view.screen.type).toBe("home");
    expect(result.current.notes.error).not.toBeNull();
  }
  // Volver a mirar responde, pero tampoco devuelve lo retirado.
  let refreshed: boolean | null = null;
  act(() => {
    void result.current.refresh().then((answered) => {
      refreshed = answered;
    });
  });
  await elapse(0);
  await answer("status", marked);
  expect(refreshed).toBe(true);
  expect(result.current.view.screen.type).toBe("home");
  // La señal de actividad llega al núcleo: no hay que repetirla en cada gesto.
  let signalled: boolean | null = null;
  act(() => {
    void result.current.act({ type: "interact" }, "probe").then((sent) => {
      signalled = sent;
    });
  });
  await answer("interact", marked);
  expect(signalled).toBe(true);
  expect(result.current.view.screen.type).toBe("home");
  // Lo que la persona pida después sí trae su resultado.
  act(() => result.current.send({ type: "list", page: 0 }));
  await answer("list", cases);
  expect(result.current.view.screen.type).toBe("cases");
  expect(result.current.notes.error).toBeNull();
});

it("intercambios: con la vista retirada, una consulta que dice bloqueado sí se pinta", async () => {
  const { result, answer, fail } = await mount(marked);
  act(() => result.current.send({ type: "lock" }));
  await fail("lock");
  await elapse(1000);
  await answer("status", locked);
  expect(result.current.view.screen.type).toBe("unlock");
  expect(result.current.view.locked).toBe(true);
  // Y desde ahí el sondeo vuelve a valer como siempre.
  await elapse(1000);
  await answer("status", cases);
  expect(result.current.view.screen.type).toBe("cases");
});

it("intercambios: con la vista retirada, una consulta que ya no vale no cuenta como atendida y se vuelve a preguntar", async () => {
  const { result, answer, inFlight } = await mount(marked);
  let refreshed: boolean | null = null;
  act(() => {
    void result.current.refresh().then((answered) => {
      refreshed = answered;
    });
  });
  await elapse(0);
  expect(inFlight()).toEqual(["status"]);
  // La persona bloquea con la consulta en vuelo: esa respuesta ya no vale.
  act(() => result.current.send({ type: "lock" }));
  await answer("status");
  expect(refreshed).toBeNull();
  await answer("lock", locked);
  expect(inFlight()).toEqual(["status"]);
  await answer("status");
  expect(refreshed).toBe(true);
  expect(result.current.view.locked).toBe(true);
});

it("intercambios: tras el bloqueo que anuncia el núcleo, una consulta atrasada que dice abierto no repinta", async () => {
  const { result, answer } = await mount(marked);
  act(() => result.current.showLocked());
  await elapse(1000);
  await answer("status", marked);
  expect(result.current.view.screen.type).toBe("home");
  expect(result.current.notes.locked).toBe(true);
});

it("intercambios: en la aplicación, la respuesta atrasada de una importación no repinta el almacén tras bloquear", async () => {
  await show(openView(casesOf({ can_import: true }), "source"));
  const held = heldCore(cases);
  fireEvent.click(
    screen.getByRole("button", { name: "Importar conversación" }),
  );
  fireEvent.click(screen.getByRole("button", { name: "Bloquear" }));
  await held.answer("lock", locked);
  // Sin esperas de la biblioteca: aguardan a que termine la acción en curso.
  screen.getByText("Bloqueado");
  await held.answer("import", marked);
  await settled();
  expect(document.body.textContent).not.toContain(MARKER);
  screen.getByText("Bloqueado");
  expect(screen.queryByRole("button", { name: "Bloquear" })).toBeNull();
});

it("intercambios: en la aplicación, bloquear saca el contenido del documento antes de devolver el control", async () => {
  await show(marked);
  const held = heldCore(marked);
  await screen.findByText(MARKER);
  // Dentro de `act` nada se pinta hasta salir, salvo lo que se pinta en el acto.
  act(() => {
    screen.getByRole("button", { name: "Bloquear" }).click();
    expect(document.body.textContent).not.toContain(MARKER);
  });
  // El núcleo no llega a bloquear: la vista sigue vacía y se dice.
  await held.fail("lock");
  // El motivo que dio el adaptador, entero: no el texto propio de la interfaz.
  expect(screen.getByRole("alert").textContent).toBe(
    "No se pudo completar la operación",
  );
  emit("vault-status");
  await held.answer("status", marked);
  await settled();
  expect(document.body.textContent).not.toContain(MARKER);
  // El bloqueo sigue al alcance para repetirlo.
  fireEvent.click(screen.getByRole("button", { name: "Bloquear" }));
  await held.answer("lock", locked);
  await screen.findByText("Bloqueado");
});

it("intercambios: en la aplicación, el borrado de pánico saca el contenido del documento antes de devolver el control", async () => {
  await show(marked);
  const held = heldCore(marked);
  await screen.findByText(MARKER);
  fireEvent.click(screen.getByRole("button", { name: "Borrado de pánico" }));
  const dialog = screen.getByRole("dialog", { name: "Borrado de pánico" });
  fireEvent.click(
    within(dialog).getByLabelText("Entiendo que se borrará para siempre."),
  );
  act(() => {
    within(dialog)
      .getByRole("button", { name: "Borrar los dos almacenes" })
      .click();
    expect(document.body.textContent).not.toContain(MARKER);
    expect(document.querySelector("dialog")).toBeNull();
  });
  expect(held.inFlight()).toEqual(["panic"]);
});
