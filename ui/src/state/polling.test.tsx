// El sondeo pregunta el estado cada segundo. Si el núcleo responde lo mismo,
// la interfaz no vuelve a pintar nada; si cambia algo, pinta una vez. Se
// cuentan los commits de React con un reloj ficticio, no el tiempo.
import { Profiler } from "react";
import { act, render, renderHook, screen } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { App } from "../App";
import {
  caseOf,
  casesOf,
  core,
  importOf,
  openView,
  revealed,
  rowOf,
  type View,
} from "../test/harness";
import { FRAME_MS } from "../screens/codes/CodesScreen";
import { sameData } from "./exchanges";
import { useController } from "./useController";

const POLL_MS = 1000;

/** Como el puente real: cada respuesta es un objeto nuevo, nunca el mismo. */
function answerWith(view: View) {
  core.answer = () => Promise.resolve(structuredClone(view));
}

/** Monta la aplicación con `view` ya a la vista y cuenta sus commits. */
async function mount(view: View) {
  vi.useFakeTimers();
  answerWith(view);
  const count = { commits: 0 };
  render(
    <Profiler id="app" onRender={() => count.commits++}>
      <App />
    </Profiler>,
  );
  await act(() => vi.advanceTimersByTimeAsync(50));
  count.commits = 0;
  return count;
}

/** Deja pasar `times` sondeos y devuelve cuántos llegaron al núcleo. */
async function poll(times: number): Promise<number> {
  const before = core.actions.length;
  for (let i = 0; i < times; i++)
    await act(() => vi.advanceTimersByTimeAsync(POLL_MS));
  return core.actions.length - before;
}

const lines = Array.from({ length: 64 }, (_, i) =>
  revealed(i + 1, i % 2 ? "A" : "B", `mensaje sintético ${i + 1}`),
);
const SCREENS: [string, View][] = [
  ["el expediente", openView({ type: "case", case: caseOf({ lines }) })],
  [
    "la revisión de una importación",
    openView(
      importOf({
        rows: Array.from({ length: 20 }, (_, i) =>
          rowOf({ record: i + 1, lines: [i + 1, i + 1] }),
        ),
      }),
      "source",
    ),
  ],
  ["la lista de expedientes", openView(casesOf(), "source")],
];

it.each(SCREENS)(
  "diez sondeos que responden lo mismo no repintan %s",
  async (_name, view) => {
    const count = await mount(view);
    expect(await poll(10)).toBe(10);
    expect(count.commits).toBe(0);
  },
);

it("un sondeo que trae un cambio repinta exactamente una vez, y los siguientes iguales ninguna", async () => {
  const view = openView({ type: "case", case: caseOf({ lines }) });
  const count = await mount(view);
  await poll(3);
  expect(count.commits).toBe(0);
  // Un cambio mínimo y hondo: el texto de la última línea.
  const changed = structuredClone(view);
  if (changed.screen.type !== "case") throw new Error("no es un expediente");
  changed.screen.case.lines[lines.length - 1] = revealed(
    lines.length,
    "A",
    "mensaje sintético distinto",
  );
  answerWith(changed);
  expect(await poll(1)).toBe(1);
  expect(count.commits).toBe(1);
  expect(screen.getByText("mensaje sintético distinto")).toBeTruthy();
  expect(await poll(5)).toBe(5);
  expect(count.commits).toBe(1);
});

it("un aviso que aparece o se retira en un sondeo se pinta", async () => {
  const view = openView(casesOf(), "source");
  const count = await mount(view);
  answerWith({ ...view, notice: { key: "case_removed" } });
  await poll(1);
  expect(count.commits).toBe(1);
  answerWith(view);
  await poll(2);
  expect(count.commits).toBe(2);
});

it("el fallo de la última acción sigue a la vista sin repintar mientras el sondeo calla", async () => {
  const view = openView(casesOf(), "source");
  const refused: View = {
    ...view,
    error: { key: "no_mode" },
    error_code: "NO_MODE",
  };
  vi.useFakeTimers();
  answerWith(view);
  const { result } = renderHook(() => useController());
  await act(() => vi.advanceTimersByTimeAsync(50));
  answerWith(refused);
  await act(() => result.current.act({ type: "list", page: 0 }));
  const shown = result.current.view;
  expect(shown.error).toEqual({ key: "no_mode" });
  // El sondeo calla el fallo: la interfaz lo conserva, y con él el objeto.
  answerWith(view);
  await poll(4);
  expect(result.current.view).toBe(shown);
});

