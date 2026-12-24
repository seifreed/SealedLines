// Texto de un recibo tal como se enseña: los casos de `contracts/shown-text.json` son los mismos
// que comprueban el núcleo Rust, la página (`web/test/shown.mjs`), el escritorio y Android.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { shown } from "../display.mjs";
import { report } from "../report.mjs";

/**
 * @import { ChainResult } from "../types.mjs"
 */
/** @typedef {{ text: string } | { code: string }} Segment */
/** @typedef {{ name: string, text: string, segments: Segment[] }} Case */

/** @type {{ cases: Case[] }} */
const shared = JSON.parse(
  readFileSync(
    new URL("../../contracts/shown-text.json", import.meta.url),
    "utf8",
  ),
);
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
  assert.ok(shared.cases.length > 0);
  for (const { name, text, segments } of shared.cases)
    assert.equal(shown(text), expected(segments), name);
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
