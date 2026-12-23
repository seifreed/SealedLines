// Las medidas C1–C10 de la decisión 0018, en el orden del informe. Función pura: recibe lo ya
// leído (árbol, `cargo metadata`, Clippy, pruebas y huellas) y devuelve las medidas.
import { goldenMeasure, testMeasures } from "./behaviour.mjs";
import { clippyMeasures } from "./clippy.mjs";
import { contractMeasure } from "./contracts.mjs";
import { definitionMeasures } from "./definitions.mjs";
import { dependencyMeasures } from "./dependencies.mjs";
import { layerMeasures } from "./layers.mjs";
import { lintMeasures } from "./lints.mjs";
import { classify, layersOf, structure } from "./modules.mjs";
import { surfaceMeasures } from "./surface.mjs";
import { systemMeasures } from "./system.mjs";
import { testCodeMeasures } from "./testcode.mjs";

/** @import { Inputs, Measure } from "./types.mjs" */

const ORDER = ["C1", "C2", "C3", "C4", "C5", "C6", "C7", "C8", "C9", "C10"];

/**
 * @param {Inputs} inputs
 * @returns {{ measures: Measure[], notes: string[] }} Medidas agrupadas por criterio y las
 *   líneas informativas del informe.
 */
export function measureAll({ tree, packages, clippy, tests, contracts }) {
  const modules = classify(tree);
  const { production } = modules;
  const layers = layersOf(production);
  const ran = testMeasures(tests, tree, modules);
  const measures = [
    ...dependencyMeasures(packages),
    ...structure(modules),
    ...layerMeasures(tree, layers),
    ...systemMeasures(tree, layers),
    ...testCodeMeasures(tree, production),
    ...clippyMeasures(clippy, production),
    ...lintMeasures(tree, layers, production),
    ...definitionMeasures(tree, production),
    ...surfaceMeasures(tree, production),
    ...ran.measures,
    contractMeasure(contracts),
    goldenMeasure(tree),
  ];
  return {
    // `sort` es estable: dentro de cada criterio se conserva el orden de arriba.
    measures: measures.sort(
      (a, b) => ORDER.indexOf(a.criterion) - ORDER.indexOf(b.criterion),
    ),
    notes: [
      `Archivos de producción medidos: ${production.length}`,
      `Pruebas Rust en verde: ${ran.passed}`,
    ],
  };
}
