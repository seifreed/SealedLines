// Las fronteras de la interfaz se imponen al escribir, con reglas de ESLint. Aquí se comprueba
// que cada regla dispara con un fragmento que la incumple y que `eslint.config.js` la aplica a
// los archivos que debe: sin esto, quitar una regla dejaría el lint en verde.
import assert from "node:assert/strict";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

import { ESLint } from "eslint";
import tseslint from "typescript-eslint";

import {
  AXE,
  LAYERS,
  TAURI,
  borders,
  noNetwork,
  restricted,
} from "./borders.js";

const ROOT = fileURLToPath(new URL("..", import.meta.url));
// Escritas aquí otra vez a propósito: la prueba no las lee de lo que comprueba.
const FORBIDDEN_GLOBALS = [
  "localStorage",
  "sessionStorage",
  "indexedDB",
  "caches",
  "fetch",
  "WebSocket",
  "XMLHttpRequest",
  "EventSource",
];
const HOSTS = ["window", "globalThis", "self"];
/** Qué puede importar cada capa de las demás: todo, solo tipos o nada (lo que no consta). */
const MAY_IMPORT = {
  ipc: {},
  lib: {},
  i18n: {},
  state: { ipc: "todo", i18n: "todo", lib: "todo" },
  components: { i18n: "todo", lib: "todo", ipc: "tipos", state: "tipos" },
  screens: {
    i18n: "todo",
    lib: "todo",
    components: "todo",
    ipc: "tipos",
    state: "tipos",
  },
};

/**
 * Reglas que incumple un fragmento de TypeScript con las reglas dadas y nada más.
 * @param {import("eslint").Linter.RulesRecord} rules
 * @param {string} code
 * @returns {Promise<string[]>}
 */
async function broken(rules, code) {
  const eslint = new ESLint({
    cwd: ROOT,
    overrideConfigFile: true,
    overrideConfig: [
      {
        files: ["**/*.ts"],
        languageOptions: { parser: tseslint.parser },
        plugins: { "@typescript-eslint": tseslint.plugin },
        rules,
      },
    ],
  });
  const [result] = await eslint.lintText(code, { filePath: "muestra.ts" });
  assert.equal(result.fatalErrorCount, 0, code);
  return result.messages.map((message) => {
    assert.equal(message.severity, 2, "Una frontera es un error, no un aviso");
    return message.ruleId;
  });
}

test("ningún acceso a la red ni al almacenamiento web pasa el lint", async () => {
  for (const name of FORBIDDEN_GLOBALS) {
    assert.deepEqual(
      await broken(noNetwork, `void ${name};`),
      ["no-restricted-globals"],
      name,
    );
    for (const host of HOSTS)
      assert.deepEqual(
        await broken(noNetwork, `void ${host}.${name};`),
        ["no-restricted-properties"],
        `${host}.${name}`,
      );
  }
  assert.deepEqual(await broken(noNetwork, 'navigator.sendBeacon("/", "");'), [
    "no-restricted-properties",
  ]);
  // Lo que no es red ni almacenamiento sí se puede usar.
  assert.deepEqual(
    await broken(noNetwork, "void window.location; void navigator.language;"),
    [],
  );
});

test("cada capa importa de las que puede, solo tipos de las que le llegan por props, y de ninguna más", async () => {
  const rule = "@typescript-eslint/no-restricted-imports";
  assert.deepEqual(Object.keys(MAY_IMPORT).sort(), [...LAYERS].sort());
  for (const layer of LAYERS)
    for (const other of LAYERS.filter((name) => name !== layer)) {
      const allowed = MAY_IMPORT[layer][other];
      // Desde la misma profundidad y desde una subcarpeta de la capa.
      for (const path of [`../${other}/modulo`, `../../${other}`]) {
        const value = await broken(
          borders(layer),
          `import { valor } from "${path}"; void valor;`,
        );
        const type = await broken(
          borders(layer),
          `import type { Tipo } from "${path}"; export type Otro = Tipo;`,
        );
        const where = `${layer} ← ${path}`;
        assert.deepEqual(value, allowed === "todo" ? [] : [rule], where);
        assert.deepEqual(type, allowed === undefined ? [rule] : [], where);
      }
    }
});

test("una carpeta que solo se parece a una capa no es esa capa, y la propia no se cierra", async () => {
  const code = [
    'import { a } from "./vecino";',
    'import { b } from "../screens-old/x";',
    'import { c } from "../mi-ipc";',
    'import { d } from "react";',
    "void [a, b, c, d];",
  ].join("\n");
  for (const layer of LAYERS)
    assert.deepEqual(await broken(borders(layer), code), [], layer);
});

test("la API de Tauri solo se importa desde ipc, y axe desde ninguna capa", async () => {
  const rule = "@typescript-eslint/no-restricted-imports";
  const tauri = 'import { invoke } from "@tauri-apps/api/core"; void invoke;';
  const axe = 'import axe from "axe-core"; void axe;';
  for (const layer of LAYERS) {
    assert.deepEqual(
      await broken(borders(layer), tauri),
      layer === "ipc" ? [] : [rule],
      layer,
    );
    assert.deepEqual(await broken(borders(layer), axe), [rule], layer);
  }
  assert.deepEqual(await broken(restricted(TAURI, AXE), tauri), [rule]);
  assert.deepEqual(await broken(restricted(TAURI), axe), []);
});

/**
 * Reglas que la configuración real del repositorio aplica a un archivo, exista o no.
 * @param {string} file Ruta desde la raíz.
 */
async function applied(file) {
  const eslint = new ESLint({ cwd: ROOT });
  const { rules } = await eslint.calculateConfigForFile(file);
  return rules;
}

/**
 * Una regla tal como la deja ESLint al resolver la configuración: la severidad, en número.
 * @param {import("eslint").Linter.RulesRecord} rules
 * @param {string} name
 */
const resolved = (rules, name) => [2, ...rules[name].slice(1)];

test("la configuración del repositorio aplica esas reglas a la interfaz y a la página de Verify", async () => {
  const imports = "@typescript-eslint/no-restricted-imports";
  const network = ["no-restricted-globals", "no-restricted-properties"];
  for (const layer of LAYERS) {
    const rules = await applied(`ui/src/${layer}/carpeta/Muestra.tsx`);
    assert.deepEqual(rules[imports], resolved(borders(layer), imports), layer);
    for (const name of network)
      assert.deepEqual(rules[name], resolved(noNetwork, name), layer);
  }
  // Fuera de las capas (`App`, `main`) y en las pruebas: sin red, sin Tauri y sin axe.
  for (const file of ["ui/src/App.tsx", "ui/src/screens/Muestra.test.tsx"]) {
    const rules = await applied(file);
    assert.deepEqual(
      rules[imports],
      resolved(restricted(TAURI, AXE), imports),
      file,
    );
    for (const name of network)
      assert.deepEqual(rules[name], resolved(noNetwork, name), file);
  }
  // El arnés es el único que ejecuta axe.
  assert.deepEqual(
    (await applied("ui/src/test/harness.tsx"))[imports],
    resolved(restricted(TAURI), imports),
  );
  const page = await applied("verify/web/pagina.mjs");
  for (const name of network)
    assert.deepEqual(page[name], resolved(noNetwork, name));
  // Un guion de Node sí usa la red de su plataforma: la regla es de la interfaz.
  const script = await applied("scripts/muestra.mjs");
  for (const name of network) assert.equal(script[name], undefined);
});
