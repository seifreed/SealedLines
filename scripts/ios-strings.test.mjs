import assert from "node:assert/strict";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { fileURLToPath } from "node:url";
import { androidResources } from "./ios-strings-android.mjs";
import {
  differences,
  formatCatalog,
  infoPlist,
  iosText,
  LANGUAGES,
  localizable,
  markers,
  REFERENCE,
} from "./ios-strings-catalog.mjs";
import { LOCALIZABLE, main } from "./ios-strings.mjs";
import { at } from "./testing.mjs";
import { run } from "./lib/process.mjs";

/** @import { Language } from "./ios-strings-android.mjs" */

const ANDROID = "mobile/android/app/src/main/res";
const IOS = "mobile/ios/SealedLinesVerify/Resources/Localization";

/**
 * Un `strings.xml` como los del repositorio, con los textos que usan los catálogos.
 * @param {string} mark Lo que distingue a este idioma en cada texto.
 * @param {boolean} reference Lleva además lo que solo declara el idioma de referencia.
 */
const strings = (mark, reference) =>
  [
    '<?xml version="1.0" encoding="utf-8"?>',
    '<!-- Comentario con <string name="falsa">texto</string> dentro -->',
    "<resources>",
    reference
      ? '    <string name="app_name" translatable="false">SealedLines Verify</string>'
      : "",
    `    <string name="scan_codes">Leer códigos ${mark}</string>`,
    `    <string name="scan_hint">Apunta a l\\'altra pantalla ${mark}. No se guardan ${mark}.</string>`,
    `    <string name="scan_progress">${mark}: %1$d de %2$d</string>`,
    `    <string name="error_code">${mark} &amp; código: %1$s</string>`,
    '    <plurals name="lines_summary_revealed">',
    `        <item quantity="one">%1$d mensaje ${mark}</item>`,
    `        <item quantity="other">%1$d mensajes ${mark}</item>`,
    "    </plurals>",
    "</resources>",
    "",
  ].join("\n");

/** Los siete idiomas, leídos de textos de prueba. */
function languages() {
  /** @type {Map<string, Language>} */
  const read = new Map();
  for (const [id, folder] of Object.entries(LANGUAGES)) {
    const file = `${folder}/strings.xml`;
    const xml = strings(id, id === REFERENCE);
    read.set(id, { file, resources: androidResources(xml, file) });
  }
  return read;
}

/**
 * El catálogo que se deriva de los textos de prueba, con un cambio.
 * @param {(strings: Record<string, any>) => void} change
 */
function changed(change) {
  const catalog = structuredClone(localizable(languages()));
  change(/** @type {Record<string, any>} */ (catalog["strings"]));
  return differences(localizable(languages()), catalog);
}

test("lee frases, plurales y textos que no se traducen, sin las barras de Android", () => {
  const resources = androidResources(strings("x", true), "strings.xml");
  assert.deepEqual(
    [...resources.keys()],
    [
      "app_name",
      "scan_codes",
      "scan_hint",
      "scan_progress",
      "error_code",
      "lines_summary_revealed",
    ],
  );
  assert.deepEqual(resources.get("app_name"), {
    translatable: false,
    text: "SealedLines Verify",
  });
  assert.equal(
    resources.get("scan_hint")?.text,
    "Apunta a l'altra pantalla x. No se guardan x.",
  );
  assert.equal(resources.get("error_code")?.text, "x & código: %1$s");
  assert.deepEqual(resources.get("lines_summary_revealed")?.text, {
    one: "%1$d mensaje x",
    other: "%1$d mensajes x",
  });
});

test("no lee a medias un strings.xml que lleva algo que no entiende", () => {
  const wrapped = (/** @type {string} */ body) =>
    `<resources>${body}</resources>`;
  for (const [body, reason] of /** @type {[string, RegExp][]} */ ([
    ['<string name="a">con <b>marcado</b></string>', /marcado/],
    ['<string name="a">l\'altra</string>', /comillas sin barra/],
    ['<string name="a">salto\\tde línea</string>', /secuencia desconocida/],
    ['<string name="a">con &nbsp; entidad</string>', /entidad desconocida/],
    ['<string name="a">dos  espacios</string>', /espacios/],
    ['<string name="a">x</string><string name="a">y</string>', /repetida/],
    ['<string-array name="a"><item>x</item></string-array>', /no se entiende/],
    [
      '<plurals name="a"><item quantity="one">x</item></plurals>',
      /«a»: el plural no se entiende/,
    ],
  ]))
    assert.throws(() => androidResources(wrapped(body), "strings.xml"), reason);
  assert.throws(() => androidResources("<otro/>", "strings.xml"), /resources/);
});

