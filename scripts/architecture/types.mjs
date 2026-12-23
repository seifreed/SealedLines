// Tipos de la medida de arquitectura; este módulo no contiene código.

/**
 * Archivos de texto del repositorio: ruta relativa a la raíz, siempre con `/`, y su contenido.
 * Las medidas solo leen de aquí, nunca del disco.
 * @typedef {ReadonlyMap<string, string>} Tree
 */

/**
 * Resultado de una medida: cada hallazgo es un incumplimiento. Cumple si no hay ninguno.
 * @typedef {object} Measure
 * @property {string} criterion Criterio al que pertenece (`C1`…`C10`).
 * @property {string} name Qué se mide.
 * @property {string[]} findings Incumplimientos, uno por línea del informe.
 */

/**
 * Línea de un archivo que casa con un patrón.
 * @typedef {{ file: string, line: number, text: string }} Hit
 */

/**
 * Archivos Rust según el árbol de módulos de cada crate.
 * @typedef {object} Modules
 * @property {string[]} production Los que se compilan en producción.
 * @property {string[]} gated Los que solo existen con `cfg(test)` o la característica `testing`.
 * @property {string[]} orphans Los que ningún módulo declara.
 */

/**
 * Archivos de producción de cada capa.
 * @typedef {object} Layers
 * @property {string[]} domain `crates/protocol`.
 * @property {string[]} application `crates/app`.
 * @property {string[]} adapters `crates/store`.
 * @property {string[]} presentation `crates/desktop`.
 * @property {string[]} composition `src-tauri`.
 * @property {string[]} inner Dominio, aplicación y presentación: no tocan el sistema.
 * @property {string[]} outer Aplicación, adaptadores y presentación: no leen el formato.
 */

/**
 * Dependencia de un paquete según `cargo metadata`.
 * @typedef {{ name: string, kind: string | null, features: string[] }} Dependency
 */

/**
 * Paquete del área de trabajo según `cargo metadata --no-deps`.
 * @typedef {{ name: string, dependencies: Dependency[] }} Package
 */

/**
 * Diagnóstico de Clippy: el lint y dónde salta.
 * @typedef {{ code: string, file: string, line: number, column: number }} Diagnostic
 */

/**
 * Pase de Clippy con los argumentos literales del control.
 * @typedef {object} ClippyRun
 * @property {boolean} failed Si cargo terminó con error.
 * @property {string} output Salida `--message-format=json`.
 */

/**
 * Ejecución de `cargo test --workspace --locked`.
 * @typedef {object} TestRun
 * @property {boolean} failed Si cargo terminó con error (o falta el registro que se esperaba).
 * @property {string} log Salida estándar y de error, en el orden en que se escribieron.
 */

/**
 * Huellas de los contratos congelados.
 * @typedef {object} Contracts
 * @property {string} manifest Texto del manifiesto versionado.
 * @property {ReadonlyMap<string, string>} actual SHA-256 de cada archivo presente.
 */

/**
 * Todo lo que las medidas necesitan, ya leído: ninguna toca el disco ni lanza procesos.
 * @typedef {object} Inputs
 * @property {Tree} tree
 * @property {Package[]} packages
 * @property {ClippyRun} clippy
 * @property {TestRun} tests
 * @property {Contracts} contracts
 */

export {};
