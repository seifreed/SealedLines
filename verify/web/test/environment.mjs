// Comprobación previa de `npm --prefix verify test`. Las pruebas de la página la construyen con
// Vite y la abren en jsdom, que están en el entorno completo del repositorio y no entre las
// dependencias del verificador. Sin ellos se dice qué falta y qué orden sirve, en lugar de dejar
// que las pruebas fallen con una traza de módulo no encontrado.

/** Lo que cargan las pruebas de la página y el verificador no instala: su construcción y jsdom. */
const NEEDED = ["../../../scripts/verify-html.mjs", "jsdom"];
export const ADVICE =
  "Las pruebas de la página necesitan el entorno completo: ejecuta `npm ci` en la raíz del repositorio. Con solo `npm --prefix verify ci`, usa `npm --prefix verify run test:core`.";

/**
 * Dice si falta algún módulo de los que cargan las pruebas de la página.
 * @param {(specifier: string) => Promise<unknown>} load Carga un módulo.
 * @returns {Promise<boolean>}
 * @throws Cualquier fallo de carga que no sea un módulo ausente: ese debe verse tal cual.
 */
export async function environmentMissing(load) {
  for (const specifier of NEEDED) {
    try {
      await load(specifier);
    } catch (error) {
      const absent =
        error instanceof Error &&
        "code" in error &&
        error.code === "ERR_MODULE_NOT_FOUND";
      if (!absent) throw error;
      return true;
    }
  }
  return false;
}

if (import.meta.main && (await environmentMissing((s) => import(s)))) {
  console.error(ADVICE);
  process.exitCode = 1;
}
