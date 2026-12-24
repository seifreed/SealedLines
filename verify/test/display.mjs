// Texto de un recibo tal como se enseña: los casos de `contracts/shown-text.json` son los mismos
// que comprueban el núcleo Rust, la página (`web/test/shown.mjs`), el escritorio y Android.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { segments, shown } from "../display.mjs";
import { report } from "../report.mjs";

/**
 * @import { ChainResult } from "../types.mjs"
 */
/** @typedef {{ text: string } | { code: string }} Segment */
/** @typedef {{ name: string, text: string, segments: Segment[] }} Case */

/** @type {{ marked: string[], unmarked: { codes: string[] }, cases: Case[] }} */
const shared = JSON.parse(
  readFileSync(
    new URL("../../contracts/shown-text.json", import.meta.url),
    "utf8",
  ),
);
assert.ok(shared.cases.length > 0, "El contrato no trae ningún caso");
const HEXADECIMAL = 16;
const RECEIPT_ID = "referencia-sintetica";

/**
 * Texto que debe verse: cada trozo tal cual y cada carácter señalado por su código, tal cual.
 * @param {Segment[]} segments
 * @returns {string}
 */
const expected = (segments) =>
  segments
    .map((segment) => ("code" in segment ? segment.code : segment.text))
    .join("");

/**
 * Caracteres que el caso señala.
 * @param {Segment[]} segments
 * @returns {string[]}
 */
const marked = (segments) =>
  segments.flatMap((segment) =>
    "code" in segment
      ? [
          String.fromCodePoint(
            Number.parseInt(segment.code.slice("U+".length), HEXADECIMAL),
          ),
        ]
      : [],
  );

/**
 * Resultado de una comprobación con una línea revelada cuyo alias y texto son el del caso.
 * @param {string} text
 * @returns {ChainResult}
 */
const revealed = (text) => ({
  format: 1,
  receipt_id: RECEIPT_ID,
  comparison: "pendiente",
  lines: [
    { kind: "private", position: 1 },
    { kind: "revealed", position: 2, alias: text, text },
  ],
});

test("display: cada caso común se enseña con el código de cada carácter señalado", () => {
  for (const { name, text, segments } of shared.cases)
    assert.equal(shown(text), expected(segments), name);
});

/**
 * Extremos de un rango `U+0000-U+0008` o de un solo código `U+061C` del contrato.
 * @param {string} written
 * @returns {[first: number, last: number]}
 */
const range = (written) => {
  const [first = "", last = first] = written.split("-");
  return [
    Number.parseInt(first.slice("U+".length), HEXADECIMAL),
    Number.parseInt(last.slice("U+".length), HEXADECIMAL),
  ];
};
const LAST_CODE_POINT = 0x10ffff;
const FIRST_SURROGATE = 0xd800;
const LAST_SURROGATE = 0xdfff;

/**
 * Puntos de código que cumplen `differs`, escritos como `U+XXXX`. Los sustitutos sueltos no son
 * caracteres y no se recorren.
 * @param {(point: number, character: string) => boolean} differs
 * @returns {string[]}
 */
const differing = (differs) => {
  const found = [];
  for (let point = 0; point <= LAST_CODE_POINT; point++) {
    if (point >= FIRST_SURROGATE && point <= LAST_SURROGATE) continue;
    const character = String.fromCodePoint(point);
    if (differs(point, character))
      found.push(`U+${point.toString(HEXADECIMAL).toUpperCase()}`);
  }
  return found;
};

test("display: cada caso común se parte en los mismos trozos que el contrato", () => {
  for (const { name, text, segments: parts } of shared.cases)
    assert.deepEqual(segments(text), parts, name);
  // Unas letras que parecen un nombre son texto; el carácter es un trozo aparte.
  assert.deepEqual(segments("U+202E\u202e"), [
    { text: "U+202E" },
    { code: "U+202E" },
  ]);
});

test("display: el conjunto señalado es exactamente el del contrato común, punto a punto", () => {
  const ranges = shared.marked.map(range);
  assert.ok(ranges.length > 0);
  assert.deepEqual(
    differing(
      (point, character) =>
        ranges.some(([first, last]) => point >= first && point <= last) !==
        (shown(character) !== character),
    ),
    [],
  );
});

test("display: todo lo que Unicode manda no pintar se señala, salvo los selectores de presentación", () => {
  // Si una versión nueva de Unicode añade un punto que no se pinta fuera de los rangos, esta
  // prueba lo dice: la lista se amplía entonces a mano en los cuatro verificadores.
  assert.deepEqual(
    differing(
      (_point, character) =>
        /\p{Default_Ignorable_Code_Point}/u.test(character) &&
        shown(character) === character,
    ),
    shared.unmarked.codes,
  );
  assert.deepEqual(shared.unmarked.codes, ["U+FE0E", "U+FE0F"]);
});

test("display: el salto de línea y el tabulador componen el texto y no se señalan", () => {
  assert.equal(shown("a\n\tb\r\u202ec"), "a\n\tbU+000DU+202Ec");
});

test("display: el informe de la línea de órdenes escribe los casos comunes con sus códigos", () => {
  for (const { name, text, segments } of shared.cases) {
    const output = report(revealed(text), true);
    for (const character of marked(segments))
      assert.ok(!output.includes(character), name);
    const summary = JSON.parse(output);
    // Lo que se analiza lleva el código, no el carácter: alias y texto, igual.
    assert.deepEqual(
      summary.lines,
      [
        { kind: "private", position: 1 },
        {
          kind: "revealed",
          position: 2,
          alias: expected(segments),
          text: expected(segments),
        },
      ],
      name,
    );
    assert.equal(summary.receipt_id, RECEIPT_ID, name);
    assert.equal(summary.format, 1, name);
  }
});

test("display: sin autorización el informe no lleva alias ni texto, ni sus códigos", () => {
  for (const { name, text } of shared.cases)
    assert.deepEqual(
      JSON.parse(report(revealed(text), false)).lines,
      [
        { kind: "private", position: 1 },
        { kind: "revealed", position: 2 },
      ],
      name,
    );
});
