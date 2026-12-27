// Lo que lee quien cruza una frontera de la interfaz: cada regla de `borders.js` dice qué hacer
// en su lugar. Y dos bordes de esas reglas que `borders.test.js` no pisa.
import assert from "node:assert/strict";
import { test } from "node:test";

import {
  AXE,
  LAYERS,
  TAURI,
  borders,
  noNetwork,
  restricted,
} from "./borders.js";
import { applied, said } from "./testing.js";

const NO_NETWORK =
  "La interfaz no usa la red ni el almacenamiento web: todo pasa por el núcleo.";

/**
 * El único mensaje que da un fragmento con unas reglas.
 * @param {import("eslint").Linter.RulesRecord} rules
 * @param {string} code
 */
async function only(rules, code) {
  const messages = await said(rules, code);
  assert.equal(messages.length, 1, code);
  return messages[0];
}

test("usar la red o el almacenamiento dice que todo pasa por el núcleo", async () => {
  for (const code of [
    "void fetch;",
    "void localStorage;",
    "void window.fetch;",
    "void self.indexedDB;",
    'navigator.sendBeacon("/", "");',
  ])
    assert.ok((await only(noNetwork, code)).endsWith(NO_NETWORK), code);
  // `sendBeacon` solo está cerrado en `navigator`: otro objeto puede tener un método con ese nombre.
  assert.deepEqual(
    await said(noNetwork, "otro.sendBeacon(); void navigator.onLine;"),
    [],
  );
});

test("importar lo que una capa no puede dice de dónde sí, con el nombre de las dos capas", async () => {
  const tauri = 'import { invoke } from "@tauri-apps/api/core"; void invoke;';
  assert.ok(
    (await only(borders("state"), tauri)).endsWith(
      "Usa la capa ui/src/ipc/ en lugar de la API de Tauri.",
    ),
  );
  assert.ok(
    (
      await only(borders("ipc"), 'import axe from "axe-core"; void axe;')
    ).endsWith(
      "La accesibilidad se comprueba con `expectAccessible` de ui/src/test/harness.tsx.",
    ),
  );
  assert.ok(
    (
      await only(
        borders("components"),
        'import { a } from "../screens/x"; void a;',
      )
    ).endsWith("ui/src/components/ no importa de ui/src/screens/."),
  );
  assert.ok(
    (
      await only(borders("screens"), 'import { a } from "../state/x"; void a;')
    ).endsWith(
      "ui/src/screens/ solo importa tipos de ui/src/state/: lo demás le llega por props.",
    ),
  );
  assert.equal(TAURI.group.length, 1);
  assert.equal(AXE.group.length, 1);
});

test("una capa importa de sí misma, también subiendo hasta su propia carpeta", async () => {
  for (const layer of LAYERS)
    assert.deepEqual(
      await said(
        borders(layer),
        `import { a } from "../${layer}/vecino"; import { b } from "../../${layer}"; void [a, b];`,
      ),
      [],
      layer,
    );
});

test("la regla sin tipos queda apagada: la sustituye la que distingue las importaciones de tipos", async () => {
  assert.equal(restricted(TAURI)["no-restricted-imports"], "off");
  assert.deepEqual(Object.keys(restricted()), [
    "no-restricted-imports",
    "@typescript-eslint/no-restricted-imports",
  ]);
  for (const file of ["ui/src/App.tsx", "ui/src/screens/Muestra.tsx"])
    assert.deepEqual((await applied(file))["no-restricted-imports"], [0], file);
});
