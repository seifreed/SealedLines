// Tabla de la medida: una fila por medida y, debajo, sus incumplimientos.

/** @import { Measure } from "./types.mjs" */

// Ancho mínimo de la columna «Medida»; crece si algún nombre es más largo.
const WIDTH = 58;

/**
 * @param {string} criterion
 * @param {string} name
 * @param {string[]} findings
 * @returns {Measure}
 */
export const measure = (criterion, name, findings) => ({
  criterion,
  name,
  findings,
});

/**
 * @param {Measure[]} measures
 * @returns {number} Medidas con algún incumplimiento.
 */
export const failing = (measures) =>
  measures.filter((entry) => entry.findings.length > 0).length;

/**
 * @param {Measure[]} measures
 * @param {string[]} [notes] Líneas informativas que se imprimen tras la tabla.
 * @returns {string} Informe completo, con salto de línea final.
 */
export function render(measures, notes = []) {
  const width = Math.max(WIDTH, ...measures.map((entry) => entry.name.length));
  /** @param {string[]} cells Criterio, medida, valor y estado. */
  const row = ([criterion = "", name = "", value = "", state = ""]) =>
    `${criterion.padEnd(4)} ${name.padEnd(width)} ${value.padStart(8)}  ${state}`;
  const lines = [row(["", "Medida", "Valor", "Estado"])];
  for (const { criterion, name, findings } of measures) {
    const state = findings.length === 0 ? "cumple" : "INCUMPLE";
    lines.push(row([criterion, name, String(findings.length), state]));
    for (const finding of findings) lines.push(`       · ${finding}`);
  }
  lines.push("", ...notes, `Medidas que incumplen: ${failing(measures)}`);
  return `${lines.join("\n")}\n`;
}
