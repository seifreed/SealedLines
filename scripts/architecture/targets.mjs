// C10: las pruebas que existen se compilan y se ejecutan. `cargo metadata` dice qué objetivos
// ejecuta `cargo test`; que pasen lo dice el propio `cargo test` del control, con su código de
// salida. Decisión 0031.
import { measure } from "./report.mjs";

/** @import { Measure, Package } from "./types.mjs" */

// Objetivos que cargo no prueba por omisión: no cuentan como pruebas desactivadas.
const UNTESTED_KINDS = ["example", "bench", "custom-build"];
const TEST = "test";

/**
 * Bibliotecas, binarios y pruebas de integración con `test = false` en su manifiesto.
 * @param {Package[]} packages
 * @returns {string[]}
 */
const disabled = (packages) =>
  packages.flatMap((crate) =>
    crate.targets
      .filter(
        (t) => !t.test && !t.kinds.some((k) => UNTESTED_KINDS.includes(k)),
      )
      .map((t) => `${crate.name}: ${t.source} (test = false)`),
  );

/**
 * Archivos de `tests/` que no son un objetivo de prueba: con `autotests = false`, o con una
 * lista `[[test]]` que no los nombra, existirían sin ejecutarse nunca.
 * @param {Package[]} packages
 * @param {string[]} testFiles
 * @returns {string[]}
 */
function unbuilt(packages, testFiles) {
  const built = new Set(
    packages.flatMap((crate) =>
      crate.targets
        .filter((t) => t.test && t.kinds.includes(TEST))
        .map((t) => t.source),
    ),
  );
  return testFiles.filter((file) => !built.has(file)).sort();
}

/**
 * @param {Package[]} packages Paquetes del área de trabajo.
 * @param {string[]} testFiles Archivos `tests/*.rs` de esos paquetes.
 * @returns {Measure[]}
 */
export const targetMeasures = (packages, testFiles) => [
  measure("C10", "Objetivos con las pruebas desactivadas", disabled(packages)),
  measure(
    "C10",
    "Archivos de tests/ que cargo test no ejecuta",
    unbuilt(packages, testFiles),
  ),
];
