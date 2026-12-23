// Adaptador de navegador de los contratos: validadores compilados al construir la página.
// El de Node (`../schemas.mjs`) los compila al vuelo desde `schemas/`; la construcción cambia
// uno por otro, así que el resto del verificador es el mismo código en los dos entornos.
import { validators } from "sealedlines:validators";

/** @import { Validators } from "../schemas.mjs" */

/** @returns {Validators} */
export const loadValidators = () => validators;
