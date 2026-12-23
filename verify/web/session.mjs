// Estado de la página: qué comprobación está vigente y qué resultado se puede pintar. No toca el
// DOM. Un veredicto solo vale para la entrada con la que se pidió: cualquier cambio de archivos o
// de referencia abre una generación nueva, y lo que llegue de una anterior se descarta.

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
  let generation = 0;
  /** @type {Outcome} */
  let outcome = { kind: "idle" };
  return {
    /** Lo que corresponde pintar ahora. */
    outcome: () => outcome,
    /** La entrada ha cambiado: el resultado anterior y cualquier comprobación en curso dejan de valer. */
    invalidate() {
      generation += 1;
      outcome = { kind: "idle" };
    },
    /**
     * Empieza una comprobación de la entrada actual.
     * @returns {(verdict: Verdict) => boolean} Entrega el veredicto; devuelve `false`, sin
     *   cambiar nada, si la entrada cambió o se pidió otra comprobación mientras tanto.
     */
    begin() {
      generation += 1;
      const own = generation;
      outcome = { kind: "checking" };
      return (verdict) => {
        if (own !== generation) return false;
        outcome = verdict;
        return true;
      };
    },
  };
}

/** @typedef {ReturnType<typeof createSession>} Session */
