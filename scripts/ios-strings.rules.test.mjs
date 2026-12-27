// Reglas de lectura de `strings.xml` y de los catálogos de iOS, con sus mensajes exactos y con
// catálogos escritos a mano: lo que `ios-strings.test.mjs` comprueba con los siete idiomas.
import assert from "node:assert/strict";
import { test } from "node:test";
import { androidResources, textsFor } from "./ios-strings-android.mjs";
import {
  differences,
  infoPlist,
  iosText,
  LANGUAGES,
  localizable,
  markers,
  REFERENCE,
} from "./ios-strings-catalog.mjs";

/** @import { Language } from "./ios-strings-android.mjs" */

const xml = (/** @type {string[]} */ ...elements) =>
  `<resources>\n${elements.join("\n")}\n</resources>\n`;
/**
 * @param {string} name
 * @param {string} text
 * @param {boolean} [fixed] Solo se declara en el idioma de referencia.
 */
const string = (name, text, fixed = false) =>
  `<string name="${name}"${fixed ? ' translatable="false"' : ""}>${text}</string>`;
/**
 * @param {string} name
 * @param {Record<string, string>} forms
 */
const plurals = (name, forms) =>
  `<plurals name="${name}">${Object.entries(forms)
    .map(([quantity, text]) => `<item quantity="${quantity}">${text}</item>`)
    .join("")}</plurals>`;
/**
 * @param {string} file
 * @param {string[]} elements
 * @returns {Language}
 */
const language = (file, ...elements) => ({
  file,
  resources: androidResources(xml(...elements), file),
});
/** @param {string} value */
const unit = (value) => ({ stringUnit: { state: "translated", value } });

const ES = "values/strings.xml";
const EN = "values-en/strings.xml";
const COUNT_ES = plurals("count", { one: "%1$d cosa", other: "%1$d cosas" });
const COUNT_EN = plurals("count", { one: "%1$d thing", other: "%1$d things" });
const reference = () =>
  language(
    ES,
    string("app_name", "App", true),
    string("hello", "Hola %1$s"),
    COUNT_ES,
  );
/** @param {string[]} elements */
const pair = (...elements) =>
  new Map([
    ["es", reference()],
    ["en", language(EN, ...elements)],
  ]);

test("los idiomas de iOS y sus carpetas de Android son los de la decisión 0040", () => {
  assert.equal(REFERENCE, "es");
  assert.deepEqual(Object.entries(LANGUAGES), [
    ["es", "values"],
    ["en", "values-en"],
    ["ca-ES", "values-ca"],
    ["ca-ES-valencia", "values-b+ca+Latn+valencia"],
    ["eu", "values-eu"],
    ["gl", "values-gl"],
    ["oc", "values-oc"],
  ]);
});

test("cada entidad y cada secuencia con barra de Android se lee como el carácter que es", () => {
  const resources = androidResources(
    [
      '<?xml version="1.0" encoding="utf-8"?>',
      "<!-- uno --><!-- dos -->",
      xml(
        string("a", " &lt;b&gt; \\&quot;c\\&quot; \\&apos;d\\&apos; &amp; "),
        string("b", 'l\\\'a \\"b\\" c\\\\d e\\nf \\@g \\?h'),
        string("c", "Fijo", true),
        plurals("d", { one: "una \\@", other: "&amp; más" }),
      ),
    ].join("\n"),
    "s.xml",
  );
  assert.deepEqual(
    [...resources],
    [
      ["a", { translatable: true, text: "<b> \"c\" 'd' &" }],
      ["b", { translatable: true, text: 'l\'a "b" c\\d e\nf @g ?h' }],
      ["c", { translatable: false, text: "Fijo" }],
      ["d", { translatable: true, text: { one: "una @", other: "& más" } }],
    ],
  );
});

