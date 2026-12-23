import type { Rejection } from "../ipc/text";
import type { View } from "../ipc/types";

/** Gesto local que puede fallar sin que el núcleo intervenga. */
export type Gesture = "zoom" | "copy";

/**
 * Fallo que la interfaz dice por su cuenta. Se guarda qué pasó, nunca un
 * texto: se redacta al pintar, en el idioma que esté activo entonces.
 */
export type LocalError =
  /** Un gesto local ha fallado: la persona tiene que poder leerlo. */
  | { kind: "gesture"; gesture: Gesture }
  /**
   * Un intercambio con el núcleo no se completó. `rejection` es el motivo
   * que dio el adaptador; nulo si no dio ninguno reconocible.
   */
  | { kind: "exchange"; rejection: Rejection | null };

/**
 * Lo que la interfaz dice por su cuenta, sin tocar la proyección del núcleo:
 * un fallo y un aviso. Ninguno viaja al núcleo ni se guarda.
 */
export interface LocalNotes {
  error: LocalError | null;
  /** El núcleo avisó de un bloqueo: sustituye a su aviso hasta que responda. */
  locked: boolean;
}

export const NO_NOTES: LocalNotes = { error: null, locked: false };

/** La respuesta saca a la persona de donde vio el fallo: otra pantalla o bloqueo. */
export function leaves(previous: View, next: View): boolean {
  return (
    previous.screen.type !== next.screen.type ||
    (next.locked && !previous.locked)
  );
}

/**
 * Notas que quedan tras una respuesta del núcleo. El aviso se retira siempre.
 * El fallo de un gesto sobrevive al sondeo y a los demás intercambios de
 * fondo: se retira con la siguiente acción de la persona o al salir de la
 * pantalla. El de un intercambio deja de ser cierto en cuanto el núcleo
 * vuelve a responder.
 */
export function afterResponse(
  notes: LocalNotes,
  background: boolean,
  left: boolean,
): LocalNotes {
  const kept =
    notes.error?.kind === "gesture" && background && !left ? notes.error : null;
  return kept === notes.error && !notes.locked
    ? notes
    : { error: kept, locked: false };
}

/** Un intercambio no se completó: su motivo sustituye a lo que hubiera. */
export function afterRejection(
  notes: LocalNotes,
  rejection: Rejection | null,
): LocalNotes {
  return { ...notes, error: { kind: "exchange", rejection } };
}

/** Un gesto local ha fallado (`gesture`) o ha salido bien (`null`). */
export function withGesture(
  notes: LocalNotes,
  gesture: Gesture | null,
): LocalNotes {
  return {
    ...notes,
    error: gesture === null ? null : { kind: "gesture", gesture },
  };
}
