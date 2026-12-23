import { act, renderHook, waitFor } from "@testing-library/react";
import { core, openView } from "../test/harness";
import { useController } from "./useController";

interface Hook {
  current: ReturnType<typeof useController>;
}
/** Espera a que la primera respuesta del sondeo esté aplicada. */
const settle = (result: Hook) =>
  waitFor(() => expect(result.current.view).toBe(core.view));

it("un fallo propio de la interfaz no toca la proyección y se retira con la siguiente respuesta", async () => {
  const { result } = renderHook(() => useController());
  await settle(result);
  const projection = result.current.view;
  act(() => {
    result.current.showError("copy");
  });
  expect(result.current.notes.error).toEqual({
    kind: "gesture",
    gesture: "copy",
  });
  expect(result.current.view).toBe(projection);
  expect(result.current.view.error).toBeNull();
  core.view = openView({ type: "cases", page: 0, cases: [], has_next: false });
  await act(() => result.current.act({ type: "list", page: 0 }));
  expect(result.current.notes.error).toBeNull();
  expect(result.current.view.screen.type).toBe("cases");
});

it("un fallo propio no sustituye ni altera el motivo que dio el núcleo", async () => {
  const refusal = { key: "no_mode" } as const;
  core.view = { ...openView({ type: "home" }), error: refusal };
  const { result } = renderHook(() => useController());
  await waitFor(() => expect(result.current.view.error).toEqual(refusal));
  expect(result.current.notes.error).toBeNull();
  act(() => {
    result.current.showError("zoom");
  });
  expect(result.current.notes.error).toEqual({
    kind: "gesture",
    gesture: "zoom",
  });
  expect(result.current.view.error).toEqual(refusal);
});

it("una respuesta anterior a un bloqueo del núcleo se descarta", async () => {
  const cases = openView({
    type: "cases",
    page: 0,
    cases: [],
    has_next: false,
  });
  core.view = cases;
  const { result } = renderHook(() => useController());
  await settle(result);
  core.view = { ...cases, notice: { key: "case_removed" } };
  let applied = true;
  await act(async () => {
    const pending = result.current.act({ type: "list", page: 0 });
    result.current.showLocked();
    applied = await pending;
  });
  expect(applied).toBe(false);
  expect(result.current.view.locked).toBe(true);
  expect(result.current.notes.locked).toBe(true);
});

it("una acción en segundo plano no se envía mientras hay otra en curso", async () => {
  // Con el reloj detenido no hay más sondeo que el primero.
  vi.useFakeTimers();
  const { result } = renderHook(() => useController());
  await act(() => vi.advanceTimersByTimeAsync(0));
  expect(result.current.view).toBe(core.view);
  let results: boolean[] = [];
  await act(async () => {
    results = await Promise.all([
      result.current.act({ type: "home" }),
      result.current.act({ type: "status" }, true),
    ]);
  });
  expect(results).toEqual([true, false]);
  expect(core.actions.map((action) => action.type)).toEqual(["status", "home"]);
  expect(result.current.busy).toBe(false);
});

it("un rechazo del adaptador se guarda por su clave y se notifica solo su tipo", async () => {
  const { result } = renderHook(() => useController());
  await settle(result);
  core.rejection = { key: "monitor_unavailable" };
  await act(() => result.current.act({ type: "home" }));
  expect(result.current.notes.error).toEqual({
    kind: "exchange",
    rejection: { key: "monitor_unavailable" },
  });
  expect(core.calls.filter(([command]) => command !== "dispatch")).toEqual([
    ["report_ui_error", { kind: "ipc_rejected" }],
  ]);
});

it.each([
  ["un texto", "Rechazo ficticio"],
  ["una clave que el adaptador no emite", { key: "otra_cosa" }],
  ["un objeto sin clave", { message: "Rechazo ficticio" }],
  ["un error", new Error("Rechazo ficticio")],
  ["nada", null],
])(
  "un rechazo que no es del adaptador (%s) no aporta motivo ni texto",
  async (_, thrown) => {
    const { result } = renderHook(() => useController());
    await settle(result);
    core.rejection = thrown;
    await act(() => result.current.act({ type: "home" }));
    expect(result.current.notes.error).toEqual({
      kind: "exchange",
      rejection: null,
    });
  },
);
