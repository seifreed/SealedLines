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
    result.current.showError("Fallo ficticio de la interfaz");
  });
  expect(result.current.error).toBe("Fallo ficticio de la interfaz");
  expect(result.current.view).toBe(projection);
  expect(result.current.view.error).toBeNull();
  core.view = openView({ type: "cases", page: 0, cases: [], has_next: false });
  await act(() => result.current.act({ type: "list", page: 0 }));
  expect(result.current.error).toBeNull();
  expect(result.current.view.screen.type).toBe("cases");
});

it("el error del núcleo se pinta mientras no haya uno propio", async () => {
  core.view = { ...openView({ type: "home" }), error: "Fallo del núcleo" };
  const { result } = renderHook(() => useController());
  await waitFor(() => expect(result.current.error).toBe("Fallo del núcleo"));
  act(() => {
    result.current.showError("Fallo ficticio de la interfaz");
  });
  expect(result.current.error).toBe("Fallo ficticio de la interfaz");
  expect(result.current.view.error).toBe("Fallo del núcleo");
});

it("una respuesta anterior a un bloqueo del núcleo se descarta", async () => {
  const { result } = renderHook(() => useController());
  await settle(result);
  core.view = openView({ type: "cases", page: 0, cases: [], has_next: false });
  let applied = true;
  await act(async () => {
    const pending = result.current.act({ type: "list", page: 0 });
    result.current.showLocked();
    applied = await pending;
  });
  expect(applied).toBe(false);
  expect(result.current.view.locked).toBe(true);
  expect(result.current.message).toBe(
    "Almacén bloqueado. Vuelve a elegir el modo.",
  );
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

it("un rechazo con texto del núcleo se muestra tal cual y se notifica solo su tipo", async () => {
  const { result } = renderHook(() => useController());
  await settle(result);
  core.rejection = "Rechazo ficticio";
  await act(() => result.current.act({ type: "home" }));
  expect(result.current.error).toBe("Rechazo ficticio");
  expect(core.calls.filter(([command]) => command !== "dispatch")).toEqual([
    ["report_ui_error", { kind: "ipc_rejected" }],
  ]);
});
