import { useCallback, useEffect, useRef, useState } from "react";
import { BLANK_VIEW } from "../ipc/blank";
import { dispatch, rejectionOf } from "../ipc/dispatch";
import { subscribe } from "../ipc/events";
import { reportUiError } from "../ipc/report";
import type { Action, View } from "../ipc/types";
import { afterAnswer, createFlights, leaves, type Origin } from "./exchanges";
import {
  NO_NOTES,
  afterRejection,
  afterResponse,
  withGesture,
  type Gesture,
  type LocalNotes,
} from "./localNotes";

/**
 * Envía una acción al núcleo; resuelve a `true` si su respuesta se aplicó.
 * Sin `origin`, la pide la persona.
 */
export type Act = (action: Action, origin?: Origin) => Promise<boolean>;

/** Envía una acción de la persona sin esperar su resultado. */
export type Send = (action: Action) => void;

/** Muestra el fallo de un gesto local; con `null` lo retira. */
export type ShowError = (gesture: Gesture | null) => void;

/**
 * Pregunta el estado al núcleo cuando no queda ningún intercambio en curso;
 * resuelve a `true` si respondió.
 */
export type Refresh = () => Promise<boolean>;

export interface Controller {
  /**
   * Lo que el núcleo proyecta: su última respuesta, con el fallo y la ayuda
   * de la última acción mientras una consulta no diga otra cosa.
   */
  view: View;
  /** Hay alguna acción de la persona en curso. */
  busy: boolean;
  /**
   * Lo que la interfaz dice por su cuenta, sin redactar: `Notices` lo
   * antepone a lo que diga el núcleo y lo escribe en el idioma activo.
   */
  notes: LocalNotes;
  act: Act;
  /** Como `act`, para manejadores que no esperan el resultado. */
  send: Send;
  refresh: Refresh;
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

/** Cómo terminó un intercambio. */
type Outcome =
  /** Su respuesta está a la vista. */
  | "applied"
  /** No llegó a salir: había otro en curso. */
  | "skipped"
  /** Respondió, pero su respuesta ya no valía. */
  | "stale"
  /** El adaptador lo rechazó. */
  | "failed";

/**
 * Los intercambios con el núcleo. Cada respuesta que sigue valiendo se
 * aplica al llegar; cuáles valen lo decide `exchanges.ts`.
 */
function useExchanges() {
  const [view, setView] = useState<View>(BLANK_VIEW);
  const [notes, setNotes] = useState<LocalNotes>(NO_NOTES);
  const [busy, setBusy] = useState(false);
  const [flights] = useState(createFlights);
  /** La proyección a la vista, para saber qué cambia la siguiente. */
  const shown = useRef<View>(BLANK_VIEW);

  const exchange = useCallback(
    async (action: Action, origin: Origin): Promise<Outcome> => {
      if (!flights.admits(origin)) return "skipped";
      const flight = flights.depart(origin);
      setBusy(flights.busy());
      try {
        const next = await dispatch(action);
        if (!flights.holds(flight)) return "stale";
        const left = leaves(shown.current, next);
        shown.current = afterAnswer(shown.current, next, origin);
        setView(shown.current);
        setNotes((current) => afterResponse(current, origin, left));
        return "applied";
      } catch (error) {
        if (!flights.holds(flight)) return "stale";
        reportUiError("ipc_rejected");
        const rejection = rejectionOf(error);
        setNotes((current) => afterRejection(current, rejection));
        return "failed";
      } finally {
        flights.land(flight);
        setBusy(flights.busy());
      }
    },
    [flights],
  );

  const refresh = useCallback<Refresh>(async () => {
    for (;;) {
      await flights.idle();
      const outcome = await exchange({ type: "status" }, "probe");
      if (outcome === "applied" || outcome === "failed")
        return outcome === "applied";
    }
  }, [flights, exchange]);

  /**
   * El núcleo ha bloqueado por su cuenta: se retira lo que hubiera en
   * pantalla sin esperarle y se descartan las respuestas pendientes. Solo se
   * avisa del bloqueo si había un almacén abierto que bloquear.
   */
  const blank = useCallback(() => {
    flights.discard();
    const wasOpen = !shown.current.locked;
    shown.current = BLANK_VIEW;
    setView(BLANK_VIEW);
    setNotes({ error: null, locked: wasOpen });
  }, [flights]);

  return { view, notes, busy, setNotes, exchange, refresh, blank };
}

/**
 * Estado de la conversación con el núcleo: la proyección vigente, las
 * acciones en curso, el sondeo periódico y lo que la interfaz dice por su
 * cuenta.
 */
export function useController(): Controller {
  const { view, notes, busy, setNotes, exchange, refresh, blank } =
    useExchanges();

  const act = useCallback<Act>(
    async (action, origin = "person") =>
      (await exchange(action, origin)) === "applied",
    [exchange],
  );

  const send = useCallback((action: Action) => void act(action), [act]);

  const showError = useCallback<ShowError>(
    (gesture) => {
      setNotes((current) => withGesture(current, gesture));
    },
    [setNotes],
  );

  useEffect(() => {
    const poll = () => void exchange({ type: "status" }, "probe");
    poll();
    const timer = setInterval(poll, POLL_MS);
    // El núcleo pide refrescar el estado sin esperar al siguiente sondeo.
    const stop = subscribe("vault-status", poll);
    return () => {
      clearInterval(timer);
      stop();
    };
  }, [exchange]);

  return {
    view,
    busy,
    notes,
    act,
    send,
    refresh,
    showError,
    showLocked: blank,
  };
}
