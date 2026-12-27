// Lo que `eslint.config.js` aplica a cada clase de archivo, tal como ESLint lo resuelve: los
// límites de tamaño y complejidad, los conjuntos de reglas de los que parte, los globales y lo
// que no se analiza. Las cifras y las listas están escritas aquí otra vez a propósito: la prueba
// no las lee de lo que comprueba.
import assert from "node:assert/strict";
import { test } from "node:test";

import { ESLint } from "eslint";

import { ROOT, applied } from "./testing.js";

const COUNTED = { skipBlankLines: true, skipComments: true };
/** @param {number} max */
const lines = (max) => [2, { max, ...COUNTED }];
const LIMITS = {
  complexity: [2, 10],
  "max-depth": [2, 3],
  "max-params": [2, 4],
  "no-nested-ternary": [2],
  "one-var": [2, "never"],
};

/**
 * Configuración entera de un archivo, exista o no.
 * @param {string} file Ruta desde la raíz.
 */
const configured = (file) =>
  new ESLint({ cwd: ROOT }).calculateConfigForFile(file);

/**
 * @param {Record<string, unknown>} rules Reglas aplicadas a un archivo.
 * @param {Record<string, unknown>} expected Las que debe llevar, con su severidad y opciones.
 * @param {string} file
 */
function carries(rules, expected, file) {
  for (const [name, value] of Object.entries(expected))
    assert.deepEqual(rules[name], value, `${file}: ${name}`);
}

test("la interfaz lleva los límites y las reglas estrictas con tipos, de React y de accesibilidad", async () => {
  for (const file of [
    "ui/src/state/muestra.ts",
    "ui/src/App.tsx",
    "vite.config.ts",
  ]) {
    const rules = await applied(file);
    carries(
      rules,
      {
        ...LIMITS,
        "max-lines": lines(250),
        "max-lines-per-function": lines(file.endsWith(".tsx") ? 120 : 80),
        eqeqeq: [2, "always"],
        "@typescript-eslint/no-non-null-assertion": [2],
        "@typescript-eslint/no-explicit-any": [2],
        "@typescript-eslint/consistent-type-imports": [2],
        "@typescript-eslint/switch-exhaustiveness-check": [2],
        "@typescript-eslint/no-confusing-void-expression": [
          2,
          { ignoreArrowShorthand: true },
        ],
        "@typescript-eslint/restrict-template-expressions": [
          2,
          { allowNumber: true },
        ],
        "@typescript-eslint/prefer-promise-reject-errors": [2],
        // La regla sin tipos se apaga: la sustituye la que distingue las importaciones de tipos.
        "no-restricted-imports": [0],
        // Una regla de cada conjunto del que parte: recomendadas, estrictas y de estilo con
        // tipos, de React y de accesibilidad.
        "no-debugger": [2],
        "@typescript-eslint/no-floating-promises": [2],
        "@typescript-eslint/prefer-nullish-coalescing": [2],
        "react-hooks/rules-of-hooks": [2],
        "react-hooks/exhaustive-deps": [1],
        "jsx-a11y/alt-text": [2],
        "jsx-a11y/no-autofocus": [2],
      },
      file,
    );
  }
});

test("la interfaz se analiza con tipos, desde la raíz del repositorio y con los globales del navegador", async () => {
  for (const file of ["ui/src/lib/muestra.ts", "vite.config.ts"]) {
    const { languageOptions } = await configured(file);
    assert.equal(languageOptions.parserOptions.projectService, true, file);
    assert.equal(
      languageOptions.parserOptions.tsconfigRootDir.replace(/[\\/]$/, ""),
      ROOT.replace(/[\\/]$/, ""),
      file,
    );
    assert.equal("window" in languageOptions.globals, true, file);
    assert.equal("process" in languageOptions.globals, false, file);
  }
});

