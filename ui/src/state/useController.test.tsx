import { act, renderHook, waitFor } from "@testing-library/react";
import { casesOf, core, openView, viewOf } from "../test/harness";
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
  core.view = openView(casesOf());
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
  const cases = openView(casesOf());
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

it("el aviso de un borrado sin completar llega con la consulta siguiente a un bloqueo que descartó su respuesta", async () => {
  core.view = openView(casesOf());
  const { result } = renderHook(() => useController());
  await settle(result);
  const unfinished = viewOf({ notice: { key: "wipe_unfinished" } });
  core.view = {
    ...unfinished,
    error: { key: "vault_busy" },
    error_code: "VAULT_LOCKED",
  };
  let applied = true;
  await act(async () => {
    const pending = result.current.act({
      type: "panic",
      scope: "all",
      confirmed: true,
    });
    result.current.showLocked();
    applied = await pending;
  });
  expect(applied).toBe(false);
  expect(result.current.view.error).toBeNull();
  expect(result.current.view.notice).toBeNull();
  // El núcleo lo sigue diciendo en cada consulta: la primera lo pinta.
  core.view = unfinished;
  let answered = false;
  await act(async () => {
    answered = await result.current.refresh();
  });
  expect(answered).toBe(true);
  expect(result.current.view.notice).toEqual({ key: "wipe_unfinished" });
  expect(result.current.notes.locked).toBe(false);
});

it("una consulta no se envía mientras hay otra acción en curso", async () => {
  // Con el reloj detenido no hay más sondeo que el primero.
  vi.useFakeTimers();
  const { result } = renderHook(() => useController());
  await act(() => vi.advanceTimersByTimeAsync(0));
  expect(result.current.view).toBe(core.view);
  let results: boolean[] = [];
  await act(async () => {
    results = await Promise.all([
      result.current.act({ type: "home" }),
      result.current.act({ type: "status" }, "probe"),
    ]);
  });
  expect(results).toEqual([true, false]);
  expect(core.actions.map((action) => action.type)).toEqual(["status", "home"]);
  expect(result.current.busy).toBe(false);
});

it("un rechazo del adaptador se guarda por su clave y se notifica solo su tipo", async () => {
  const { result } = renderHook(() => useController());
  await settle(result);
  core.rejection = { key: "task_failed" };
  await act(() => result.current.act({ type: "home" }));
  expect(result.current.notes.error).toEqual({
    kind: "exchange",
    rejection: { key: "task_failed" },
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
