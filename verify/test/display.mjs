// Texto de un recibo tal como se enseña: los casos de `contracts/shown-text.json` son los mismos
// que comprueban el núcleo Rust, la página (`web/test/shown.mjs`), el escritorio y Android.
import assert from "node:assert/strict";
import test from "node:test";
import { segments, shown } from "../display.mjs";
import { report } from "../report.mjs";
import {
  SHOWN_TEXT as shared,
  codePoint,
  expected,
  isMarked,
  written,
} from "./shown-text.mjs";

/**
 * @import { ChainResult } from "../types.mjs"
 * @import { Segment } from "./shown-text.mjs"
 */

const RECEIPT_ID = "referencia-sintetica";

/**
 * Caracteres que el caso señala.
 * @param {Segment[]} segments
 * @returns {string[]}
 */
const marked = (segments) =>
  segments.flatMap((segment) =>
    "code" in segment ? [String.fromCodePoint(codePoint(segment.code))] : [],
  );

/**
 * Resultado de una comprobación con una línea revelada cuyo alias y texto son el del caso.
 * @param {string} text
 * @returns {ChainResult}
 */
const revealed = (text) => ({
  format: 1,
  receipt_id: RECEIPT_ID,
  comparison: "pending",
  lines: [
    { kind: "private", position: 1 },
    { kind: "revealed", position: 2, alias: text, text },
  ],
});

test("display: cada caso común se enseña con el código de cada carácter señalado", () => {
  for (const { name, text, segments } of shared.cases)
    assert.equal(shown(text), expected(segments), name);
});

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
    if (differs(point, character)) found.push(written(point));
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

const POINTS_NAMED = 20;

/**
 * Los puntos encontrados son los esperados. Primero se compara cuántos son, y el mensaje nombra
 * solo los primeros: ante una regresión amplia difieren cientos de miles, y componer la
 * diferencia de dos listas así no termina en horas. La prueba debe fallar, no quedarse colgada.
 * @param {string[]} found
 * @param {readonly string[]} wanted
 */
function assertPoints(found, wanted) {
  assert.equal(
    found.length,
    wanted.length,
    `se esperaban ${wanted.length} puntos y son ${found.length}; los primeros: ${found.slice(0, POINTS_NAMED).join(" ")}`,
  );
  assert.deepEqual(found, wanted);
}

test("display: el conjunto señalado es exactamente el del contrato común, punto a punto", () => {
  assertPoints(
    differing(
      (point, character) =>
        isMarked(point) !== (shown(character) !== character),
    ),
    [],
  );
});

test("display: todo lo que Unicode manda no pintar se señala, salvo los selectores de presentación", () => {
  // Si una versión nueva de Unicode añade un punto que no se pinta fuera de los rangos, esta
  // prueba lo dice: la lista se amplía entonces a mano en los cuatro verificadores.
  assertPoints(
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

test("display: el informe lleva la herramienta, el alcance y el cotejo, escrito con dos espacios de sangría", () => {
  const output = report(revealed("Hola"), false);
  const summary = JSON.parse(output);
  assert.deepEqual(Object.keys(summary), [
    "herramienta",
    "format",
    "receipt_id",
    "comparison",
    "lines",
    "alcance",
  ]);
  assert.equal(summary.herramienta, "SealedLines Verify");
  assert.equal(
    summary.alcance,
    "Coherencia con el tramo firmado. No acredita autoría, identidad humana, origen ni chat completo. El par petición/respuesta se audita sin importarlo como estado local del visor.",
  );
  assert.equal(summary.comparison, "pendiente");
  assert.equal(output, JSON.stringify(summary, null, 2));
  // En el formato 2, además, el aviso de relleno; con la referencia cotejada, lo dice.
  const padded = JSON.parse(
    report({ ...revealed("Hola"), format: 2, comparison: "matched" }, false),
  );
  assert.equal(
    padded.relleno,
    "Formato 2: el número de posiciones es un cubo fijo y una posición privada puede ser relleno sin mensaje. No indica cuántos mensajes tiene el tramo.",
  );
  assert.equal(padded.comparison, "identificador coincidente");
  assert.deepEqual(Object.keys(padded).slice(-2), ["alcance", "relleno"]);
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
