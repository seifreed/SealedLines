// Área de trabajo sintética para las pruebas de la medida: los mismos crates y las mismas
// dependencias que admite la tabla de reglas, sin leer el repositorio ni llamar a cargo.
import assert from "node:assert/strict";
import { RULES } from "./dependencies.mjs";
import { measureAll } from "./index.mjs";

/** @import { Dependency, Inputs, Package, Target } from "./types.mjs" */

export const CRATES_IO =
  "registry+https://github.com/rust-lang/crates.io-index";
const HASH = "a".repeat(64);

/**
 * @param {string} name
 * @param {Partial<Dependency>} [overrides]
 * @returns {Dependency}
 */
export const dependency = (name, overrides = {}) => ({
  name,
  kind: null,
  features: [],
  source: RULES.has(name) ? null : CRATES_IO,
  ...overrides,
});

/**
 * @param {string} source Archivo raíz del objetivo.
 * @param {Partial<Target>} [overrides]
 * @returns {Target}
 */
export const target = (source, overrides = {}) => ({
  name: "objetivo",
  kinds: ["lib"],
  test: true,
  source,
  ...overrides,
});

/**
 * @returns {Package[]} Un paquete por regla, con lo que la regla admite y su biblioteca.
 */
export const packages = () =>
  [...RULES].map(([name, rule]) => {
    const directory = `crates/${name.replace("sealedlines-", "")}`;
    return {
      name,
      directory,
      dependencies: [...rule.project, ...(rule.external ?? ["tauri"])].map(
        (other) => dependency(other),
      ),
      defaults: [],
      targets: [target(`${directory}/src/lib.rs`)],
    };
  });

/**
 * @returns {Inputs} Entradas con las que todas las medidas cumplen.
 */
export const inputs = () => ({
  packages: packages(),
  testFiles: [],
  contracts: {
    manifest: `${HASH}  examples/interop/caso.slines\n`,
    actual: new Map([["examples/interop/caso.slines", HASH]]),
  },
});

/**
 * Entradas en las que un crate cambia.
 * @param {string} crate
 * @param {(entry: Package) => Package} change
 * @returns {Inputs}
 */
export const changing = (crate, change) => ({
  ...inputs(),
  packages: packages().map((entry) =>
    entry.name === crate ? change(entry) : entry,
  ),
});

/**
 * Entradas en las que un crate gana una dependencia.
 * @param {string} crate
 * @param {Dependency} added
 * @returns {Inputs}
 */
export const depending = (crate, added) =>
  changing(crate, (entry) => ({
    ...entry,
    dependencies: [...entry.dependencies, added],
  }));

/**
 * @param {Inputs} given
 * @returns {Record<string, string[]>} Hallazgos de cada medida que incumple, por nombre.
 */
export const failures = (given) =>
  Object.fromEntries(
    measureAll(given)
      .measures.filter((entry) => entry.findings.length > 0)
      .map((entry) => [entry.name, entry.findings]),
  );

/**
 * Exige que incumpla una sola medida, la nombrada.
 * @param {Inputs} given
 * @param {string} name
 * @returns {string[]} Sus hallazgos.
 */
export function onlyFailure(given, name) {
  const failed = failures(given);
  assert.deepEqual(Object.keys(failed), [name]);
  return failed[name] ?? [];
}
