// Empaqueta el verificador de navegador en un único guion, sin módulos de Node.
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import Ajv from "ajv/dist/2020.js";
import standaloneCode from "ajv/dist/standalone/index.js";
import { build } from "vite";
import { SCHEMAS } from "../../verify/contracts.mjs";
import { isRecord } from "../../verify/guards.mjs";

/** @import { Plugin } from "vite" */

const ROOT = new URL("../../", import.meta.url);
const ENTRY = fileURLToPath(new URL("verify/web/app.mjs", ROOT));
/** Módulo generado con los validadores ya compilados: el navegador no compila esquemas. */
const VALIDATORS = "sealedlines:validators";
const RESOLVED_VALIDATORS = "\0sealedlines:validators";

/**
 * Nombre de exportación de un contrato: `envelope-v2` pasa a `envelopeV2`.
 * @param {string} name
 */
const exportName = (name) => name.replace("-v", "V");

/**
 * Código de los validadores de `schemas/`, generado por Ajv. Es código fijo: no usa `eval` ni
 * `new Function`, que la política de contenido de la página prohíbe.
 * @returns {Promise<string>}
 */
export async function validatorsModule() {
  const ajv = new Ajv({ strict: true, code: { source: true, esm: true } });
  /** @type {Record<string, string>} */
  const exported = {};
  for (const name of SCHEMAS) {
    const url = new URL(`schemas/${name}.schema.json`, ROOT);
    // `$schema` es una dirección que solo nombra el dialecto, y este Ajv ya es el de 2020-12:
    // el contrato se compila sin ella para que la página no lleve direcciones propias.
    const schema = Object.fromEntries(
      Object.entries(JSON.parse(await readFile(url, "utf8"))).filter(
        ([key]) => key !== "$schema",
      ),
    );
    ajv.addSchema(schema);
    exported[exportName(name)] = schema.$id;
  }
  const entries = SCHEMAS.map(
    (name) => `${JSON.stringify(name)}: ${exportName(name)}`,
  );
  return `${standaloneCode(ajv, exported)}\nexport const validators = { ${entries.join(", ")} };\n`;
}

/**
 * Sirve el módulo generado de validadores, que la página importa por su nombre. No sustituye
 * ningún módulo: el núcleo recibe los contratos de quien lo usa. Lo que el módulo generado
 * necesita de Ajv en ejecución lo resuelve el empaquetador desde la raíz, que es donde está el
 * Ajv que lo ha generado.
 * @param {string} validators Código del módulo de validadores.
 * @returns {Plugin}
 */
const generatedValidators = (validators) => ({
  name: "sealedlines-generated-validators",
  resolveId(source) {
    return source === VALIDATORS ? RESOLVED_VALIDATORS : null;
  },
  load(id) {
    return id === RESOLVED_VALIDATORS ? validators : null;
  },
});

/**
 * El único guion de un empaquetado. Vite devuelve un resultado por formato, suelto si solo hay
 * uno, y en cada resultado sus archivos: con un formato o un archivo de más, o con un resultado
 * que no trae archivos (el del modo que vigila cambios), no hay un único guion que incrustar, y
 * tomar el primero lo escondería.
 * @param {unknown} result Lo que devuelve `build`.
 * @returns {string} Código del guion.
 * @throws {Error} Si no hay exactamente un resultado con exactamente un archivo de código.
 */
export function singleScript(result) {
  const bundles = Array.isArray(result) ? result : [result];
  const [bundle] = bundles;
  const output =
    bundles.length === 1 && isRecord(bundle) && Array.isArray(bundle.output)
      ? bundle.output
      : [];
  const [chunk] = output;
  if (output.length !== 1 || !isRecord(chunk) || typeof chunk.code !== "string")
    throw new Error("El empaquetado debe producir un único guion");
  return chunk.code;
}

/**
 * Guion único del verificador para navegador.
 * @returns {Promise<string>}
 */
export async function bundleScript() {
  return singleScript(
    await build({
      configFile: false,
      root: fileURLToPath(ROOT),
      logLevel: "silent",
      plugins: [generatedValidators(await validatorsModule())],
      build: {
        write: false,
        target: "es2023",
        minify: true,
        sourcemap: false,
        lib: { entry: ENTRY, formats: ["iife"], name: "SealedLinesVerify" },
      },
    }),
  );
}