it("una acción de la persona con la misma respuesta conserva la proyección", async () => {
  const view = openView(casesOf(), "source");
  vi.useFakeTimers();
  answerWith(view);
  const { result } = renderHook(() => useController());
  await act(() => vi.advanceTimersByTimeAsync(50));
  const shown = result.current.view;
  let applied = false;
  await act(async () => {
    applied = await result.current.act({ type: "list", page: 0 });
  });
  expect(applied).toBe(true);
  expect(result.current.view).toBe(shown);
});

it("los códigos siguen pasando solos aunque el sondeo no traiga nada nuevo", async () => {
  // Dos matrices sintéticas de 3 × 3 módulos.
  const frames = ["gAA=", "QAA="].map((modules) => ({ size: 3, modules }));
  const count = await mount(
    openView({ type: "codes", kind: "initial", bytes: 420, frames }, "source"),
  );
  expect(screen.getByRole("img", { name: "Código 1 de 2" })).toBeTruthy();
  await act(() => vi.advanceTimersByTimeAsync(FRAME_MS));
  expect(screen.getByRole("img", { name: "Código 2 de 2" })).toBeTruthy();
  expect(count.commits).toBe(1);
  await act(() => vi.advanceTimersByTimeAsync(FRAME_MS));
  await act(() => vi.advanceTimersByTimeAsync(FRAME_MS));
  expect(count.commits).toBe(3);
  // El sondeo cae entre dos pasos de la animación y no pinta nada.
  const before = core.actions.length;
  await act(() => vi.advanceTimersByTimeAsync(FRAME_MS / 3));
  expect(core.actions.length - before).toBe(1);
  expect(count.commits).toBe(3);
  await act(() => vi.advanceTimersByTimeAsync(FRAME_MS));
  expect(screen.getByRole("img", { name: "Código 1 de 2" })).toBeTruthy();
  expect(count.commits).toBe(4);
});

it("mientras el núcleo no responde, el fallo se pinta una vez y no en cada sondeo", async () => {
  const count = await mount(openView(casesOf(), "source"));
  core.rejection = "Fallo ficticio";
  expect(await poll(1)).toBe(0);
  expect(count.commits).toBe(1);
  expect(screen.getByRole("alert")).toBeTruthy();
  await poll(5);
  expect(count.commits).toBe(1);
  // Vuelve a responder lo mismo que había: solo se retira el fallo.
  core.rejection = undefined;
  expect(await poll(1)).toBe(1);
  expect(count.commits).toBe(2);
  expect(screen.queryByRole("alert")).toBeNull();
});

it.each<[string, unknown, unknown, boolean]>([
  [
    "dos copias de la misma proyección",
    openView(casesOf()),
    openView(casesOf()),
    true,
  ],
  ["el mismo texto", "a", "a", true],
  ["dos nulos", null, null, true],
  ["un nulo y un objeto", null, {}, false],
  ["un objeto y un nulo", {}, null, false],
  ["un número y su texto", 1, "1", false],
  ["listas en otro orden", [1, 2], [2, 1], false],
  ["una lista más larga", [1], [1, 2], false],
  ["una lista y un objeto con sus posiciones", [1], { 0: 1 }, false],
  ["un objeto y una lista vacíos", {}, [], false],
  ["un campo de más", { a: 1 }, { a: 1, b: 2 }, false],
  ["otro nombre de campo", { a: null }, { b: null }, false],
  ["un valor hondo distinto", { a: [{ b: 1 }] }, { a: [{ b: 2 }] }, false],
  ["un valor hondo igual", { a: [{ b: 1 }] }, { a: [{ b: 1 }] }, true],
])("dicen lo mismo: %s", (_name, a, b, same) => {
  expect(sameData(a, b)).toBe(same);
  expect(sameData(b, a)).toBe(same);
});
