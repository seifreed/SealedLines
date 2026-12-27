// Estado de la página: qué comprobación está vigente, qué resultado se puede pintar y si los
// mensajes revelados están a la vista. No toca el DOM. Un veredicto solo vale para la entrada con
// la que se pidió: cualquier cambio de archivos o de referencia la sustituye por otra, y lo que
// llegue de una anterior se descarta.

/**
 * @import { ErrorCode, FileIndex } from "../errors.mjs"
 * @import { ChainResult } from "../types.mjs"
 */

/**
 * Lo que la página puede mostrar en el paso del resultado.
 * @typedef {{ kind: "idle" }
 *   | { kind: "checking" }
 *   | { kind: "valid", result: ChainResult }
 *   | { kind: "rejected", code: ErrorCode, file: FileIndex | null }} Outcome
 */
/**
 * Resultado con el que termina una comprobación.
 * @typedef {Extract<Outcome, { kind: "valid" | "rejected" }>} Verdict
 */

/** Estado de una página recién abierta: sin entrada comprobada. */
export function createSession() {
  /** Testigo de la entrada vigente: cada cambio de entrada y cada comprobación estrenan uno. */
  let current = {};
  /** @type {Outcome} */
  let outcome = { kind: "idle" };
  let textShown = false;
  /**
   * Cambia lo que se pinta. Alias y texto vuelven a estar ocultos: verlos se pide para cada
   * resultado, no una vez para todos.
   * @param {Outcome} next
   */
  const show = (next) => {
    outcome = next;
    textShown = false;
  };
  return {
    /** Lo que corresponde pintar ahora. */
    outcome: () => outcome,
    /** Alias y texto de los mensajes revelados están a la vista, porque se ha pedido verlos. */
    textShown: () => textShown,
    /** Muestra u oculta alias y texto del resultado válido que hay; sin él, no hace nada. */
    toggleText() {
      if (outcome.kind === "valid") textShown = !textShown;
    },
    /** Vuelve a ocultar alias y texto, sin tocar el resultado: la persona deja de mirar la página. */
    hideText() {
      textShown = false;
    },
    /** La entrada ha cambiado: el resultado anterior y cualquier comprobación en curso dejan de valer. */
    invalidate() {
      current = {};
      show({ kind: "idle" });
    },
    /**
     * Empieza una comprobación de la entrada actual.
     * @returns {(verdict: Verdict) => boolean} Entrega el veredicto; devuelve `false`, sin
     *   cambiar nada, si la entrada cambió o se pidió otra comprobación mientras tanto.
     */
    begin() {
      const own = {};
      current = own;
      show({ kind: "checking" });
      return (verdict) => {
        if (own !== current) return false;
        show(verdict);
        return true;
      };
    },
  };
}

/** @typedef {ReturnType<typeof createSession>} Session */
