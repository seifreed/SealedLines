import { useCallback, useEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { BLANK_VIEW, WITHDRAWN_VIEW } from "../ipc/blank";
import { dispatch, rejectionOf } from "../ipc/dispatch";
import { subscribe } from "../ipc/events";
import { reportUiError } from "../ipc/report";
import type { Action, View } from "../ipc/types";
import {
  afterAnswer,
  createFlights,
  leaves,
  restores,
  supersedes,
  withdraws,
  type Origin,
} from "./exchanges";
import {
  NO_NOTES,
  afterRejection,
  afterResponse,
  withGesture,
  type Gesture,
  type LocalNotes,
} from "./localNotes";

/**
 * Envía una acción al núcleo; resuelve a `true` si el núcleo la atendió y su
 * respuesta seguía valiendo al llegar. Sin `origin`, la pide la persona.
 */
export type Act = (action: Action, origin?: Origin) => Promise<boolean>;

/** Envía una acción de la persona sin esperar su resultado. */
export type Send = (action: Action) => void;

/** Muestra el fallo de un gesto local; con `null` lo retira. */
export type ShowError = (gesture: Gesture | null) => void;

/**
 * Pregunta el estado al núcleo cuando no queda ningún intercambio en curso;
 * resuelve a `true` si respondió. Que responda no devuelve lo que la persona
 * retiró de la vista.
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
  /**
   * El núcleo ha bloqueado por su cuenta: retira lo que hubiera a la vista y
   * descarta lo que hubiera en curso.
   */
  showLocked: () => void;
}

/** Cambia lo que la interfaz dice por su cuenta, a partir de lo que decía. */
type Note = (change: (current: LocalNotes) => LocalNotes) => void;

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
  /** Respondió, pero la vista está retirada y su respuesta no la devuelve. */
  | "withheld"
  /** El adaptador lo rechazó. */
  | "failed";

/** El núcleo lo atendió y su respuesta seguía valiendo al llegar. */
const answered = (outcome: Outcome) =>
  outcome === "applied" || outcome === "withheld";

/**
 * Los intercambios con el núcleo. Cada respuesta que sigue valiendo se
 * aplica al llegar; cuáles valen lo decide `exchanges.ts`. Bloquear y borrar
 * retiran la vista en cuanto se piden: lo que hubiera a la vista sale del
 * documento antes de que el núcleo responda, y no vuelve si no responde.
 */
function useExchanges() {
  const [view, setView] = useState<View>(BLANK_VIEW);
  const [notes, setNotes] = useState<LocalNotes>(NO_NOTES);
  const [busy, setBusy] = useState(false);
  const [flights] = useState(createFlights);
  /** La proyección a la vista, para saber qué cambia la siguiente. */
  const shown = useRef<View>(BLANK_VIEW);
  /** Las notas y la ocupación a la vista, para lo mismo. */
  const said = useRef<LocalNotes>(NO_NOTES);
  const occupied = useRef(false);
  /** La vista se ha retirado y nada la ha devuelto todavía. */
  const withdrawn = useRef(false);

  // Los tres estados se escriben solo por aquí, y solo si cambian. Pedir a
  // React que guarde lo que ya tiene no es gratis: tras un cambio real, la
  // siguiente petición idéntica vuelve a ejecutar el árbol una vez, y el
  // sondeo haría una cada segundo.
  const project = useCallback((next: View) => {
    if (next === shown.current) return;
    shown.current = next;
    setView(next);
  }, []);
  const note = useCallback<Note>((change) => {
    const next = change(said.current);
    if (next === said.current) return;
    said.current = next;
    setNotes(next);
  }, []);
  const occupy = useCallback(() => {
    const next = flights.busy();
    if (next === occupied.current) return;
    occupied.current = next;
    setBusy(next);
  }, [flights]);

  const withdraw = useCallback(
    (blank: View, notes: LocalNotes) => {
      withdrawn.current = true;
      project(blank);
      note(() => notes);
    },
    [project, note],
  );

  const exchange = useCallback(
    async (action: Action, origin: Origin): Promise<Outcome> => {
      if (!flights.admits(origin)) return "skipped";
      const flight = flights.depart(origin, supersedes(action, origin));
      // En el acto: el contenido sale del documento antes de devolver el
      // control a quien lo pidió, no en el siguiente turno de React.
      if (withdraws(action, origin))
        flushSync(() => {
          withdraw(WITHDRAWN_VIEW, NO_NOTES);
        });
      occupy();
      try {
        const next = await dispatch(action);
        if (!flights.claim(flight)) return "stale";
        if (withdrawn.current && !restores(next, origin)) return "withheld";
        withdrawn.current = false;
        const left = leaves(shown.current, next);
        project(afterAnswer(shown.current, next, origin));
        note((current) => afterResponse(current, origin, left));
        return "applied";
      } catch (error) {
        if (!flights.claim(flight)) return "stale";
        reportUiError("ipc_rejected");
        const rejection = rejectionOf(error);
        note((current) => afterRejection(current, rejection));
        return "failed";
      } finally {
        flights.land(flight);
        occupy();
      }
    },
    [flights, withdraw, project, note, occupy],
  );

  const refresh = useCallback<Refresh>(async () => {
    for (;;) {
      await flights.idle();
      const outcome = await exchange({ type: "status" }, "probe");
      if (outcome !== "skipped" && outcome !== "stale")
        return answered(outcome);
    }
  }, [flights, exchange]);

  /**
   * El núcleo ha bloqueado por su cuenta: se retira lo que hubiera en
   * pantalla sin esperarle y se descartan las respuestas pendientes. Solo se
   * avisa del bloqueo si había un almacén abierto que bloquear.
   */
  const blank = useCallback(() => {
    flights.discard();
    withdraw(BLANK_VIEW, { error: null, locked: !shown.current.locked });
  }, [flights, withdraw]);

  return { view, notes, busy, note, exchange, refresh, blank };
}

/**
 * Estado de la conversación con el núcleo: la proyección vigente, las
 * acciones en curso, el sondeo periódico y lo que la interfaz dice por su
 * cuenta.
 */
export function useController(): Controller {
  const { view, notes, busy, note, exchange, refresh, blank } = useExchanges();

  const act = useCallback<Act>(
    async (action, origin = "person") =>
      answered(await exchange(action, origin)),
    [exchange],
  );

  const send = useCallback((action: Action) => void act(action), [act]);

  const showError = useCallback<ShowError>(
    (gesture) => {
      note((current) => withGesture(current, gesture));
    },
    [note],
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
