// Las medidas de arquitectura, en el orden del informe. Función pura: recibe lo ya leído
// (`cargo metadata`, los archivos de `tests/`, las huellas de los contratos y las fuentes Swift
// de la aplicación de iOS) y devuelve las medidas. Qué garantiza cada una, y qué garantizan el
// compilador, Clippy y las pruebas sin medida alguna, está en la decisión 0031; las capas de la
// aplicación de iOS, en la 0040.
import { contractMeasure } from "./contracts.mjs";
import { dependencyMeasures } from "./dependencies.mjs";
import { layerMeasures } from "./layers.mjs";
import { targetMeasures } from "./targets.mjs";

/** @import { Inputs, Measure } from "./types.mjs" */

/**
 * @param {Inputs} inputs
 * @returns {{ measures: Measure[], notes: string[] }} Medidas y líneas informativas.
 */
export function measureAll({ packages, testFiles, contracts, swift }) {
  return {
    measures: [
      ...dependencyMeasures(packages),
      ...targetMeasures(packages, testFiles),
      contractMeasure(contracts),
      ...layerMeasures(swift),
    ],
    notes: [
      `Crates medidos: ${packages.length}`,
      `Contratos congelados: ${contracts.actual.size}`,
      `Fuentes Swift de iOS medidas: ${swift.length}`,
    ],
  };
}