test("convierte los marcadores de Android a los de iOS y rechaza los que no conoce", () => {
  assert.equal(iosText("%1$s y %2$s.", "a"), "%1$@ y %2$@.");
  assert.equal(iosText("Posición %1$d · %2$s", "a"), "Posición %1$lld · %2$@");
  assert.equal(iosText("%d de %s al 100%%", "a"), "%lld de %@ al 100%%");
  assert.deepEqual(markers("%1$lld de %2$@ al 100%%"), ["%1$lld", "%2$@"]);
  assert.throws(() => iosText("%1$.2f", "a"), /«%» sin equivalente/);
  assert.throws(() => iosText("%1$x", "a"), /«%1\$x» sin equivalente/);
  assert.throws(() => iosText("un 5 % más", "a"), /sin equivalente/);
});

test("el catálogo lleva las claves de Android en los siete idiomas", () => {
  const catalog = localizable(languages());
  const ids = Object.keys(LANGUAGES).sort();
  assert.equal(catalog["sourceLanguage"], "es");
  for (const name of ["scan_progress", "lines_summary_revealed", "app_name"])
    assert.deepEqual(
      Object.keys(Object(at(catalog, "strings", name, "localizations"))).sort(),
      ids,
    );
  assert.equal(
    at(
      catalog,
      "strings",
      "scan_progress",
      "localizations",
      "oc",
      "stringUnit",
      "value",
    ),
    "oc: %1$lld de %2$lld",
  );
  assert.equal(
    at(
      catalog,
      "strings",
      "lines_summary_revealed",
      "localizations",
      "ca-ES-valencia",
      "variations",
      "plural",
      "one",
      "stringUnit",
      "value",
    ),
    "%1$lld mensaje ca-ES-valencia",
  );
  // Lo que Android no traduce vale igual en todos los idiomas y Xcode no lo ofrece a traducir.
  assert.equal(at(catalog, "strings", "app_name", "shouldTranslate"), false);
  assert.equal(
    at(
      catalog,
      "strings",
      "app_name",
      "localizations",
      "eu",
      "stringUnit",
      "value",
    ),
    "SealedLines Verify",
  );
  assert.deepEqual(differences(catalog, structuredClone(catalog)), []);
});

test("el motivo de la cámara se compone con textos de Android, en cada idioma", () => {
  const catalog = infoPlist(languages());
  assert.equal(
    at(
      catalog,
      "strings",
      "NSCameraUsageDescription",
      "localizations",
      "gl",
      "stringUnit",
      "value",
    ),
    "Leer códigos gl. No se guardan gl.",
  );
  assert.equal(
    at(
      catalog,
      "strings",
      "CFBundleDisplayName",
      "localizations",
      "en",
      "stringUnit",
      "value",
    ),
    "SealedLines Verify",
  );
  const broken = languages();
  broken.set("eu", {
    file: "values-eu/strings.xml",
    resources: androidResources(
      strings("eu", false).replace(". No se guardan", " y no se guardan"),
      "values-eu/strings.xml",
    ),
  });
  assert.throws(() => infoPlist(broken), /values-eu.*dos frases/);
});

test("señala la clave, el plural o el marcador que no es el de Android", () => {
  assert.deepEqual(
    changed((strings) => delete strings["scan_progress"]),
    ["falta scan_progress"],
  );
  assert.deepEqual(
    changed((strings) => delete strings["scan_codes"].localizations.eu),
    ["falta scan_codes › eu"],
  );
  assert.deepEqual(
    changed((strings) => (strings["nueva"] = { extractionState: "manual" })),
    ["sobra nueva"],
  );
  assert.deepEqual(
    changed(
      (strings) =>
        delete strings["lines_summary_revealed"].localizations.gl.variations
          .plural.one,
    ),
    ["falta lines_summary_revealed › gl › plural › one"],
  );
  assert.deepEqual(
    changed(
      (strings) =>
        (strings["lines_summary_revealed"].localizations.oc = {
          stringUnit: { state: "translated", value: "%1$lld mensajes oc" },
        }),
    ),
    [
      "sobra lines_summary_revealed › oc › stringUnit",
      "falta lines_summary_revealed › oc › variations",
    ],
  );
  assert.deepEqual(
    changed(
      (strings) =>
        (strings["scan_progress"].localizations.en.stringUnit.value =
          "en: %1$lld de %2$@"),
    ),
    [
      "scan_progress › en: los marcadores son «%1$lld %2$@» y en Android, «%1$lld %2$lld»",
    ],
  );
  assert.deepEqual(
    changed(
      (strings) =>
        (strings["scan_codes"].localizations.es.stringUnit.value = "Otro"),
    ),
    ["scan_codes › es: el texto es «Otro» y en Android, «Leer códigos es»"],
  );
  assert.deepEqual(
    changed(
      (strings) => (strings["scan_codes"].localizations.es.stringUnit = "Otro"),
    ),
    ["scan_codes › es: no tiene la forma esperada"],
  );
});

