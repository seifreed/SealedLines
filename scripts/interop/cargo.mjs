// Lanza cargo desde el ensayo de interoperabilidad.
import assert from "node:assert/strict";
import { withCargoJobs } from "../lib/cargo-jobs.mjs";
import { outcome, run } from "../lib/process.mjs";

/**
 * Ejecuta cargo capturando su salida para no ensuciar un ensayo correcto; si falla, la
 * muestra entera junto al motivo, que de otro modo se perdería tras la aserción.
 * @param {string[]} args Argumentos de cargo.
 * @param {string} expectation Mensaje de la aserción si cargo no termina bien.
 * @param {NodeJS.ProcessEnv} [env] Entorno del proceso; por omisión, el heredado.
 */
export function cargo(args, expectation, env) {
  const result = run("cargo", args, { env: withCargoJobs(env) });
  if (result.status !== 0) {
    process.stderr.write(result.stdout ?? "");
    process.stderr.write(result.stderr ?? "");
    console.error(`Falló cargo ${args[0]} (${outcome(result)}).`);
  }
  assert.equal(result.status, 0, expectation);
}