test("lo que un strings.xml lleva y no se entiende se nombra con archivo y clave", () => {
  /** @type {[body: string, message: string][]} */
  const broken = [
    [string("a", "con <b>marcado</b>"), "s.xml: «a»: lleva marcado"],
    [string("a", "l'altra"), "s.xml: «a»: lleva comillas sin barra"],
    [string("a", 'di \\\\"x'), "s.xml: «a»: lleva comillas sin barra"],
    [string("a", "salto\\tde"), "s.xml: «a»: secuencia desconocida \\t"],
    // De dos problemas se nombra el primero que se comprueba.
    [string("a", "l'a  b"), "s.xml: «a»: lleva comillas sin barra"],
    [string("a", "con &nbsp;"), "s.xml: «a»: entidad desconocida &nbsp;"],
    [
      string("a", "dos  juntos"),
      "s.xml: «a»: lleva espacios que Android funde",
    ],
    [string("a", "un\ttab"), "s.xml: «a»: lleva espacios que Android funde"],
    [string("a", "un\nsalto"), "s.xml: «a»: lleva espacios que Android funde"],
    [string("a", "x") + string("a", "y"), "s.xml: «a» repetida"],
    [string("a", "x") + plurals("a", { other: "y" }), "s.xml: «a» repetida"],
    [
      '<string-array name="a"><item>x</item></string-array>',
      "s.xml: hay contenido que no se entiende",
    ],
    [string("a", "x") + "suelto", "s.xml: hay contenido que no se entiende"],
    [plurals("a", { one: "x" }), "s.xml: «a»: el plural no se entiende"],
    [
      plurals("a", { other: "x" }).replace("</plurals>", "suelto</plurals>"),
      "s.xml: «a»: el plural no se entiende",
    ],
    [plurals("a", { other: "l'a" }), "s.xml: «a»: lleva comillas sin barra"],
  ];
  for (const [body, message] of broken)
    assert.throws(
      () => androidResources(xml(body), "s.xml"),
      { message },
      body,
    );
  for (const text of ["<otro/>", "", "antes<resources></resources>"])
    assert.throws(() => androidResources(text, "s.xml"), {
      message: "s.xml: no es un <resources>",
    });
  assert.deepEqual(
    [...androidResources("<resources></resources>", "s.xml")],
    [],
  );
});

test("cada idioma lleva sus textos traducibles y, de la referencia, los que no se traducen", () => {
  const es = reference();
  const en = language(EN, string("hello", "Hello %1$s"), COUNT_EN);
  assert.deepEqual([...textsFor(es, es)], [...es.resources]);
  assert.deepEqual(
    [...textsFor(es, en)],
    [
      ["app_name", { translatable: false, text: "App" }],
      ["hello", { translatable: true, text: "Hello %1$s" }],
      [
        "count",
        {
          translatable: true,
          text: { one: "%1$d thing", other: "%1$d things" },
        },
      ],
    ],
  );
  /** @type {[elements: string[], message: string][]} */
  const broken = [
    [
      [string("hello", "Hello"), COUNT_EN, string("nueva", "New")],
      `${EN}: «nueva» no es traducible en ${ES}`,
    ],
    [
      [string("app_name", "App"), string("hello", "Hello"), COUNT_EN],
      `${EN}: «app_name» no es traducible en ${ES}`,
    ],
    [[COUNT_EN], `${EN}: falta «hello»`],
    [[string("hello", "Hello")], `${EN}: falta «count»`],
    [
      [plurals("hello", { other: "Hello" }), COUNT_EN],
      `${EN}: «hello» no es de la misma clase`,
    ],
    [
      [string("hello", "Hello"), string("count", "%1$d")],
      `${EN}: «count» no es de la misma clase`,
    ],
  ];
  for (const [elements, message] of broken)
    assert.throws(() => textsFor(es, language(EN, ...elements)), { message });
});

test("el catálogo de textos tiene la forma que guarda Xcode, clave a clave", () => {
  const catalog = localizable(pair(string("hello", "Hello %1$s"), COUNT_EN));
  assert.deepEqual(catalog, {
    sourceLanguage: "es",
    strings: {
      app_name: {
        extractionState: "manual",
        localizations: { es: unit("App"), en: unit("App") },
        shouldTranslate: false,
      },
      hello: {
        extractionState: "manual",
        localizations: { es: unit("Hola %1$@"), en: unit("Hello %1$@") },
      },
      count: {
        extractionState: "manual",
        localizations: {
          es: {
            variations: {
              plural: {
                one: unit("%1$lld cosa"),
                other: unit("%1$lld cosas"),
              },
            },
          },
          en: {
            variations: {
              plural: {
                one: unit("%1$lld thing"),
                other: unit("%1$lld things"),
              },
            },
          },
        },
      },
    },
    version: "1.0",
  });
  assert.deepEqual(Object.keys(Object(catalog["strings"])), [
    "app_name",
    "hello",
    "count",
  ]);
});

test("sin el idioma de referencia, o con un marcador sin equivalente, no hay catálogo", () => {
  assert.throws(() => localizable(new Map()), {
    message: "Falta el idioma es",
  });
  assert.throws(() => infoPlist(new Map([["en", reference()]])), {
    message: "Falta el idioma es",
  });
  assert.throws(
    () => localizable(pair(string("hello", "Hello %1$x"), COUNT_EN)),
    { message: `${EN}: «hello»: marcador «%1$x» sin equivalente` },
  );
  assert.throws(
    () =>
      localizable(
        pair(
          string("hello", "Hello"),
          plurals("count", { other: "un 5 % más" }),
        ),
      ),
    { message: `${EN}: «count»: marcador «%» sin equivalente` },
  );
  assert.throws(() => iosText("%1$.2f", "a"), {
    message: "a: marcador «%» sin equivalente",
  });
  assert.equal(iosText("%s %2$d %% %1$s", "a"), "%@ %2$lld %% %1$@");
  assert.deepEqual(markers("100%% %d %1$s %"), ["%d", "%1$s", "%"]);
});

