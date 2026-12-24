// Texto de un recibo tal como se enseña: los casos de `contracts/shown-text.json` son los mismos
// que comprueban el núcleo Rust, el escritorio y Android.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { escapeUnsafe } from "../display.mjs";
import { safeText } from "../web/dom.mjs";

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
const ESCAPE_DIGITS = 4;

/**
 * Forma `\uXXXX` con la que Verify escribe el carácter que el núcleo nombra `U+XXXX`.
 * @param {string} code
 * @returns {string}
 */
const written = (code) =>
  `\\u${Number.parseInt(code.slice("U+".length), HEXADECIMAL)
    .toString(HEXADECIMAL)
    .padStart(ESCAPE_DIGITS, "0")}`;

/**
 * Texto que debe verse: cada trozo tal cual y cada carácter señalado por su código.
 * @param {Segment[]} segments
 * @returns {string}
 */
const expected = (segments) =>
  segments
    .map((segment) =>
      "code" in segment ? written(segment.code) : segment.text,
    )
    .join("");

test("display: la página enseña los casos comunes con el código de cada carácter señalado", () => {
  assert.ok(shared.cases.length > 0);
  for (const { name, text, segments } of shared.cases)
    assert.equal(safeText(text), expected(segments), name);
});

test("display: la salida de la línea de órdenes no deja pasar ningún carácter señalado", () => {
  for (const { name, text, segments } of shared.cases) {
    // `cli.mjs` escapa el JSON ya escrito, donde los controles C0 van escapados por JSON.
    const shown = escapeUnsafe(JSON.stringify(text));
    for (const segment of segments)
      if ("code" in segment)
        assert.ok(
          !shown.includes(
            String.fromCodePoint(
              Number.parseInt(segment.code.slice("U+".length), HEXADECIMAL),
            ),
          ),
          name,
        );
  }
});
