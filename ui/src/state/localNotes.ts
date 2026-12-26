import type { Rejection } from "../ipc/text";
import { sameData, type Origin } from "./exchanges";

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

/**
 * Notas que quedan tras una respuesta del núcleo. El aviso se retira siempre.
 * El fallo de un gesto sobrevive al sondeo y a los demás intercambios de
 * fondo: se retira con la siguiente acción de la persona o al salir de la
 * pantalla. El de un intercambio deja de ser cierto en cuanto el núcleo
 * vuelve a responder.
 */
export function afterResponse(
  notes: LocalNotes,
  origin: Origin,
  left: boolean,
): LocalNotes {
  const kept =
    notes.error?.kind === "gesture" && origin !== "person" && !left
      ? notes.error
      : null;
  return kept === notes.error && !notes.locked
    ? notes
    : { error: kept, locked: false };
}

/**
 * Un intercambio no se completó: su motivo sustituye a lo que hubiera. Si ya
 * se decía ese mismo motivo, las notas son las mismas: mientras el núcleo no
 * responde, el sondeo falla cada segundo y no hay nada nuevo que pintar.
 */
export function afterRejection(
  notes: LocalNotes,
  rejection: Rejection | null,
): LocalNotes {
  const error: LocalError = { kind: "exchange", rejection };
  return sameData(notes.error, error) ? notes : { ...notes, error };
}

/**
 * Un gesto local ha fallado (`gesture`) o ha salido bien (`null`). Que salga
 * bien retira el fallo de un gesto, no el de un intercambio: que el núcleo no
 * responde sigue siendo cierto aunque se haya podido copiar o ampliar.
 */
export function withGesture(
  notes: LocalNotes,
  gesture: Gesture | null,
): LocalNotes {
  if (gesture !== null)
    return { ...notes, error: { kind: "gesture", gesture } };
  return notes.error?.kind === "gesture" ? { ...notes, error: null } : notes;
}
