// Empaqueta el verificador de navegador en un único guion, sin módulos de Node.
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import Ajv from "ajv/dist/2020.js";
import standaloneCode from "ajv/dist/standalone/index.js";
import { build } from "vite";
import { SCHEMAS } from "../../verify/contracts.mjs";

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
    // se retira para que la página no lleve direcciones propias.
    const schema = JSON.parse(await readFile(url, "utf8"));
    delete schema.$schema;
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
 * ningún módulo: el núcleo recibe los contratos de quien lo usa.
 * @param {string} validators Código del módulo de validadores.
 * @returns {Plugin}
 */
const generatedValidators = (validators) => ({
  name: "sealedlines-generated-validators",
  enforce: "pre",
  resolveId(source, importer) {
    if (source === VALIDATORS) return RESOLVED_VALIDATORS;
    // Lo que importa el módulo generado se busca desde el verificador.
    if (importer === RESOLVED_VALIDATORS)
      return this.resolve(source, ENTRY, { skipSelf: true });
    return null;
  },
  load(id) {
    return id === RESOLVED_VALIDATORS ? validators : null;
  },
});

/**
 * Guion único del verificador para navegador.
 * @returns {Promise<string>}
 */
export async function bundleScript() {
  const result = await build({
    configFile: false,
    root: fileURLToPath(ROOT),
    logLevel: "silent",
    plugins: [generatedValidators(await validatorsModule())],
    build: {
      write: false,
      target: "es2023",
      minify: true,
      sourcemap: false,
      modulePreload: false,
      lib: { entry: ENTRY, formats: ["iife"], name: "SealedLinesVerify" },
    },
  });
  const [bundle] = Array.isArray(result) ? result : [result];
  if (!bundle || !("output" in bundle) || bundle.output.length !== 1)
    throw new Error("El empaquetado debe producir un único guion");
  return bundle.output[0].code;
}