test("las pruebas de la interfaz admiten archivos más largos y funciones sin tope, y nada más", async () => {
  for (const file of [
    "ui/src/state/muestra.test.ts",
    "ui/src/screens/Muestra.test.tsx",
    "ui/src/test/harness.tsx",
    "ui/src/test/carpeta/ayuda.ts",
  ]) {
    const rules = await applied(file);
    carries(
      rules,
      {
        ...LIMITS,
        "max-lines": lines(400),
        "@typescript-eslint/prefer-promise-reject-errors": [
          2,
          { allowThrowingUnknown: true },
        ],
        "@typescript-eslint/no-explicit-any": [2],
      },
      file,
    );
    assert.equal(rules["max-lines-per-function"][0], 0, file);
  }
  // Un archivo que solo se llama parecido no es una prueba.
  const rules = await applied("ui/src/state/testimonio.ts");
  carries(rules, { "max-lines": lines(250) }, "testimonio.ts");
  assert.equal(rules["max-lines-per-function"][0], 2);
});

test("los guiones de Node llevan las reglas recomendadas, los límites y funciones de 60 líneas", async () => {
  for (const file of [
    "scripts/muestra.mjs",
    "scripts/carpeta/muestra.mjs",
    "verify/muestra.mjs",
    "verify/carpeta/muestra.mjs",
    "lint/muestra.js",
    "lint/muestra.mjs",
    "lint/carpeta/muestra.js",
    "lint/muestra.test.js",
  ]) {
    const rules = await applied(file);
    carries(
      rules,
      {
        ...LIMITS,
        "max-lines": lines(250),
        "max-lines-per-function": lines(60),
        "no-unused-vars": [2],
        "no-undef": [2, { typeof: false }],
        "no-debugger": [2],
      },
      file,
    );
    // Sin las reglas de la interfaz: no hay tipos ni React que comprobar.
    assert.equal(rules.eqeqeq, undefined, file);
    assert.equal(rules["@typescript-eslint/no-explicit-any"], undefined, file);
    const { languageOptions } = await configured(file);
    assert.equal("process" in languageOptions.globals, true, file);
    assert.equal("window" in languageOptions.globals, false, file);
  }
  // Las pruebas de los guiones y de Verify admiten archivos más largos; las funciones, igual.
  for (const file of [
    "scripts/muestra.test.mjs",
    "scripts/carpeta/muestra.test.mjs",
    "verify/muestra.test.mjs",
    "verify/web/muestra.test.mjs",
    "verify/test/muestra.mjs",
    "verify/test/carpeta/muestra.mjs",
  ])
    carries(
      await applied(file),
      { "max-lines": lines(400), "max-lines-per-function": lines(60) },
      file,
    );
});

test("la página de Verify lleva además los globales del navegador", async () => {
  const { languageOptions } = await configured("verify/web/muestra.mjs");
  assert.equal("window" in languageOptions.globals, true);
  assert.equal("process" in languageOptions.globals, true);
  // Solo la carpeta de la página, no lo que cuelga de ella ni el resto de Verify.
  for (const file of ["verify/web/test/muestra.mjs", "verify/muestra.mjs"]) {
    const other = await configured(file);
    assert.equal("window" in other.languageOptions.globals, false, file);
    assert.equal(other.rules["no-restricted-globals"], undefined, file);
  }
});

test("lo generado y lo ajeno no se analiza, y un archivo sin reglas no las recibe", async () => {
  const eslint = new ESLint({ cwd: ROOT });
  for (const file of [
    "ui/dist/assets/index.js",
    "node_modules/paquete/index.js",
    "verify/node_modules/paquete/index.mjs",
    "target/release/build/salida.js",
    "src-tauri/gen/esquema.js",
  ])
    assert.equal(await eslint.isPathIgnored(file), true, file);
  for (const file of [
    "ui/src/App.tsx",
    "scripts/muestra.mjs",
    "verify/cli.mjs",
  ])
    assert.equal(await eslint.isPathIgnored(file), false, file);
  // Fuera de la interfaz, los guiones y Verify no hay reglas: ni límites ni recomendadas.
  for (const file of [
    "eslint.config.js",
    "ui/vitest.setup.js",
    "otra/muestra.mjs",
  ])
    assert.deepEqual((await configured(file)).rules ?? {}, {}, file);
});
