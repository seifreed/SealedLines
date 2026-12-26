// La página enseña el texto de un recibo como los demás verificadores: los casos de
// `contracts/shown-text.json` son los mismos que comprueban el núcleo Rust, el escritorio y Android.
import assert from "node:assert/strict";
import test from "node:test";
import { MARKED_CODE, builder, shownParts } from "../dom.mjs";
import { SHOWN_TEXT as shared, expected } from "../../test/shown-text.mjs";
import { openWithoutScript } from "./page.mjs";

/** @import { Segment } from "../../test/shown-text.mjs" */

/**
 * Pinta un texto en un párrafo de un documento vacío y lee lo que quedó en él: los textos
 * sueltos como trozos de texto y cada elemento con la clase del carácter señalado como código.
 * @param {string} text
 */
function painted(text) {
  const window = openWithoutScript("<!doctype html><title>vacía</title>");
  try {
    const make = builder(window.document);
    const paragraph = make("p", "message", "", shownParts(make, text));
    /** @type {Segment[]} */
    const segments = [];
    const marks = [];
    for (const node of paragraph.childNodes) {
      if (!(node instanceof window.HTMLElement)) {
        assert.equal(node.nodeType, window.Node.TEXT_NODE);
        segments.push({ text: node.textContent ?? "" });
        continue;
      }
      assert.equal(node.className, MARKED_CODE);
      marks.push({ tag: node.localName, dir: node.dir });
      segments.push({ code: node.textContent });
    }
    return { segments, marks, read: paragraph.textContent };
  } finally {
    window.close();
  }
}

test("vista: la página pinta los casos comunes con cada carácter señalado en su propio elemento", () => {
  for (const { name, text, segments } of shared.cases) {
    const seen = painted(text);
    assert.deepEqual(seen.segments, segments, name);
    // Lo que se lee o se copia es lo mismo que escribe la línea de órdenes.
    assert.equal(seen.read, expected(segments), name);
    // Aislado de la dirección del texto que lo rodea, y él mismo de izquierda a derecha.
    for (const mark of seen.marks)
      assert.deepEqual(mark, { tag: "bdi", dir: "ltr" }, name);
  }
});

test("vista: unas letras que parecen un código no se pintan como un carácter señalado", () => {
  const literal = painted("ver U+202E aquí");
  const character = painted("ver \u202e aquí");
  // Los dos se leen igual; solo el segundo lleva el elemento que lo distingue.
  assert.equal(literal.read, character.read);
  assert.deepEqual(literal.segments, [{ text: "ver U+202E aquí" }]);
  assert.deepEqual(character.segments, [
    { text: "ver " },
    { code: "U+202E" },
    { text: " aquí" },
  ]);
});
