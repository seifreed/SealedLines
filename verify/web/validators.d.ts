// Módulo que genera `scripts/verify-html/bundle.mjs` con Ajv a partir de `schemas/`: los mismos
// contratos que Node compila al arrancar, ya compilados, porque la página no puede compilar código.
declare module "sealedlines:validators" {
  import type { Validators } from "../contracts.mjs";
  export const validators: Validators;
}
