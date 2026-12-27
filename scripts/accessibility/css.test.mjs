import assert from "node:assert/strict";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { present } from "../testing.mjs";
import {
  bearsColor,
  color,
  paints,
  parseRules,
  parseSheet,
  readStylesheet,
  rulesFor,
} from "./css.mjs";

const rules = parseRules(`
  :root { --ink: #123; --paper: white; --accent: var(--ink); --loop: var(--loop);
    color: var(--ink); background: var( --paper ); }
  button, .primary { color: #FFF; background: #1b4d3e; }
  .primary { border: 0; }
  .alias { color: var(--accent); }
  .lost { color: var(--missing); }
  .loop { color: var(--loop); }
  .named { color: red; }
`);

test("las reglas se agrupan por selector y acumulan declaraciones", () => {
  assert.match(present(rules.get("button")), /background: #1b4d3e;/);
  assert.match(present(rules.get(".primary")), /color: #FFF;.*border: 0;/s);
});

test("los comentarios no forman parte de selectores ni declaraciones", () => {
  const commented = parseRules(`
    /* Texto */
    :root { /* tinta */ --ink: #123; /* papel */ --paper: #fff; }
    /* Botones { color: #000; } */
    button { color: var(--ink); /* fondo */ background: var(--paper); }
  `);
  assert.deepEqual([...commented.keys()], [":root", "button"]);
  assert.equal(color(commented, "button", "color"), "#112233");
  assert.equal(color(commented, "button", "background"), "#ffffff");
});

test("las importaciones relativas se leen en el orden de la cascada", async () => {
  const directory = await mkdtemp(join(tmpdir(), "sealedlines-css-"));
  const files = {
    "index.css":
      '/* orden */\n@import "./tokens.css";\n@import "./base.css";\n',
    "tokens.css": ":root { --ink: #123; --paper: #fff; }\n",
    "base.css": '@import "./links.css";\n:root { color: var(--ink); }\n',
    "links.css": "a { color: #456; }\n",
    "loop.css": '@import "./loop.css";\n',
    "lost.css": '@import "./missing.css";\n',
  };
  try {
    for (const [name, text] of Object.entries(files))
      await writeFile(join(directory, name), text);
    const css = await readStylesheet(join(directory, "index.css"));
    assert.doesNotMatch(css, /@import|orden/);
    const order = ["--ink: #123", "a { color", "color: var(--ink)"];
    assert.deepEqual(
      order.toSorted((a, b) => css.indexOf(a) - css.indexOf(b)),
      order,
    );
    const imported = parseRules(css);
    assert.equal(color(imported, ":root", "color"), "#112233");
    assert.equal(color(imported, "a", "color"), "#445566");
    await assert.rejects(
      readStylesheet(join(directory, "loop.css")),
      /Importación circular/,
    );
    await assert.rejects(readStylesheet(join(directory, "lost.css")), /ENOENT/);
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
});

test("las reglas de una condición se leen aparte y solo valen en su tema", () => {
  const sheet = parseSheet(`
    @charset "utf-8";
    :root { --bg: #fff; --fg: #111; }
    @media  (prefers-color-scheme:   dark) {
      :root { --bg: #000; --fg: #eee; }
      .extra, p { color: #abc; }
    }
    p { color: var(--fg); background: var(--bg); }
    @media (max-width: 40rem) { p { margin: 0; } }
  `);
  const dark = "@media (prefers-color-scheme: dark)";
  assert.deepEqual(
    [...sheet.conditional.keys()],
    [dark, "@media (max-width: 40rem)"],
  );
  const light = rulesFor(sheet);
  assert.equal(color(light, "p", "color"), "#111111");
  assert.equal(color(light, "p", "background"), "#ffffff");
  assert.equal(light.has(".extra"), false);
  // En el tema oscuro ganan las reglas de la condición, que van después en la cascada.
  const themed = rulesFor(sheet, [dark]);
  assert.equal(color(themed, "p", "color"), "#aabbcc");
  assert.equal(color(themed, "p", "background"), "#000000");
  assert.throws(
    () => rulesFor(sheet, ["@media print"]),
    /La hoja no tiene la condición @media print/,
  );
  assert.equal(bearsColor(present(sheet.conditional.get(dark))), true);
  assert.equal(
    bearsColor(present(sheet.conditional.get("@media (max-width: 40rem)"))),
    false,
  );
});

test("una hoja que no se entiende se rechaza en lugar de medirse a medias", () => {
  assert.throws(() => parseSheet("a { color: #000;"), /Llave sin cerrar/);
  assert.throws(() => parseSheet("a { b { color: #000; } }"), /Regla anidada/);
  assert.throws(
    () =>
      parseSheet("@media print { @media (min-width: 1px) { a { top: 0 } } }"),
    /Condición anidada/,
  );
  assert.throws(() => parseSheet("a { top: 0 } resto"), /Texto suelto/);
});

test("gana la última declaración de una propiedad, con cualquiera de sus nombres", () => {
  const cascade = parseRules(`
    a { color: #000; background-color: #fff; }
    a { color: #333; background: #eee; }
  `);
  assert.equal(color(cascade, "a", "color"), "#333333");
  assert.equal(color(cascade, "a", "background"), "#eeeeee");
});

test("heredar o no pintar no cuenta como color propio", () => {
  const sheet = parseRules(`
    a { color: inherit; background: none; }
    b { color: currentColor; background: transparent; }
    i { color: #000; }
    u { background-color: #fff; }
  `);
  assert.deepEqual(
    ["a", "b", "i", "u", "ausente"].map((selector) => [
      paints(sheet, selector, "color"),
      paints(sheet, selector, "background"),
    ]),
    [
      [false, false],
      [false, false],
      [true, false],
      [false, true],
      [false, false],
    ],
  );
});

test("los colores literales se normalizan a seis dígitos", () => {
  assert.equal(color(rules, "button", "color"), "#FFFFFF");
  assert.equal(color(rules, "button", "background"), "#1b4d3e");
  assert.equal(color(parseRules("a{color:white;}"), "a", "color"), "#ffffff");
});

test("var(--x) se resuelve con las variables de :root, también encadenadas", () => {
  assert.equal(color(rules, ":root", "color"), "#112233");
  assert.equal(color(rules, ":root", "background"), "#ffffff");
  assert.equal(color(rules, ".alias", "color"), "#112233");
});

test("se rechazan reglas, colores y variables que no se pueden resolver", () => {
  assert.throws(() => color(rules, ".nada", "color"), /Falta la regla \.nada/);
  assert.throws(
    () => color(rules, ".named", "color"),
    /Revisa el color \.named color/,
  );
  assert.throws(
    () => color(rules, ".alias", "background"),
    /Revisa el color \.alias background/,
  );
  assert.throws(
    () => color(rules, ".lost", "color"),
    /Revisa la variable --missing de :root/,
  );
  assert.throws(
    () => color(rules, ".loop", "color"),
    /Variable circular --loop/,
  );
});

test("el texto entre dos importaciones queda en su sitio, y una cadena circular de dos hojas se rechaza", async () => {
  const directory = await mkdtemp(join(tmpdir(), "sealedlines-css-"));
  const files = {
    "index.css":
      'a { top: 0 }\n@import "./uno.css";\nb { top: 1 }\n@import "./dos.css";\nc { top: 2 }\n',
    "uno.css": "u { top: 3 }\n",
    "dos.css": "d { top: 4 }\n",
    "ida.css": '@import "./vuelta.css";\n',
    "vuelta.css": '@import "./ida.css";\n',
  };
  try {
    for (const [name, text] of Object.entries(files))
      await writeFile(join(directory, name), text);
    assert.equal(
      await readStylesheet(join(directory, "index.css")),
      "a { top: 0 }\nu { top: 3 }\n\nb { top: 1 }\nd { top: 4 }\n\nc { top: 2 }\n",
    );
    await assert.rejects(
      readStylesheet(join(directory, "ida.css")),
      /Importación circular .*ida\.css/,
    );
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
});

test("los selectores se leen sin sus blancos de más y las reglas pegadas no se mezclan", () => {
  const packed = parseRules(
    ".a\n    .b ,  c{color:#000}d{color:#111}c{background:#fff}",
  );
  assert.deepEqual([...packed.keys()], [".a .b", "c", "d"]);
  // Dos bloques del mismo selector se suman aunque el primero no acabe en punto y coma.
  assert.equal(color(packed, "c", "color"), "#000000");
  assert.equal(color(packed, "c", "background"), "#ffffff");
  // Una declaración sin dos puntos no es ninguna propiedad, se llame como se llame.
  const loose = parseRules("a { color: #000; colorx; backgroundx }");
  assert.equal(color(loose, "a", "color"), "#000000");
  assert.equal(paints(loose, "a", "background"), false);
});

test("una condición repetida suma sus reglas, y una regla solo de la condición vale en su tema", () => {
  const dark = "@media (prefers-color-scheme: dark)";
  const sheet = parseSheet(`
    ${dark} { a { color: #abc; } }
    b { color: #000; }
    ${dark} { i { color: #def; } }
  `);
  assert.deepEqual(
    [...present(sheet.conditional.get(dark)).keys()],
    ["a", "i"],
  );
  const themed = rulesFor(sheet, [dark]);
  assert.equal(color(themed, "a", "color"), "#aabbcc");
  assert.equal(color(themed, "i", "color"), "#ddeeff");
  assert.equal(rulesFor(sheet).has("a"), false);
});

test("un grupo de reglas lleva color si pinta un texto, un fondo o define una variable", () => {
  /** @param {string} css */
  const bears = (css) => bearsColor(parseRules(css));
  assert.equal(bears("a { color: #000; }"), true);
  assert.equal(bears("a { background: #000; }"), true);
  assert.equal(bears("a { background-color: #000; }"), true);
  assert.equal(bears("a { margin: 0; --ink: #000; }"), true);
  assert.equal(bears("a { --ink: #000 }"), true);
  assert.equal(
    bears("a { margin: 0; color: inherit; background: none; }"),
    false,
  );
  // Usar una variable no es definirla.
  assert.equal(bears("a { border-color: var(--ink); }"), false);
  assert.equal(bears(""), false);
});

test("una variable sin :root o que se referencia en círculo de dos se rechaza con su nombre", () => {
  assert.throws(
    () => color(parseRules("a { color: var(--x); }"), "a", "color"),
    /Revisa la variable --x de :root/,
  );
  const cycle = parseRules(
    ":root { --a: var(--b); --b: var(--a); } a { color: var(--a); }",
  );
  assert.throws(() => color(cycle, "a", "color"), /Variable circular --a/);
});
