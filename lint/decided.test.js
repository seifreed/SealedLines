// «La proyección decide» y «ningún texto fuera del catálogo» se imponen al escribir, con las
// reglas de `decided.js`. Aquí se comprueba que cada una dispara con un fragmento que la
// incumple y que calla con el que la cumple; que la configuración las aplica a los archivos que
// debe lo comprueba `decided-config.test.js`. No busca esas formas en las fuentes de la interfaz
// (decisión 0030): prueba la regla, no el código que vigila.
import assert from "node:assert/strict";
import { test } from "node:test";

import {
  CATALOG_FIGURE,
  CATALOG_TEXT,
  CORE_STATE,
  DECIDED,
  MESSAGE_KEY,
  TEXT_PROPS,
} from "./decided.js";
import { SAYS, said, syntax } from "./testing.js";

/**
 * Cada fragmento de `wrong` incumple la regla una vez, con su mensaje, y ninguno de `fine`.
 * @param {{ selector: string, message: string }[]} list
 * @param {string} message
 * @param {{ wrong: string[], fine: string[] }} samples
 */
async function fires(list, message, { wrong, fine }) {
  for (const code of wrong)
    assert.deepEqual(await said(syntax(list), code), [message], code);
  for (const code of fine)
    assert.deepEqual(await said(syntax(list), code), [], code);
}

test("un estado del núcleo no se nombra fuera de un tipo", async () => {
  for (const state of [
    "pendiente",
    "cotejado",
    "discrepancia",
    "satisfecha",
    "cancelada",
  ])
    await fires([CORE_STATE], SAYS.state, {
      wrong: [`void (estado === "${state}");`],
      fine: [
        `type Estado = "${state}"; export type { Estado };`,
        // Solo la palabra entera es un estado.
        `void "${state}s"; void "no ${state}";`,
      ],
    });
});

test("la clave de un mensaje del núcleo no se lee para decidir", async () => {
  await fires([MESSAGE_KEY], SAYS.key, {
    wrong: ["void aviso.key;", "if (motivo.key === x) hacer();"],
    fine: ["void aviso.clave;", "void aviso.keys;", "const key = 1; void key;"],
  });
});

test("un límite del núcleo no se escribe en un atributo", async () => {
  const [, , limit] = DECIDED;
  for (const name of ["minLength", "maxLength", "min", "max", "step"])
    await fires([limit], SAYS.limit, {
      wrong: [`void <input ${name}={12} />;`, `void <input ${name}="12" />;`],
      fine: [
        `void <input ${name}={limits.phrase} />;`,
        // Otro atributo con el mismo comienzo o el mismo final no es un límite.
        `void <input ${name}imo={12} x${name}={12} />;`,
      ],
    });
});

test("el tamaño de página no se deduce comparando una longitud con una cifra", async () => {
  const [, , , page] = DECIDED;
  for (const operator of ["<", "<=", ">", ">="])
    await fires([page], SAYS.page, {
      wrong: [`void (lista.length ${operator} 20);`],
      fine: [
        // Vacía o con un elemento no es un tamaño de página.
        `void (lista.length ${operator} 0); void (lista.length ${operator} 1);`,
        `void (lista.size ${operator} 20); void (20 ${operator} lista.length);`,
      ],
    });
  await fires([page], SAYS.page, {
    wrong: ["void (lista.length > 2);"],
    fine: ["void (lista.length === 20);", "void (lista.length + 20);"],
  });
});

test("un carácter invisible o de dirección no se escribe en la interfaz", async () => {
  const [, , , , invisible] = DECIDED;
  const codes = [
    0x200b, 0x200f, 0x202a, 0x202e, 0x2060, 0x2069, 0xfeff, 0x200d, 0x202c,
    0x2064,
  ];
  for (const code of codes) {
    const hex = code.toString(16);
    await fires([invisible], SAYS.invisible, {
      wrong: [
        `void "a\\u${hex}b";`,
        `void "a\\u${hex.toUpperCase()}b";`,
        `void "a${String.fromCodePoint(code)}b";`,
      ],
      fine: [],
    });
  }
  // Los vecinos de cada rango son caracteres corrientes.
  for (const code of [0x200a, 0x2010, 0x2029, 0x202f, 0x205f, 0x206a, 0xfefe])
    await fires([invisible], SAYS.invisible, {
      wrong: [],
      fine: [
        `void "a\\u${code.toString(16)}b";`,
        `void "a${String.fromCodePoint(code)}b";`,
      ],
    });
});

test("la interfaz no fabrica líneas privadas ni reveladas", async () => {
  const [, , , , , line] = DECIDED;
  for (const kind of ["private", "revealed"])
    await fires([line], SAYS.line, {
      wrong: [`void { kind: "${kind}", text: t };`],
      fine: [
        `void { kind: "${kind}s" }; void { kind: "un${kind}" };`,
        `void { tipo: "${kind}" }; void (linea.kind === "${kind}");`,
      ],
    });
  assert.equal(DECIDED.length, 6);
  assert.deepEqual(DECIDED.slice(0, 2), [CORE_STATE, MESSAGE_KEY]);
});

test("un catálogo no escribe cifras de dos dígitos o más", async () => {
  await fires(CATALOG_FIGURE, SAYS.figure, {
    wrong: ['void "hasta 12 líneas";', "void `hasta 256`;", 'void "año 2026";'],
    fine: ['void "una de 2 o 3";', "void `paso 1`;", 'void "{count} líneas";'],
  });
  // En una plantilla con huecos cuenta cada tramo de texto.
  assert.deepEqual(
    await said(syntax(CATALOG_FIGURE), "void `a 10 ${b} c 20`;"),
    [SAYS.figure, SAYS.figure],
  );
  assert.equal(CATALOG_FIGURE.length, 1);
});

test("un texto visible no se escribe en un atributo ni en una rama de JSX", async () => {
  assert.equal(
    TEXT_PROPS,
    "/^(aria-label|aria-description|placeholder|title|alt|label)$/",
  );
  for (const name of [
    "aria-label",
    "aria-description",
    "placeholder",
    "title",
    "alt",
    "label",
  ])
    await fires(CATALOG_TEXT, SAYS.text, {
      wrong: [`void <img ${name}="Texto" />;`],
      fine: [
        `void <img ${name}={t("clave")} />;`,
        `void <img data-${name}="x" ${name}-x="x" />;`,
      ],
    });
  await fires(CATALOG_TEXT, SAYS.text, {
    wrong: [
      'void <p>{abierto ? "Sí" : t("no")}</p>;',
      "void <p>{abierto && `Sí`}</p>;",
      'void <>{abierto || "No"}</>;',
      "void <p>{abierto ? 'Sí' : null}</p>;",
    ],
    fine: [
      'void <p>{abierto ? t("si") : t("no")}</p>;',
      'void <p className={abierto ? "a" : "b"} />;',
      // Un número no es un texto, y fuera de JSX una rama es código corriente.
      "void <p>{abierto ? 1 : 2}</p>;",
      'void (abierto ? "a" : "b");',
    ],
  });
  assert.equal(CATALOG_TEXT.length, 2);
});
