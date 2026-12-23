import { useCallback, useEffect, useRef, useState } from "react";
import { dispatch } from "../ipc/dispatch";
import { reportUiError } from "../ipc/report";
import type { Action, View } from "../ipc/types";
import { useMessages } from "../i18n/I18nProvider";

/** Envía una acción al núcleo; resuelve a `true` si su respuesta se aplicó. */
export type Act = (action: Action, background?: boolean) => Promise<boolean>;

/** Envía una acción sin esperar su resultado. */
export type Send = (action: Action) => void;

export interface Controller {
  /** Última proyección aceptada del núcleo. Nunca se modifica aquí. */
  view: View;
  /** Hay una acción del usuario en curso. */
  busy: boolean;
  /** Error que se pinta: el de la interfaz, si lo hay, o el del núcleo. */
  error: string | null;
  act: Act;
  /** Como `act`, para manejadores que no esperan el resultado. */
  send: Send;
  /** Muestra un fallo propio de la interfaz hasta la siguiente respuesta. */
  showError: (message: string) => void;
  /** El núcleo ha bloqueado por su cuenta: descarta lo que hubiera en curso. */
  showLocked: () => void;
}

/** Intervalo del sondeo de estado, en milisegundos. */
const POLL_MS = 1000;

/**
 * Proyección hasta que el núcleo responde por primera vez: la pantalla de
 * inicio, que no tiene formularios. Los límites reales llegan con la primera
 * respuesta; aquí no se adelanta ninguno.
 */
const EMPTY: View = {
  mode: null,
  locked: true,
  screen: { type: "home" },
  message: "",
  error: null,
  error_code: null,
  help: null,
  limits: { phrase_min_chars: 0, phrase_max_bytes: 0, label_max_chars: 0 },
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
  const { rejected, locked } = useMessages().errors;

  /** Un intercambio con el núcleo; solo se aplica la respuesta más reciente. */
  const exchange = useCallback(
    async (action: Action) => {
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
          setLocalError(typeof error === "string" ? error : rejected);
        }
        return false;
      } finally {
        working.current = false;
      }
    },
    [rejected],
  );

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
    setView({ ...EMPTY, message: locked });
    setLocalError(null);
  }, [locked]);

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
