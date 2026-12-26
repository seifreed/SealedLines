// Modelo de los intercambios con el núcleo que aún no han respondido: quién
// los originó, cuáles siguen en curso y qué respuesta vale todavía cuando
// llega. No toca React ni el puente: `useController` lo usa y las pruebas lo
// ejercitan a través de él. Motivo: docs/decisions/0030.
import type { Action, View } from "../ipc/types";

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
  /** Su puesto en el orden de salida, entre todos los intercambios. */
  readonly order: number;
}

/**
 * Lo que la persona pide para dejar de ver lo que tiene delante. La vista se
 * retira en el acto, sin esperar a que el núcleo responda.
 */
const WITHDRAWS: ReadonlySet<Action["type"]> = new Set(["lock", "panic"]);

/**
 * Lo que la persona pide para irse de donde está: además de lo anterior,
 * salir del modo. Lo que pidió antes ya no puede traerle nada.
 */
const SUPERSEDES: ReadonlySet<Action["type"]> = new Set([...WITHDRAWS, "home"]);

/** La acción retira la vista en cuanto la persona la pide. */
export const withdraws = (action: Action, origin: Origin): boolean =>
  origin === "person" && WITHDRAWS.has(action.type);

/** La acción deja sin valor las respuestas de todo lo que salió antes. */
export const supersedes = (action: Action, origin: Origin): boolean =>
  origin === "person" && SUPERSEDES.has(action.type);

/** Los intercambios en curso. */
export interface Flights {
  /** Lo que no pide la persona no sale mientras haya otro en curso. */
  admits: (origin: Origin) => boolean;
  /**
   * Sale un intercambio. Con `final`, lo que salió antes deja de valer desde
   * ahora mismo, llegue su respuesta antes o después que la de este.
   */
  depart: (origin: Origin, final?: boolean) => Flight;
  /** Su respuesta, o su fallo, ha llegado. */
  land: (flight: Flight) => void;
  /**
   * Su respuesta, o su fallo, sigue valiendo; si vale, queda como la última
   * atendida y las de todo lo que salió antes dejan de valer. Las respuestas
   * se atienden en el orden en que se pidieron: la de algo anterior a lo
   * último atendido se tira, porque trae un estado que el núcleo ya ha
   * dejado atrás (el almacén abierto, después de bloquearlo). Tampoco vale
   * la de fondo si la persona pidió algo después de que saliera: puede traer
   * el estado anterior a la acción o callar su fallo. El siguiente sondeo
   * pregunta otra vez.
   */
  claim: (flight: Flight) => boolean;
  /** El núcleo ha bloqueado: nada de lo que está en curso vale ya. */
  discard: () => void;
  /** Hay alguna acción de la persona en curso. */
  busy: () => boolean;
  /** Resuelve cuando no queda ningún intercambio en curso. */
  idle: () => Promise<void>;
}

export function createFlights(): Flights {
  const count = {
    /** Intercambios que han salido. */
    sent: 0,
    /** Orden de la última acción que pidió la persona. */
    asked: 0,
    /** Orden hasta el que ya no vale ninguna respuesta. */
    settled: 0,
    person: 0,
    background: 0,
  };
  let waiting: (() => void)[] = [];
  const inFlight = () => count.person + count.background;
  return {
    admits: (origin) => origin === "person" || inFlight() === 0,
    depart: (origin, final = false) => {
      const order = ++count.sent;
      if (origin === "person") {
        count.asked = order;
        count.person++;
      } else count.background++;
      if (final) count.settled = order - 1;
      return { origin, order };
    },
    land: ({ origin }) => {
      if (origin === "person") count.person--;
      else count.background--;
      if (inFlight() > 0) return;
      const resolved = waiting;
      waiting = [];
      for (const resolve of resolved) resolve();
    },
    claim: ({ origin, order }) => {
      const current = origin === "person" || order > count.asked;
      if (order <= count.settled || !current) return false;
      count.settled = order;
      return true;
    },
    discard: () => {
      count.settled = count.sent;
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

/**
 * La vista retirada puede volver a pintarse con esta respuesta. Retirada
 * (por un bloqueo o un borrado que pidió la persona, o por un bloqueo que
 * anunció el núcleo), solo la devuelven el resultado de algo que la persona
 * pida después o una proyección bloqueada, que no enseña nada del almacén.
 * Una consulta que diga que sigue abierto no repinta su contenido: si el
 * bloqueo falló, la persona lo lee y decide con la vista vacía.
 */
export function restores(next: View, origin: Origin): boolean {
  return origin === "person" || next.locked;
}

/** La respuesta saca a la persona de donde estaba: otra pantalla o bloqueo. */
export function leaves(previous: View, next: View): boolean {
  return (
    previous.screen.type !== next.screen.type ||
    (next.locked && !previous.locked)
  );
}

const sameList = (a: readonly unknown[], b: readonly unknown[]): boolean =>
  a.length === b.length && a.every((item, index) => sameData(item, b[index]));

function sameFields(a: object, b: object): boolean {
  const fields = Object.entries(a);
  const other = new Map(Object.entries(b));
  return (
    fields.length === other.size &&
    fields.every(
      ([name, value]) => other.has(name) && sameData(value, other.get(name)),
    )
  );
}

/**
 * Dos datos de los que cruzan el puente dicen lo mismo: los mismos valores en
 * los mismos campos y posiciones, sean o no el mismo objeto. Solo compara lo
 * que el puente transporta (JSON); no decide nada sobre su contenido.
 */
export function sameData(a: unknown, b: unknown): boolean {
  if (Object.is(a, b)) return true;
  if (typeof a !== "object" || typeof b !== "object") return false;
  if (a === null || b === null) return false;
  if (Array.isArray(a) || Array.isArray(b))
    return Array.isArray(a) && Array.isArray(b) && sameList(a, b);
  return sameFields(a, b);
}

/**
 * La proyección que queda a la vista cuando llega `next`. El fallo de una
 * acción y su ayuda son su resultado: los sustituye el resultado de la
 * siguiente, no una consulta. Si una consulta calla y la persona sigue donde
 * estaba, lo que dijo la última acción continúa a la vista; si la saca de
 * ahí (otra pantalla, el bloqueo), ya no se refiere a lo que tiene delante.
 *
 * Si lo que queda dice lo mismo que lo que ya había, devuelve `shown`, el
 * mismo objeto: el puente entrega uno nuevo en cada respuesta y el sondeo
 * pregunta cada segundo, y React solo deja de pintar ante el mismo objeto.
 */
export function afterAnswer(shown: View, next: View, origin: Origin): View {
  const silent =
    origin === "probe" && next.error === null && next.help === null;
  const said = shown.error !== null || shown.help !== null;
  const answer: View =
    !silent || !said || leaves(shown, next)
      ? next
      : {
          ...next,
          error: shown.error,
          error_code: shown.error_code,
          help: shown.help,
        };
  return sameData(shown, answer) ? shown : answer;
}
