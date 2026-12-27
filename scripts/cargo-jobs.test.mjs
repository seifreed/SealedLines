import assert from "node:assert/strict";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import {
  LOCAL_CARGO_JOBS,
  cargoJobs,
  withCargoJobs,
} from "./lib/cargo-jobs.mjs";
import { run } from "./lib/process.mjs";

const ROOT = fileURLToPath(new URL("..", import.meta.url));

/**
 * Entorno de este proceso sin las dos variables que deciden, más las que se indiquen.
 * @param {Record<string, string>} [extra]
 */
function environment(extra = {}) {
  const env = { ...process.env };
  delete env.CARGO_BUILD_JOBS;
  delete env.CI;
  return { ...env, ...extra };
}

test("sin la variable y fuera de CI se acota al valor local", () => {
  assert.equal(LOCAL_CARGO_JOBS, 4);
  assert.equal(cargoJobs({}), "4");
  assert.equal(cargoJobs({ CI: "" }), "4");
  assert.equal(cargoJobs({ CI: "false" }), "4");
  // `CI=0` también es «no estoy en CI»: sin esa salvedad Cargo usaría todos los núcleos.
  assert.equal(cargoJobs({ CI: "0" }), "4");
  assert.equal(cargoJobs({ CARGO_BUILD_JOBS: "" }), "4");
});

test("la variable recibida se respeta, también en CI", () => {
  assert.equal(cargoJobs({ CARGO_BUILD_JOBS: "9" }), "9");
  assert.equal(cargoJobs({ CARGO_BUILD_JOBS: "2", CI: "true" }), "2");
});

test("en CI no se fija nada: Cargo usa los núcleos del runner", () => {
  assert.equal(cargoJobs({ CI: "true" }), undefined);
  assert.equal(cargoJobs({ CI: "1" }), undefined);
  assert.deepEqual(withCargoJobs({ CI: "true" }), { CI: "true" });
});

test("el entorno resultante lleva la variable y no toca el de partida", () => {
  const env = { PATH: "/bin" };
  assert.deepEqual(withCargoJobs(env), { PATH: "/bin", CARGO_BUILD_JOBS: "4" });
  assert.deepEqual(env, { PATH: "/bin" });
});

/**
 * Lo que queda en `CARGO_BUILD_JOBS` tras incluir el guion de shell, como hacen los demás.
 * @param {Record<string, string>} extra
 */
const sourced = (extra) =>
  run(
    "sh",
    [
      "-euc",
      '. scripts/cargo-jobs.sh; printf "%s" "${CARGO_BUILD_JOBS-sin fijar}"',
    ],
    { cwd: ROOT, env: environment(extra) },
  );

test("el guion de shell exporta el mismo valor que la definición", () => {
  const local = sourced({});
  assert.equal(local.status, 0, local.stderr);
  assert.equal(local.stdout, String(LOCAL_CARGO_JOBS));
  assert.equal(sourced({ CARGO_BUILD_JOBS: "7" }).stdout, "7");
  assert.equal(sourced({ CI: "true" }).stdout, "sin fijar");
  const exported = run(
    "sh",
    [
      "-euc",
      ". scripts/cargo-jobs.sh; sh -c 'printf %s \"$CARGO_BUILD_JOBS\"'",
    ],
    { cwd: ROOT, env: environment() },
  );
  assert.equal(exported.stdout, String(LOCAL_CARGO_JOBS));
});