const SCAN_ES = [
  string("app_name", "App", true),
  string("scan_codes", "Leer"),
  string("scan_hint", "Apunta. No se guarda."),
];
/** @param {string[]} english */
const scanning = (english) =>
  new Map([
    ["es", language(ES, ...SCAN_ES)],
    ["en", language(EN, ...english)],
  ]);

test("el catálogo de Info.plist lleva el nombre y el motivo de la cámara, clave a clave", () => {
  assert.deepEqual(
    infoPlist(
      scanning([
        string("scan_codes", "Scan"),
        string("scan_hint", "Point. Nothing kept."),
      ]),
    ),
    {
      sourceLanguage: "es",
      strings: {
        CFBundleDisplayName: {
          extractionState: "manual",
          localizations: { es: unit("App"), en: unit("App") },
          shouldTranslate: false,
        },
        NSCameraUsageDescription: {
          extractionState: "manual",
          localizations: {
            es: unit("Leer. No se guarda."),
            en: unit("Scan. Nothing kept."),
          },
        },
      },
      version: "1.0",
    },
  );
});

test("el motivo de la cámara exige dos frases en `scan_hint` y las tres frases que usa", () => {
  const codes = string("scan_codes", "Scan");
  for (const hint of ["Point and keep nothing.", "Point. Nothing. Kept."])
    assert.throws(
      () => infoPlist(scanning([codes, string("scan_hint", hint)])),
      { message: `${EN}: «scan_hint» ya no tiene dos frases` },
    );
  /** @type {[missing: string, spanish: string[]][]} */
  const incomplete = [
    ["scan_hint", [SCAN_ES[0] ?? "", SCAN_ES[1] ?? ""]],
    ["app_name", [SCAN_ES[1] ?? "", SCAN_ES[2] ?? ""]],
    [
      "scan_codes",
      [
        SCAN_ES[0] ?? "",
        plurals("scan_codes", { other: "Leer" }),
        SCAN_ES[2] ?? "",
      ],
    ],
  ];
  // De varias faltas se nombra la primera que se lee: las frases, el nombre y el motivo.
  const only =
    (/** @type {string[]} */ ...spanish) =>
    () =>
      infoPlist(new Map([["es", language(ES, ...spanish)]]));
  assert.throws(only(string("scan_hint", "Una sola frase.")), {
    message: `${ES}: «scan_hint» ya no tiene dos frases`,
  });
  assert.throws(only(SCAN_ES[2] ?? ""), {
    message: `${ES}: falta la frase «app_name»`,
  });
  for (const [missing, spanish] of incomplete)
    assert.throws(
      () => infoPlist(new Map([["es", language(ES, ...spanish)]])),
      { message: `${ES}: falta la frase «${missing}»` },
    );
});

test("una diferencia se nombra por su camino, sin las claves que solo dan estructura", () => {
  const nested = (/** @type {unknown} */ value) => ({
    strings: {
      a: {
        localizations: {
          es: { variations: { plural: { one: { stringUnit: { value } } } } },
        },
      },
    },
  });
  assert.deepEqual(differences(nested("%1$@ x"), nested("%1$@ y")), [
    "a › es › plural › one: el texto es «%1$@ y» y en Android, «%1$@ x»",
  ]);
  assert.deepEqual(differences(nested("%1$@ %2$lld"), nested("%2$lld %1$@")), [
    "a › es › plural › one: los marcadores son «%2$lld %1$@» y en Android, «%1$@ %2$lld»",
  ]);
  const shape = ["a › es › plural › one: no tiene la forma esperada"];
  assert.deepEqual(differences(nested("x"), nested({})), shape);
  assert.deepEqual(differences(nested("x"), nested(5)), shape);
  assert.deepEqual(differences(nested(5), nested("x")), shape);
  assert.deepEqual(differences(nested(false), nested(true)), shape);
  assert.deepEqual(differences(nested(null), nested({})), shape);
  assert.deepEqual(differences(nested(5), nested(5)), []);
  assert.deepEqual(differences("x", "y"), [
    ": el texto es «y» y en Android, «x»",
  ]);
  // Las claves se recorren en orden, falten o sobren.
  assert.deepEqual(differences({ c: 1, a: 1 }, { d: 1, b: 1 }), [
    "falta a",
    "sobra b",
    "falta c",
    "sobra d",
  ]);
});
