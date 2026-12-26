// Imprime el valor de `CARGO_BUILD_JOBS` que corresponde a este entorno, o nada si Cargo debe
// decidir por sí mismo (CI). Lo lee `scripts/cargo-jobs.sh`.
import { cargoJobs } from "./lib/cargo-jobs.mjs";

process.stdout.write(cargoJobs() ?? "");
