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
  /** Con `slow`, el núcleo no responde hasta que la prueba llama a `respond`. */
  const kernel = { slow: false, waiting: [] as (() => void)[] };
  const refresh: Refresh = () => {
    refreshed.times++;
    if (!kernel.slow) return Promise.resolve(answer.sends);
    return new Promise((resolve) => {
      kernel.waiting.push(() => {
        resolve(answer.sends);
      });
    });
  };
  /** El núcleo responde a todo lo que la cubierta le ha preguntado. */
  const respond = async () => {
    await act(async () => {
      for (const answerNow of kernel.waiting.splice(0)) answerNow();
      await Promise.resolve();
    });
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
    slowCore: kernel,
    respond,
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

it("cubierta: los avisos del núcleo cubren, bloquean y descubren, y cubrir o bloquear retira los diálogos", async () => {
  const { hook, refreshed, onLock, onHide } = mount();
  emit("privacy-cover");
  expect(hook.result.current.covered).toBe(true);
  expect(onHide).toHaveBeenCalledOnce();
  emit("privacy-lock");
  expect(onLock).toHaveBeenCalledOnce();
  expect(onHide).toHaveBeenCalledTimes(2);
  await act(async () => {
    core.listeners.get("privacy-focus")?.();
    await Promise.resolve();
  });
  expect(refreshed.times).toBe(1);
  expect(hook.result.current.covered).toBe(false);
});

it("cubierta: otra pérdida de foco mientras el núcleo responde la mantiene", async () => {
  const { hook, slowCore, respond } = mount();
  slowCore.slow = true;
  act(() => {
    window.dispatchEvent(new Event("blur"));
    window.dispatchEvent(new Event("focus"));
    window.dispatchEvent(new Event("blur"));
  });
  await respond();
  expect(hook.result.current.covered).toBe(true);
  // Con el foco de vuelta se pregunta otra vez, y esa respuesta sí descubre.
  act(() => {
    window.dispatchEvent(new Event("focus"));
  });
  await respond();
  expect(hook.result.current.covered).toBe(false);
});

it("cubierta: otro aviso de cubrir mientras el núcleo responde la mantiene", async () => {
  const { hook, slowCore, respond } = mount();
  slowCore.slow = true;
  emit("privacy-cover");
  emit("privacy-focus");
  emit("privacy-cover");
  await respond();
  expect(hook.result.current.covered).toBe(true);
  emit("privacy-focus");
  await respond();
  expect(hook.result.current.covered).toBe(false);
});

it("cubierta: dos peticiones de descubrir cruzadas con una cobertura; solo vale la posterior a ella", async () => {
  const { hook, slowCore, respond } = mount();
  slowCore.slow = true;
  emit("privacy-cover");
  emit("privacy-focus");
  emit("privacy-cover");
  const [first] = slowCore.waiting.splice(0);
  emit("privacy-focus");
  await act(async () => {
    first?.();
    await Promise.resolve();
  });
  expect(hook.result.current.covered).toBe(true);
  await respond();
  expect(hook.result.current.covered).toBe(false);
});

it("cubierta: no se descubre si la ventana ya no tiene el foco cuando el núcleo responde", async () => {
  const { hook, slowCore, respond } = mount();
  slowCore.slow = true;
  emit("privacy-cover");
  emit("privacy-focus");
  focused.value = false;
  await respond();
  expect(hook.result.current.covered).toBe(true);
  focused.value = true;
  act(() => {
    hook.result.current.uncover();
  });
  await respond();
  expect(hook.result.current.covered).toBe(false);
});

it("cubierta: se cubre en el acto, sin esperar al siguiente turno", async () => {
  const { hook, respond } = mount();
  // Dentro de `act` nada se pinta hasta salir, salvo lo que se pinta en el acto.
  act(() => {
    core.listeners.get("privacy-cover")?.();
    expect(hook.result.current.covered).toBe(true);
  });
  act(() => {
    hook.result.current.uncover();
  });
  await respond();
  expect(hook.result.current.covered).toBe(false);
  act(() => {
    window.dispatchEvent(new Event("blur"));
    expect(hook.result.current.covered).toBe(true);
  });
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
