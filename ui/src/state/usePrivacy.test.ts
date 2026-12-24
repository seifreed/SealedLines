import { act, renderHook } from "@testing-library/react";
import type { Action } from "../ipc/types";
import { core, emit } from "../test/harness";
import type { Origin } from "./exchanges";
import type { Act, Refresh } from "./useController";
import { usePrivacy } from "./usePrivacy";

type Listener = (event: Event) => void;

/**
 * Monta la cubierta con un controlador simulado y da acceso a lo que escucha
 * en la ventana. jsdom no permite fabricar un evento con `isTrusted`, así que
 * la señal de actividad se entrega llamando al manejador registrado.
 */
function mount(sends = true) {
  const listen = vi.spyOn(window, "addEventListener");
  const unlisten = vi.spyOn(window, "removeEventListener");
  const sent: [Action, Origin | undefined][] = [];
  const answer = { sends };
  const controllerAct: Act = (action, origin) => {
    sent.push([action, origin]);
    return Promise.resolve(answer.sends);
  };
  /** Veces que la cubierta ha pedido refrescar el estado. */
  const refreshed = { times: 0 };
  const refresh: Refresh = () => {
    refreshed.times++;
    return Promise.resolve(answer.sends);
  };
  const onLock = vi.fn();
  const onHide = vi.fn();
  const hook = renderHook(() =>
    usePrivacy({ act: controllerAct, refresh, onLock, onHide }),
  );
  const handler = (type: string): Listener => {
    const found = listen.mock.calls.find(([name]) => name === type)?.[1];
    if (typeof found !== "function") throw new Error(`Nadie escucha ${type}`);
    return found;
  };
  const gesture = async (type: string, trusted = true) => {
    await act(async () => {
      handler(type)({ isTrusted: trusted } as Event);
      await Promise.resolve();
    });
  };
  return {
    hook,
    sent,
    refreshed,
    answer,
    onLock,
    onHide,
    gesture,
    listen,
    unlisten,
  };
}

/** Si la ventana tiene el foco, según el navegador. */
const focused = { value: true };
beforeEach(() => {
  vi.useFakeTimers({ now: 1_000_000 });
  focused.value = true;
  vi.spyOn(document, "hasFocus").mockImplementation(() => focused.value);
});
afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

const INTERACT = [{ type: "interact" }, "probe"];

it("actividad: un gesto real con la ventana enfocada avisa al núcleo, como consulta y por el controlador", async () => {
  const { sent, gesture } = mount();
  await gesture("pointerdown");
  expect(sent).toEqual([INTERACT]);
  // El puente con el núcleo no se toca por otro camino.
  expect(core.calls).toEqual([]);
});

it("actividad: se avisa como mucho una vez cada quince segundos, con ratón o con teclado", async () => {
  const { sent, gesture } = mount();
  await gesture("pointerdown");
  await gesture("keydown");
  vi.advanceTimersByTime(15_000);
  await gesture("pointerdown");
  expect(sent).toEqual([INTERACT]);
  vi.advanceTimersByTime(1);
  await gesture("keydown");
  expect(sent).toEqual([INTERACT, INTERACT]);
});

it("actividad: no cuenta un evento sintético ni un gesto con la ventana sin foco", async () => {
  const { sent, gesture } = mount();
  await gesture("pointerdown", false);
  await gesture("keydown", false);
  focused.value = false;
  await gesture("pointerdown");
  expect(sent).toEqual([]);
  focused.value = true;
  await gesture("pointerdown");
  expect(sent).toEqual([INTERACT]);
});

it("actividad: si el aviso no llega a enviarse, el siguiente gesto lo reintenta", async () => {
  const { sent, answer, gesture } = mount(false);
  await gesture("pointerdown");
  await gesture("keydown");
  expect(sent).toEqual([INTERACT, INTERACT]);
  answer.sends = true;
  await gesture("pointerdown");
  await gesture("keydown");
  expect(sent).toEqual([INTERACT, INTERACT, INTERACT]);
});

it("cubierta: perder el foco cubre y retira los diálogos; solo se descubre si el núcleo responde", async () => {
  const { hook, sent, refreshed, answer, onHide } = mount(false);
  act(() => {
    window.dispatchEvent(new Event("blur"));
  });
  expect(hook.result.current.covered).toBe(true);
  expect(onHide).toHaveBeenCalledOnce();
  await act(async () => {
    window.dispatchEvent(new Event("focus"));
    await Promise.resolve();
  });
  // No envía nada por su cuenta: pide al controlador que refresque.
  expect(sent).toEqual([]);
  expect(refreshed.times).toBe(1);
  expect(hook.result.current.covered).toBe(true);
  answer.sends = true;
  await act(async () => {
    hook.result.current.uncover();
    await Promise.resolve();
  });
  expect(hook.result.current.covered).toBe(false);
});

it("cubierta: los avisos del núcleo cubren, bloquean y descubren", async () => {
  const { hook, refreshed, onLock, onHide } = mount();
  emit("privacy-cover");
  expect(hook.result.current.covered).toBe(true);
  expect(onHide).not.toHaveBeenCalled();
  emit("privacy-lock");
  expect(onLock).toHaveBeenCalledOnce();
  expect(onHide).toHaveBeenCalledOnce();
  await act(async () => {
    core.listeners.get("privacy-focus")?.();
    await Promise.resolve();
  });
  expect(refreshed.times).toBe(1);
  expect(hook.result.current.covered).toBe(false);
});

it("cubierta: al desmontar deja de escuchar la ventana y al núcleo", async () => {
  const { hook, listen, unlisten } = mount();
  const listened = listen.mock.calls.map(([type, handler]) => [type, handler]);
  expect(listened.map(([type]) => type)).toEqual(
    expect.arrayContaining(["blur", "focus", "pointerdown", "keydown"]),
  );
  hook.unmount();
  for (const pair of listened)
    expect(unlisten.mock.calls.map(([type, h]) => [type, h])).toContainEqual(
      pair,
    );
  await vi.waitFor(() => expect(core.listeners.size).toBe(0));
});
