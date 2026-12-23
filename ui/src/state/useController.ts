import { useCallback, useEffect, useRef, useState } from "react";
import { BLANK_VIEW } from "../ipc/blank";
import { dispatch } from "../ipc/dispatch";
import { subscribe } from "../ipc/events";
import { reportUiError } from "../ipc/report";
import type { Action, View } from "../ipc/types";
import { useMessages } from "../i18n/I18nProvider";
import {
  NO_NOTES,
  afterRejection,
  afterResponse,
  leaves,
  withOwnError,
  type LocalNotes,
} from "./localNotes";

/** Envía una acción al núcleo; resuelve a `true` si su respuesta se aplicó. */
export type Act = (action: Action, background?: boolean) => Promise<boolean>;

/** Envía una acción sin esperar su resultado. */
export type Send = (action: Action) => void;

/** Muestra un fallo de un gesto local; con `null` lo retira. */
export type ShowError = (message: string | null) => void;

export interface Controller {
  /** Última proyección aceptada del núcleo. Nunca se modifica aquí. */
  view: View;
  /** Hay una acción del usuario en curso. */
  busy: boolean;
  /** Error que se pinta: el de la interfaz, si lo hay, o el del núcleo. */
  error: string | null;
  /** Mensaje que se pinta: el aviso de la interfaz, si lo hay, o el del núcleo. */
  message: string;
  act: Act;
  /** Como `act`, para manejadores que no esperan el resultado. */
  send: Send;
  /**
   * Fallo propio de la interfaz. No lo borran el sondeo ni los intercambios de
   * fondo: dura hasta la siguiente acción, otra pantalla o el bloqueo.
   */
  showError: ShowError;
  /** El núcleo ha bloqueado por su cuenta: descarta lo que hubiera en curso. */
  showLocked: () => void;
}

/** Intervalo del sondeo de estado, en milisegundos. */
const POLL_MS = 1000;

/**
 * Los intercambios con el núcleo. Solo se aplica la respuesta más reciente, y
 * uno de fondo se omite si ya hay otro en curso.
 */
function useExchanges() {
  const [view, setView] = useState<View>(BLANK_VIEW);
  const [notes, setNotes] = useState<LocalNotes>(NO_NOTES);
  const sequence = useRef(0);
  const working = useRef(false);
  /** La proyección aplicada, para saber si la siguiente cambia de pantalla. */
  const applied = useRef<View>(BLANK_VIEW);
  const { rejected } = useMessages().errors;

  const exchange = useCallback(
    async (action: Action, background: boolean) => {
      working.current = true;
      const id = ++sequence.current;
      try {
        const next = await dispatch(action);
        if (id !== sequence.current) return false;
        const left = leaves(applied.current, next);
        applied.current = next;
        setView(next);
        setNotes((current) => afterResponse(current, background, left));
        return true;
      } catch (error) {
        if (id === sequence.current) {
          reportUiError("ipc_rejected");
          const message = typeof error === "string" ? error : rejected;
          setNotes((current) => afterRejection(current, message));
        }
        return false;
      } finally {
        working.current = false;
      }
    },
    [rejected],
  );

  const attempt = useCallback(
    (action: Action) =>
      working.current ? Promise.resolve(false) : exchange(action, true),
    [exchange],
  );

  /** Sustituye la proyección sin el núcleo y descarta la respuesta pendiente. */
  const replace = useCallback((next: View, notice: string) => {
    sequence.current++;
    applied.current = next;
    setView(next);
    setNotes({ error: null, notice });
  }, []);

  return { view, notes, setNotes, exchange, attempt, replace };
}

/**
 * Estado de la conversación con el núcleo: la proyección vigente, la acción en
 * curso, el sondeo periódico y lo que la interfaz dice por su cuenta.
 */
export function useController(): Controller {
  const { view, notes, setNotes, exchange, attempt, replace } = useExchanges();
  const [busy, setBusy] = useState(false);
  const { locked } = useMessages().errors;

  const act = useCallback<Act>(
    async (action, background = false) => {
      if (background) return attempt(action);
      setBusy(true);
      try {
        return await exchange(action, false);
      } finally {
        setBusy(false);
      }
    },
    [attempt, exchange],
  );

  const send = useCallback((action: Action) => void act(action), [act]);

  const showError = useCallback<ShowError>(
    (message) => {
      setNotes((current) => withOwnError(current, message));
    },
    [setNotes],
  );

  const showLocked = useCallback(() => {
    replace(BLANK_VIEW, locked);
  }, [replace, locked]);

  useEffect(() => {
    const poll = () => void attempt({ type: "status" });
    poll();
    const timer = setInterval(poll, POLL_MS);
    // El núcleo pide refrescar el estado sin esperar al siguiente sondeo.
    const stop = subscribe("vault-status", poll);
    return () => {
      clearInterval(timer);
      stop();
    };
  }, [attempt]);

  return {
    view,
    busy,
    error: notes.error?.message ?? view.error,
    message: notes.notice ?? view.message,
    act,
    send,
    showError,
    showLocked,
  };
}
