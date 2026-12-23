import { useCallback, useEffect, useRef, useState } from "react";
import { dispatch } from "../ipc/dispatch";
import { reportUiError } from "../ipc/report";
import type { Action, View } from "../ipc/types";

/** Envía una acción al núcleo; resuelve a `true` si su respuesta se aplicó. */
export type Act = (action: Action, background?: boolean) => Promise<boolean>;

export interface Controller {
  /** Última proyección aceptada del núcleo. Nunca se modifica aquí. */
  view: View;
  /** Hay una acción del usuario en curso. */
  busy: boolean;
  /** Error que se pinta: el de la interfaz, si lo hay, o el del núcleo. */
  error: string | null;
  act: Act;
  /** Como `act`, para manejadores que no esperan el resultado. */
  send: (action: Action) => void;
  /** Muestra un fallo propio de la interfaz hasta la siguiente respuesta. */
  showError: (message: string) => void;
  /** El núcleo ha bloqueado por su cuenta: descarta lo que hubiera en curso. */
  showLocked: () => void;
}

/** Intervalo del sondeo de estado, en milisegundos. */
const POLL_MS = 1000;
const REJECTED =
  "No se pudo completar la operación. Vuelve a abrir el almacén.";
const LOCKED = "Almacén bloqueado. Vuelve a elegir el modo.";

const EMPTY: View = {
  mode: null,
  locked: true,
  screen: { type: "home" },
  message: "",
  error: null,
  error_code: null,
};

/**
 * Estado de la conversación con el núcleo: la proyección vigente, la acción en
 * curso y el sondeo periódico. Una respuesta que llega después de otra acción
 * más reciente se descarta.
 */
export function useController(): Controller {
  const [view, setView] = useState<View>(EMPTY);
  const [busy, setBusy] = useState(false);
  const [localError, setLocalError] = useState<string | null>(null);
  const sequence = useRef(0);
  const working = useRef(false);

  /** Un intercambio con el núcleo; solo se aplica la respuesta más reciente. */
  const exchange = useCallback(async (action: Action) => {
    working.current = true;
    const id = ++sequence.current;
    try {
      const next = await dispatch(action);
      if (id !== sequence.current) return false;
      setView(next);
      setLocalError(null);
      return true;
    } catch (error) {
      if (id === sequence.current) {
        reportUiError("ipc_rejected");
        setLocalError(typeof error === "string" ? error : REJECTED);
      }
      return false;
    } finally {
      working.current = false;
    }
  }, []);

  /** En segundo plano: se omite si ya hay un intercambio en curso. */
  const attempt = useCallback(
    (action: Action) =>
      working.current ? Promise.resolve(false) : exchange(action),
    [exchange],
  );

  const act = useCallback<Act>(
    async (action, background = false) => {
      if (background) return attempt(action);
      setBusy(true);
      try {
        return await exchange(action);
      } finally {
        setBusy(false);
      }
    },
    [attempt, exchange],
  );

  const send = useCallback((action: Action) => void act(action), [act]);

  const showLocked = useCallback(() => {
    sequence.current++;
    setView({ ...EMPTY, message: LOCKED });
    setLocalError(null);
  }, []);

  useEffect(() => {
    const poll = () => void attempt({ type: "status" });
    poll();
    const timer = setInterval(poll, POLL_MS);
    return () => {
      clearInterval(timer);
    };
  }, [attempt]);

  return {
    view,
    busy,
    error: localError ?? view.error,
    act,
    send,
    showError: setLocalError,
    showLocked,
  };
}
