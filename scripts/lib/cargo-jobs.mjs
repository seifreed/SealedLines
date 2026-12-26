/**
 * Trabajos de compilación en paralelo que usa Cargo en un equipo de desarrollo cuando nadie
 * dice otra cosa. Cargo lanza por omisión uno por núcleo y cada `rustc` o enlazador de este
 * proyecto llega a 0,9 GB: con 18 núcleos son hasta 16 GB a la vez, y varias compilaciones
 * conviven en el mismo equipo. Cuatro dejan el máximo en unos 3,6 GB.
 */
export const LOCAL_CARGO_JOBS = 4;

/**
 * Valor de `CARGO_BUILD_JOBS` para una compilación; es la única definición, y los guiones de
 * shell la leen con `scripts/cargo-jobs.sh`.
 * @param {NodeJS.ProcessEnv} [env] Entorno de quien compila.
 * @returns {string | undefined} El valor recibido si viene dado; nada en CI, donde Cargo usa
 *   todos los núcleos del runner; `LOCAL_CARGO_JOBS` en otro caso.
 */
export function cargoJobs(env = process.env) {
  if (env.CARGO_BUILD_JOBS) return env.CARGO_BUILD_JOBS;
  const ci = env.CI ?? "";
  if (ci !== "" && ci !== "false" && ci !== "0") return undefined;
  return String(LOCAL_CARGO_JOBS);
}

/**
 * Entorno con `CARGO_BUILD_JOBS` decidido por `cargoJobs`.
 * @param {NodeJS.ProcessEnv} [env] Entorno de partida; no se modifica.
 * @returns {NodeJS.ProcessEnv}
 */
export function withCargoJobs(env = process.env) {
  const jobs = cargoJobs(env);
  return jobs === undefined ? { ...env } : { ...env, CARGO_BUILD_JOBS: jobs };
}
