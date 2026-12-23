// Hallazgo: un fallo propio de la interfaz (ampliar, copiar) duraba menos de un
// segundo porque lo borraba el sondeo. Aquí el reloj es ficticio: se ve pasar
// el sondeo y lo que retira, o no, cada fallo.
import { act, renderHook, screen } from "@testing-library/react";
import { core, emit, openView, show } from "../test/harness";
import { useController } from "./useController";

const OWN = "Fallo ficticio de la interfaz";
const cases = openView({ type: "cases", page: 0, cases: [], has_next: false });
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
    result.current.showError(OWN);
  });
  await elapse(5000);
  expect(polls()).toBeGreaterThanOrEqual(5);
  expect(result.current.error).toBe(OWN);
  await act(() => result.current.act({ type: "interact" }, true));
  emit("vault-status");
  await elapse(0);
  expect(result.current.error).toBe(OWN);
});

it("un fallo propio se retira con la siguiente acción de la persona", async () => {
  const result = await mount();
  act(() => {
    result.current.showError(OWN);
  });
  await elapse(2000);
  await act(() => result.current.act({ type: "list", page: 0 }));
  expect(result.current.error).toBeNull();
});

it("un fallo propio se retira cuando el sondeo trae otra pantalla o el bloqueo", async () => {
  const result = await mount();
  act(() => {
    result.current.showError(OWN);
  });
  core.view = openView({ type: "home" });
  await elapse(1000);
  expect(result.current.view.screen.type).toBe("home");
  expect(result.current.error).toBeNull();
  act(() => {
    result.current.showError(OWN);
  });
  core.view = { ...openView({ type: "home" }), locked: true };
  await elapse(1000);
  expect(result.current.error).toBeNull();
  // Desbloquear no saca a nadie de donde vio el fallo.
  act(() => {
    result.current.showError(OWN);
  });
  core.view = openView({ type: "home" });
  await elapse(1000);
  expect(result.current.error).toBe(OWN);
  act(() => {
    result.current.showLocked();
  });
  expect(result.current.error).toBeNull();
});

it("un fallo propio se retira cuando el gesto que falló sale bien", async () => {
  const result = await mount();
  act(() => {
    result.current.showError(OWN);
  });
  act(() => {
    result.current.showError(null);
  });
  expect(result.current.error).toBeNull();
});

it("el rechazo de un intercambio deja de pintarse en cuanto el núcleo vuelve a responder", async () => {
  const result = await mount();
  core.rejection = "Rechazo ficticio";
  await act(() => result.current.act({ type: "list", page: 0 }));
  expect(result.current.error).toBe("Rechazo ficticio");
  core.rejection = undefined;
  await elapse(1000);
  expect(result.current.error).toBeNull();
});

it("el aviso de bloqueo sustituye al mensaje del núcleo hasta su siguiente respuesta", async () => {
  const result = await mount();
  const projection = result.current.view;
  act(() => {
    result.current.showLocked();
  });
  expect(result.current.message).toBe(
    "Almacén bloqueado. Vuelve a elegir el modo.",
  );
  // No se fabrica una proyección con ese texto: el mensaje del núcleo no cambia.
  expect(result.current.view).not.toBe(projection);
  expect(result.current.view.message).toBe("");
  expect(result.current.view.locked).toBe(true);
  core.view = { ...cases, message: "Mensaje del núcleo" };
  await elapse(1000);
  expect(result.current.message).toBe("Mensaje del núcleo");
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
