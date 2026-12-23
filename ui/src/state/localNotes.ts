import type { View } from "../ipc/types";

/**
 * Lo que la interfaz dice por su cuenta, sin tocar la proyección del núcleo:
 * un fallo y un aviso. Ninguno viaja al núcleo ni se guarda.
 */
export interface LocalNotes {
  /**
   * `own` distingue el fallo de un gesto local (ampliar, copiar), que la
   * persona tiene que poder leer, del rechazo de un intercambio, que deja de
   * ser cierto en cuanto el núcleo vuelve a responder.
   */
  error: { message: string; own: boolean } | null;
  /** Aviso que sustituye al mensaje del núcleo hasta su siguiente respuesta. */
  notice: string | null;
}

export const NO_NOTES: LocalNotes = { error: null, notice: null };

/** La respuesta saca a la persona de donde vio el fallo: otra pantalla o bloqueo. */
export function leaves(previous: View, next: View): boolean {
  return (
    previous.screen.type !== next.screen.type ||
    (next.locked && !previous.locked)
  );
}

/**
 * Notas que quedan tras una respuesta del núcleo. El aviso se retira siempre.
 * Un fallo propio sobrevive al sondeo y a los demás intercambios de fondo: se
 * retira con la siguiente acción de la persona o al salir de la pantalla.
 */
export function afterResponse(
  notes: LocalNotes,
  background: boolean,
  left: boolean,
): LocalNotes {
  const kept = notes.error?.own && background && !left ? notes.error : null;
  return kept === notes.error && notes.notice === null
    ? notes
    : { error: kept, notice: null };
}

/** El núcleo ha rechazado un intercambio: su texto sustituye a lo que hubiera. */
export function afterRejection(notes: LocalNotes, message: string): LocalNotes {
  return { ...notes, error: { message, own: false } };
}

/** Un gesto local ha fallado (`message`) o ha salido bien (`null`). */
export function withOwnError(
  notes: LocalNotes,
  message: string | null,
): LocalNotes {
  return { ...notes, error: message === null ? null : { message, own: true } };
}
