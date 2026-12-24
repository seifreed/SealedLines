// Núcleo simulado que retiene sus respuestas: la prueba decide cuándo llega
// cada una y en qué orden. Lo usan las pruebas de los intercambios.
import { act, renderHook } from "@testing-library/react";
import { onTestFinished, vi } from "vitest";
import type { Action } from "../ipc/types";
import { useController } from "../state/useController";
import { core, type View } from "./harness";

/**
 * Núcleo que retiene cada respuesta hasta que la prueba la suelta. A una
 * consulta responde con el estado vigente, sin fallo; a una acción, con lo
 * que la prueba le dé.
 */
export function heldCore(state: View) {
  const waiting: {
    action: Action;
    release: (view: View) => void;
    reject: (reason: unknown) => void;
  }[] = [];
  const current = { state };
  core.answer = (action) =>
    new Promise<View>((resolve, reject) => {
      waiting.push({ action, release: resolve, reject });
    });
  /** La petición más antigua de ese tipo que sigue esperando. */
  const oldest = (type: Action["type"]) => {
    const index = waiting.findIndex((held) => held.action.type === type);
    const [held] = waiting.splice(index, index < 0 ? 0 : 1);
    if (!held) throw new Error(`Nadie espera ${type}`);
    return held;
  };
  /** Suelta la respuesta más antigua de ese tipo. */
  const answer = async (type: Action["type"], view?: View) => {
    const held = oldest(type);
    if (view)
      current.state = { ...view, error: null, error_code: null, help: null };
    await act(async () => {
      held.release(view ?? current.state);
      await Promise.resolve();
    });
  };
  /** El adaptador rechaza la petición más antigua de ese tipo. */
  const fail = async (type: Action["type"]) => {
    const held = oldest(type);
    await act(async () => {
      held.reject({ key: "task_failed" });
      await Promise.resolve();
    });
  };
  const inFlight = () => waiting.map((held) => held.action.type);
  return { answer, fail, inFlight };
}

/** Deja pasar `ms` de reloj ficticio con sus sondeos. */
export const elapse = (ms: number) =>
  act(() => vi.advanceTimersByTimeAsync(ms));

/** Con el reloj detenido no hay más sondeo que el que la prueba deja pasar. */
function stopClock() {
  vi.useFakeTimers();
  return () => {
    vi.useRealTimers();
  };
}

export async function mountController(state: View) {
  onTestFinished(stopClock());
  const held = heldCore(state);
  const { result } = renderHook(() => useController());
  await elapse(0);
  await held.answer("status");
  return { result, ...held };
}
