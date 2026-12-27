// La configuración del repositorio aplica las reglas de `decided.js` y las del catálogo a los
// archivos que debe: sin esto, quitar un bloque de `eslint.config.js` dejaría el lint en verde.
import assert from "node:assert/strict";
import { test } from "node:test";

import {
  CATALOG_FIGURE,
  CATALOG_TEXT,
  CORE_STATE,
  DECIDED,
  KEY_READERS,
  MESSAGE_KEY,
} from "./decided.js";
import { SAYS, SYNTAX, applied, said, syntax } from "./testing.js";

const TEXT_LITERALS = [2, { noStrings: true, ignoreProps: true }];

test("la configuración aplica «la proyección decide» a toda la interfaz, salvo a sus pruebas", async () => {
  for (const file of [
    "ui/src/App.tsx",
    "ui/src/state/muestra.ts",
    "ui/src/ipc/carpeta/muestra.ts",
    "ui/src/lib/muestra.ts",
    "ui/src/i18n/format.ts",
  ]) {
    const rules = await applied(file);
    assert.deepEqual(rules[SYNTAX], [2, ...DECIDED], file);
    assert.equal(rules["react/jsx-no-literals"], undefined, file);
  }
  for (const file of [
    "ui/src/screens/Muestra.test.tsx",
    "ui/src/components/muestra.test.ts",
    "ui/src/test/harness.tsx",
    "scripts/muestra.mjs",
    "verify/web/muestra.mjs",
    "vite.config.ts",
  ]) {
    const rules = await applied(file);
    assert.equal(rules[SYNTAX], undefined, file);
    assert.equal(rules["react/jsx-no-literals"], undefined, file);
  }
});

test("la configuración prohíbe los textos escritos en pantallas y componentes", async () => {
  for (const file of [
    "ui/src/screens/Muestra.tsx",
    "ui/src/screens/carpeta/Muestra.tsx",
    "ui/src/components/Muestra.tsx",
  ]) {
    const rules = await applied(file);
    assert.deepEqual(rules[SYNTAX], [2, ...CATALOG_TEXT, ...DECIDED], file);
    assert.deepEqual(rules["react/jsx-no-literals"], TEXT_LITERALS, file);
  }
  // La regla de React, con esas opciones, dispara con un texto entre etiquetas y con una
  // cadena en una expresión, y deja pasar el que sale del catálogo y los atributos, que
  // tienen su propia regla.
  const literals = { "react/jsx-no-literals": ["error", TEXT_LITERALS[1]] };
  for (const code of ["void <p>Texto</p>;", 'void <p>{"Texto"}</p>;'])
    assert.equal((await said(literals, code)).length, 1, code);
  for (const code of ['void <p>{t("clave")}</p>;', 'void <p className="a" />;'])
    assert.deepEqual(await said(literals, code), [], code);
  // Un módulo `.ts` de esas carpetas no pinta: solo le toca «la proyección decide».
  const module = await applied("ui/src/components/coreText.helper.ts");
  assert.deepEqual(module[SYNTAX], [2, ...DECIDED]);
});

test("solo quien redacta lo que dice el núcleo y quien reconoce sus rechazos leen la clave", async () => {
  assert.deepEqual(KEY_READERS, [
    "ui/src/components/coreText.ts",
    "ui/src/ipc/dispatch.ts",
  ]);
  const without = DECIDED.filter((rule) => rule !== MESSAGE_KEY);
  assert.equal(without.length, DECIDED.length - 1);
  for (const file of KEY_READERS)
    assert.deepEqual((await applied(file))[SYNTAX], [2, ...without], file);
  // Sus vecinos no.
  for (const file of ["ui/src/components/coreText2.ts", "ui/src/ipc/text.ts"])
    assert.deepEqual((await applied(file))[SYNTAX], [2, ...DECIDED], file);
});

test("un catálogo nombra los estados, y no lleva cifras, funciones, llamadas, interpolación ni código importado", async () => {
  const states = DECIDED.filter((rule) => rule !== CORE_STATE);
  assert.equal(states.length, DECIDED.length - 1);
  for (const file of [
    "ui/src/i18n/es/core.ts",
    "ui/src/i18n/oc-aranes/carpeta/import.ts",
  ]) {
    const rules = (await applied(file))[SYNTAX];
    assert.deepEqual(
      rules.slice(0, 1 + states.length + CATALOG_FIGURE.length),
      [2, ...states, ...CATALOG_FIGURE],
      file,
    );
    // Las cuatro reglas de datos están en la configuración: se prueban tal como quedan aplicadas.
    const data = rules.slice(1 + states.length + CATALOG_FIGURE.length);
    assert.equal(data.length, 4, file);
    const one = (/** @type {string} */ code) => said(syntax(data), code);
    assert.deepEqual(await one("export const a = () => 1;"), [SAYS.function]);
    assert.deepEqual(await one("export function a() {}"), [SAYS.function]);
    assert.deepEqual(await one("export const a = plural(1);"), [SAYS.call]);
    assert.deepEqual(await one("export const a = new Lista();"), [SAYS.call]);
    assert.deepEqual(await one("export const a = etiqueta`x`;"), [SAYS.call]);
    assert.deepEqual(await one("export const a = `x ${b}`;"), [SAYS.template]);
    assert.deepEqual(await one('import { a } from "./b"; void a;'), [
      SAYS.import,
    ]);
    assert.deepEqual(
      await one(
        'import type { Catalog } from "../types"; export const a: Catalog = { x: "y", z: `w` };',
      ),
      [],
    );
  }
  // Lo que compone los textos no es un catálogo.
  assert.deepEqual((await applied("ui/src/i18n/format.ts"))[SYNTAX], [
    2,
    ...DECIDED,
  ]);
});
