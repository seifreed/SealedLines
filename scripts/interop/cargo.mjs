// Lanza cargo, y las pruebas de Rust que leen lo emitido, desde el ensayo de interoperabilidad.
import assert from "node:assert/strict";
import { withCargoJobs } from "../lib/cargo-jobs.mjs";
import { outcome, run } from "../lib/process.mjs";

/**
 * Ejecuta una orden capturando su salida para no ensuciar un ensayo correcto; si falla, la
 * muestra entera junto al motivo, que de otro modo se perdería tras la aserción.
 * @param {string} name Ejecutable.
 * @param {string[]} args Argumentos.
 * @param {string} expectation Mensaje de la aserción si la orden no termina bien.
 * @param {NodeJS.ProcessEnv} [env] Entorno del proceso; por omisión, el heredado.
 */
function launch(name, args, expectation, env) {
  const result = run(name, args, { env: withCargoJobs(env) });
  if (result.status !== 0) {
    process.stderr.write(result.stdout ?? "");
    process.stderr.write(result.stderr ?? "");
    console.error(`Falló ${name} ${args[0]} (${outcome(result)}).`);
  }
  assert.equal(result.status, 0, expectation);
}

/**
 * Ejecuta cargo desde la raíz del repositorio.
 * @param {string[]} args Argumentos de cargo.
 * @param {string} expectation Mensaje de la aserción si cargo no termina bien.
 * @param {NodeJS.ProcessEnv} [env] Entorno del proceso; por omisión, el heredado.
 */
export const cargo = (args, expectation, env) =>
  launch("cargo", args, expectation, env);

/**
 * Ejecuta una prueba de Rust marcada con `#[ignore]`, desde la raíz del repositorio. La lanza
 * `scripts/ignored-test.sh`, la única definición de la regla: falla también si el filtro no
 * ejecuta exactamente una prueba, que para `cargo test` sería un acierto.
 * @param {string} crate Paquete que contiene la prueba.
 * @param {string} name Nombre de la prueba.
 * @param {string} expectation Mensaje de la aserción si la prueba no pasa o no se ejecuta.
 * @param {NodeJS.ProcessEnv} [env] Entorno del proceso; por omisión, el heredado.
 */
export const ignoredTest = (crate, name, expectation, env) =>
  launch("sh", ["scripts/ignored-test.sh", crate, name], expectation, env);
