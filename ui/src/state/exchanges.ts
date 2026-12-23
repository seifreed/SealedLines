// Modelo de los intercambios con el núcleo que aún no han respondido: quién
// los originó, cuáles siguen en curso y qué respuesta vale todavía cuando
// llega. No toca React ni el puente: `useController` lo usa y las pruebas lo
// ejercitan a través de él. Motivo: docs/decisions/0030.
import type { View } from "../ipc/types";

/**
 * Quién origina un intercambio:
 * - `person`: la persona lo pidió. Ocupa la interfaz hasta que responde y su
 *   respuesta es el resultado de lo que pidió.
 * - `stream`: la interfaz lo repite por la persona (las imágenes de la
 *   cámara). No ocupa la interfaz; su respuesta también es un resultado.
 * - `probe`: la interfaz pregunta por su cuenta (sondeo, señal de actividad,
 *   volver a mirar al recuperar el foco). No trae el resultado de nada.
 */
export type Origin = "person" | "stream" | "probe";

/** Lo que identifica a un intercambio enviado mientras espera su respuesta. */
export interface Flight {
  readonly origin: Origin;
  /** Época en la que salió. */
  readonly epoch: number;
  /** Acciones de la persona enviadas hasta que salió, contándolo a él. */
  readonly asked: number;
}

/** Los intercambios en curso. */
export interface Flights {
  /** Lo que no pide la persona no sale mientras haya otro en curso. */
  admits: (origin: Origin) => boolean;
  /** Sale un intercambio. */
  depart: (origin: Origin) => Flight;
  /** Su respuesta, o su fallo, ha llegado. */
  land: (flight: Flight) => void;
  /**
   * Su respuesta sigue valiendo: no ha habido bloqueo desde que salió y, si
   * no lo pidió la persona, tampoco ha pedido ella nada después. Una
   * respuesta de fondo cruzada con una acción puede traer el estado anterior
   * a ella o callar su fallo: se tira, y el siguiente sondeo pregunta otra vez.
   */
  holds: (flight: Flight) => boolean;
  /** El núcleo ha bloqueado: nada de lo que está en curso vale ya. */
  discard: () => void;
  /** Hay alguna acción de la persona en curso. */
  busy: () => boolean;
  /** Resuelve cuando no queda ningún intercambio en curso. */
  idle: () => Promise<void>;
}

export function createFlights(): Flights {
  const count = { epoch: 0, asked: 0, person: 0, background: 0 };
  let waiting: (() => void)[] = [];
  const inFlight = () => count.person + count.background;
  return {
    admits: (origin) => origin === "person" || inFlight() === 0,
    depart: (origin) => {
      if (origin === "person") {
        count.asked++;
        count.person++;
      } else count.background++;
      return { origin, epoch: count.epoch, asked: count.asked };
    },
    land: ({ origin }) => {
      if (origin === "person") count.person--;
      else count.background--;
      if (inFlight() > 0) return;
      const resolved = waiting;
      waiting = [];
      for (const resolve of resolved) resolve();
    },
    holds: (flight) =>
      flight.epoch === count.epoch &&
      (flight.origin === "person" || flight.asked === count.asked),
    discard: () => {
      count.epoch++;
    },
    busy: () => count.person > 0,
    idle: () =>
      inFlight() === 0
        ? Promise.resolve()
        : new Promise((resolve) => {
            waiting.push(resolve);
          }),
  };
}

/** La respuesta saca a la persona de donde estaba: otra pantalla o bloqueo. */
export function leaves(previous: View, next: View): boolean {
  return (
    previous.screen.type !== next.screen.type ||
    (next.locked && !previous.locked)
  );
}

/**
 * La proyección que queda a la vista cuando llega `next`. El fallo de una
 * acción y su ayuda son su resultado: los sustituye el resultado de la
 * siguiente, no una consulta. Si una consulta calla y la persona sigue donde
 * estaba, lo que dijo la última acción continúa a la vista; si la saca de
 * ahí (otra pantalla, el bloqueo), ya no se refiere a lo que tiene delante.
 */
export function afterAnswer(shown: View, next: View, origin: Origin): View {
  const silent =
    origin === "probe" && next.error === null && next.help === null;
  const said = shown.error !== null || shown.help !== null;
  if (!silent || !said || leaves(shown, next)) return next;
  return {
    ...next,
    error: shown.error,
    error_code: shown.error_code,
    help: shown.help,
  };
}
