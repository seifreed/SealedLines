import assert from "node:assert/strict";
import { test } from "node:test";
import { parseRules, parseSheet } from "./css.mjs";
import { contrasts, measureSurface, pairsOf, unpaired } from "./pairs.mjs";
import { SURFACES, across } from "./surfaces.mjs";

/** @import { Surface } from "./pairs.mjs" */

const DARK = "@media (prefers-color-scheme: dark)";
const SHEET = parseSheet(`
  :root { --bg: #fff; --fg: #111; --soft: #555; }
  ${DARK} { :root { --bg: #111; --fg: #eee; --soft: #bbb; } }
  body { color: var(--fg); background: var(--bg); }
  .hint { color: var(--soft); }
  video { background: #000; }
  @media (forced-colors: active) { a { border: 1px solid CanvasText; } }
`);

/** @type {Surface} */
const SURFACE = {
  name: "Página",
  stylesheet: "pagina.css",
  themes: [
    { name: "claro", conditions: [] },
    { name: "oscuro", conditions: [DARK] },
  ],
  contexts: [[".hint", "body"]],
  bare: [["video", "vídeo sin texto"]],
  unmeasured: [],
};

test("un selector que pinta texto y fondo se mide sin constar en ninguna lista", () => {
  const rules = parseRules(
    "p { color: #000; background: #fff; } i { color: #333; }",
  );
  assert.deepEqual(pairsOf(rules, []), [["p", "p"]]);
  assert.deepEqual(unpaired(rules, pairsOf(rules, [])), ["i (texto)"]);
  // Un par que ya sale solo no se mide dos veces por constar también en la lista.
  assert.deepEqual(
    pairsOf(rules, [
      ["p", "p"],
      ["i", "p"],
    ]),
    [
      ["p", "p"],
      ["i", "p"],
    ],
  );
});

test("la superficie se mide en cada tema, con las variables de ese tema", () => {
  assert.deepEqual(measureSurface(SHEET, SURFACE), [
    {
      surface: "Página",
      theme: "claro",
      foreground: "body",
      background: "body",
      ratio: 18.88,
    },
    {
      surface: "Página",
      theme: "claro",
      foreground: ".hint",
      background: "body",
      ratio: 7.46,
    },
    {
      surface: "Página",
      theme: "oscuro",
      foreground: "body",
      background: "body",
      ratio: 16.28,
    },
    {
      surface: "Página",
      theme: "oscuro",
      foreground: ".hint",
      background: "body",
      ratio: 9.84,
    },
  ]);
});

test("un color nuevo que nadie mide hace fallar la superficie", () => {
  assert.throws(
    () => measureSurface(SHEET, { ...SURFACE, contexts: [] }),
    /Página \(claro\): colores sin medir/,
  );
  assert.throws(
    () => measureSurface(SHEET, { ...SURFACE, bare: [] }),
    /Página \(claro\): colores sin medir/,
  );
});

test("un tema que no se mide hace fallar la superficie", () => {
  const [light] = SURFACE.themes;
  assert.ok(light);
  assert.throws(
    () => measureSurface(SHEET, { ...SURFACE, themes: [light] }),
    /Página: @media \(prefers-color-scheme: dark\) cambia colores y no se mide/,
  );
  // Declararlo sin medir exige decirlo, con su motivo; una condición sin colores no.
  assert.equal(
    measureSurface(SHEET, {
      ...SURFACE,
      themes: [light],
      unmeasured: [[DARK, "ejemplo"]],
    }).length,
    2,
  );
});

test("una descripción que ya no corresponde a la hoja hace fallar la superficie", () => {
  assert.throws(
    () =>
      measureSurface(SHEET, { ...SURFACE, bare: [["canvas", "sin texto"]] }),
    /Página: canvas ya no pinta un fondo/,
  );
  assert.throws(
    () =>
      measureSurface(SHEET, {
        ...SURFACE,
        unmeasured: [["@media print", "no se imprime"]],
      }),
    /Página: la hoja no tiene la condición @media print/,
  );
  assert.throws(
    () =>
      measureSurface(SHEET, {
        ...SURFACE,
        contexts: [...SURFACE.contexts, [".ausente", "body"]],
      }),
    /Falta la regla \.ausente/,
  );
});

test("un par por debajo de 4,5:1 falla con su razón", () => {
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

test("las superficies del producto: escritorio y página de Verify con tema oscuro", () => {
  assert.deepEqual(
    SURFACES.map((surface) => [
      surface.stylesheet,
      surface.themes.map((theme) => theme.name),
    ]),
    [
      ["ui/src/styles/index.css", ["claro"]],
      ["verify/web/style.css", ["claro", "oscuro"]],
    ],
  );
  assert.deepEqual(across(["a", "b"], ["x", "y"]), [
    ["a", "x"],
    ["a", "y"],
    ["b", "x"],
    ["b", "y"],
  ]);
});

test("un selector exento no se mide aunque pinte texto y fondo, ni en la lista ni en la superficie", () => {
  const rules = parseRules(
    "p { color: #000; background: #fff; } video { color: #000; background: #000; } u { background: #eee; }",
  );
  assert.deepEqual(pairsOf(rules, [], ["video"]), [["p", "p"]]);
  assert.deepEqual(unpaired(rules, pairsOf(rules, [], ["video"]), ["video"]), [
    "u (fondo)",
  ]);
  // En la superficie, lo mismo: sin la exención ese par no llegaría al mínimo.
  const sheet = parseSheet(
    "body { color: #000; background: #fff; } video { color: #000; background: #000; }",
  );
  assert.deepEqual(
    measureSurface(sheet, {
      ...SURFACE,
      themes: [{ name: "claro", conditions: [] }],
      contexts: [],
    }).map(({ foreground, background }) => [foreground, background]),
    [["body", "body"]],
  );
});

test("dos pares distintos no se confunden por cómo se escriben juntos sus selectores", () => {
  const rules = parseRules("p { color: #000; background: #fff; }");
  /** @type {import("./pairs.mjs").Pair[]} */
  const contexts = [
    ["ab", "c"],
    ["a", "bc"],
    ["a,b", "c"],
    ["a", "b,c"],
  ];
  assert.deepEqual(pairsOf(rules, contexts), [["p", "p"], ...contexts]);
});

test("una exención sin motivo hace fallar la superficie, sea de un selector o de una condición", () => {
  assert.throws(
    () => measureSurface(SHEET, { ...SURFACE, bare: [["video", ""]] }),
    /Página: video consta sin motivo/,
  );
  const forced = "@media (forced-colors: active)";
  assert.throws(
    () => measureSurface(SHEET, { ...SURFACE, unmeasured: [[forced, ""]] }),
    /Página: @media \(forced-colors: active\) consta sin motivo/,
  );
  assert.equal(
    measureSurface(SHEET, { ...SURFACE, unmeasured: [[forced, "sin color"]] })
      .length,
    4,
  );
});