test("un idioma de Android con otras claves detiene la derivación", () => {
  const without = languages();
  without.set("gl", {
    file: "values-gl/strings.xml",
    resources: androidResources(
      strings("gl", false).replace(/.*scan_progress.*\n/, ""),
      "values-gl/strings.xml",
    ),
  });
  assert.throws(() => localizable(without), /values-gl.*falta «scan_progress»/);
  const extra = languages();
  extra.set("en", {
    file: "values-en/strings.xml",
    resources: androidResources(strings("en", true), "values-en/strings.xml"),
  });
  assert.throws(
    () => localizable(extra),
    /values-en.*«app_name» no es traducible/,
  );
  const flattened = languages();
  flattened.set("oc", {
    file: "values-oc/strings.xml",
    resources: androidResources(
      strings("oc", false).replace(
        /<plurals[\s\S]*<\/plurals>/,
        '<string name="lines_summary_revealed">%1$d</string>',
      ),
      "values-oc/strings.xml",
    ),
  });
  assert.throws(() => localizable(flattened), /values-oc.*misma clase/);
});

test("escribe los catálogos como los guarda Xcode", () => {
  assert.equal(
    formatCatalog({
      version: "1.0",
      strings: { b: { "x : y": "a: b" }, a: 1 },
    }),
    [
      "{",
      '  "strings" : {',
      '    "a" : 1,',
      '    "b" : {',
      '      "x : y" : "a: b"',
      "    }",
      "  },",
      '  "version" : "1.0"',
      "}",
    ].join("\n"),
  );
});

/** @type {string} */
let root;
before(async () => {
  root = await mkdtemp(join(tmpdir(), "ios-strings-"));
  for (const [id, folder] of Object.entries(LANGUAGES)) {
    await mkdir(join(root, ANDROID, folder), { recursive: true });
    await writeFile(
      join(root, ANDROID, folder, "strings.xml"),
      strings(id, id === REFERENCE),
    );
  }
  await mkdir(join(root, ANDROID, "layout"), { recursive: true });
  await writeFile(join(root, ANDROID, "layout", "main.xml"), "<LinearLayout/>");
  await mkdir(join(root, IOS), { recursive: true });
});
after(() => rm(root, { recursive: true, force: true }));

test("la orden escribe los catálogos, los da por buenos y falla cuando dejan de coincidir", async (t) => {
  t.mock.method(console, "log", () => {});
  const errors = t.mock.method(console, "error", () => {});
  const said = () => errors.mock.calls.map(({ arguments: [line] }) => line);
  assert.equal(await main(["--otra"], root), 2);
  assert.equal(await main([], root), 1);
  assert.match(String(said().at(-3)), /Localizable\.xcstrings: no existe/);
  assert.equal(await main(["--write"], root), 0);
  assert.equal(await main([], root), 0);

  const catalog = join(root, IOS, LOCALIZABLE);
  const written = await readFile(catalog, "utf8");
  await writeFile(catalog, written.replace("oc: %1$lld de", "oc: %1$@ de"));
  errors.mock.resetCalls();
  assert.equal(await main([], root), 1);
  assert.equal(
    said()[0],
    "Localizable.xcstrings: scan_progress › oc: los marcadores son «%1$@ %2$lld» y en Android, «%1$lld %2$lld»",
  );
  await writeFile(catalog, "{");
  assert.equal(await main([], root), 1);
  assert.equal(said().at(-2), "Localizable.xcstrings: JSON no válido");
  await writeFile(catalog, written);
  assert.equal(await main([], root), 0);

  // Un idioma nuevo en Android debe llegar a iOS: no se compara sin él.
  await mkdir(join(root, ANDROID, "values-fr"));
  await writeFile(
    join(root, ANDROID, "values-fr", "strings.xml"),
    strings("fr", false),
  );
  assert.equal(await main([], root), 1);
  assert.match(
    String(said().at(-2)),
    /Android publica .*values-fr.* e iOS espera/,
  );
});

test("los catálogos del repositorio son los que se derivan de Android", async (t) => {
  t.mock.method(console, "log", () => {});
  assert.equal(await main([]), 0);
});

test("la orden CLI analiza solo los argumentos del usuario", () => {
  const root = fileURLToPath(new URL("..", import.meta.url));
  const script = fileURLToPath(new URL("./ios-strings.mjs", import.meta.url));
  const result = run(process.execPath, [script, "--otra"], {
    cwd: root,
    timeout: 5000,
  });
  assert.equal(result.status, 2);
  assert.match(result.stderr, /Uso: ios-strings\.mjs \[--write\]/);
});
