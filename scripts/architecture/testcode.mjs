// C4 (tamaño de archivo) y C5: las pruebas viven fuera de producción.
import { found, linesOf, measure } from "./scan.mjs";

/** @import { Measure, Tree } from "./types.mjs" */

export const MAX_FILE_LINES = 400;

const MODULE = /^\s*(pub(\([a-z]+\))? )?mod [a-z_]+;/;
const SUPPORT = /^\s*(pub(\([a-z]+\))? )?mod (test_support|testing);/;
const CFG_TEST = /#\[cfg\((all\()?test/;
const SUPPORT_GATE = /#\[cfg\((test|feature = "testing")\)\]/;

/**
 * @param {Tree} tree
 * @param {string[]} files
 * @returns {string[]} Archivos con más líneas que el máximo.
 */
const longFiles = (tree, files) =>
  files.flatMap((file) => {
    const lines = linesOf(tree, file);
    const total = lines.at(-1) === "" ? lines.length - 1 : lines.length;
    return total > MAX_FILE_LINES ? [`${file} (${total})`] : [];
  });

/**
 * Líneas que incumplen una regla sobre la línea anterior (vacía para la primera).
 * @param {Tree} tree
 * @param {string[]} files
 * @param {(line: string, previous: string) => boolean} breaks
 * @returns {string[]}
 */
const afterPrevious = (tree, files, breaks) =>
  files.flatMap((file) =>
    linesOf(tree, file).flatMap((line, index, lines) =>
      breaks(line, lines[index - 1] ?? "")
        ? [`${file}:${index + 1}: ${line.trim()}`]
        : [],
    ),
  );

/**
 * @param {Tree} tree
 * @param {string[]} production
 * @returns {Measure[]}
 */
export const testCodeMeasures = (tree, production) => [
  measure(
    "C4",
    `Archivos de producción de más de ${MAX_FILE_LINES} líneas`,
    longFiles(tree, production),
  ),
  measure(
    "C5",
    "Módulos de prueba en línea (mod tests {)",
    found(tree, production, /^\s*(pub(\([a-z]+\))? )?mod tests? \{/),
  ),
  measure(
    "C5",
    "#[test] en archivos de producción",
    found(tree, production, /#\[test\]/),
  ),
  // Un `cfg(test)` de producción solo puede anunciar `mod tests;` o el soporte.
  measure(
    "C5",
    "cfg(test) de producción que no declara un módulo",
    afterPrevious(
      tree,
      production,
      (line, previous) => CFG_TEST.test(previous) && !MODULE.test(line),
    ),
  ),
  // El soporte compartido solo existe con `cfg(test)` o con la característica `testing`.
  measure(
    "C5",
    "Soporte de pruebas sin cfg(test) ni característica testing",
    afterPrevious(
      tree,
      production,
      (line, previous) => SUPPORT.test(line) && !SUPPORT_GATE.test(previous),
    ),
  ),
];
