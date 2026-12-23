import assert from "node:assert/strict";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { present } from "./testing.mjs";
import {
  color,
  contrasts,
  luminance,
  parseRules,
  readStylesheet,
} from "./accessibility.mjs";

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

test("una variable resuelta da el mismo contraste que su color literal", () => {
  const literal = parseRules(":root { color: #123; background: white; }");
  /** @type {import("./accessibility.mjs").Pair[]} */
  const pair = [[":root", ":root"]];
  assert.deepEqual(contrasts(rules, pair), contrasts(literal, pair));
});

test("se rechazan reglas, colores y variables que no se pueden resolver", () => {
  assert.throws(() => color(rules, ".nada", "color"), /Falta la regla \.nada/);
  assert.throws(
    () => color(rules, ".named", "color"),
    /Revisa el color \.named color/,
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

test("la luminancia y el umbral AA siguen la fórmula WCAG", () => {
  assert.equal(luminance("#000000"), 0);
  assert.equal(luminance("#ffffff"), 1);
  const page = parseRules("p { color: #777; background: #fff; }");
  assert.throws(
    () => contrasts(page, [["p", "p"]]),
    /p sobre p: contraste 4\.48/,
  );
  const dark = parseRules("p { color: #767676; background: #fff; }");
  assert.deepEqual(contrasts(dark, [["p", "p"]]), [
    { foreground: "p", background: "p", ratio: 4.54 },
  ]);
});
