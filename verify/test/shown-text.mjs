// El contrato común del texto que se enseña (`contracts/shown-text.json`), leído una sola vez
// para todas las pruebas que lo usan: núcleo, línea de órdenes y página.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

/**
 * Trozo de un texto tal como se enseña: texto corriente, o el nombre de un carácter señalado.
 * @typedef {{ text: string } | { code: string }} Segment
 */
/**
 * Caso del contrato: un texto y los trozos en que se parte.
 * @typedef {{ name: string, text: string, segments: Segment[] }} Case
 */

/** @type {{ marked: string[], unmarked: { codes: string[] }, cases: Case[] }} */
export const SHOWN_TEXT = JSON.parse(
  readFileSync(
    new URL("../../contracts/shown-text.json", import.meta.url),
    "utf8",
  ),
);
assert.ok(SHOWN_TEXT.cases.length > 0, "El contrato no trae ningún caso");

const HEXADECIMAL = 16;
const PREFIX = "U+";

/**
 * Punto de código de un nombre `U+XXXX`.
 * @param {string} name
 */
export const codePoint = (name) =>
  Number.parseInt(name.slice(PREFIX.length), HEXADECIMAL);

/**
 * Nombre `U+XXXX` de un punto de código, sin ceros de relleno: para listar, no para comparar con
 * lo que escribe el producto.
 * @param {number} point
 */
export const written = (point) =>
  `${PREFIX}${point.toString(HEXADECIMAL).toUpperCase()}`;

/**
 * Extremos de un rango `U+0000-U+0008` o de un solo código `U+061C` del contrato.
 * @param {string} range
 * @returns {[first: number, last: number]}
 */
function ends(range) {
  const [first = "", last = first] = range.split("-");
  return [codePoint(first), codePoint(last)];
}

/** Rangos de puntos de código que el contrato manda señalar. */
export const MARKED_RANGES = SHOWN_TEXT.marked.map(ends);
assert.ok(MARKED_RANGES.length > 0, "El contrato no señala ningún carácter");

/**
 * El contrato manda señalar ese punto de código.
 * @param {number} point
 */
export const isMarked = (point) =>
  MARKED_RANGES.some(([first, last]) => point >= first && point <= last);

/**
 * Texto que debe verse: cada trozo tal cual y cada carácter señalado por su código, tal cual.
 * @param {Segment[]} segments
 * @returns {string}
 */
export const expected = (segments) =>
  segments
    .map((segment) => ("code" in segment ? segment.code : segment.text))
    .join("");
