// Módulo que genera `scripts/verify-html/bundle.mjs` con Ajv a partir de `schemas/`.
declare module "sealedlines:validators" {
  import type { Validators } from "../schemas.mjs";
  export const validators: Validators;
}
