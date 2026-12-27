// La lectura de Swift, caso a caso y con su resultado entero: lo que queda de una fuente al
// quitarle comentarios y literales (`codeOf`), carácter a carácter, Los hechos
// que se leen de ella, en `swift-facts.test.mjs`. Cada caso fija un borde que la medida por mutación dejó vivo.
import assert from "node:assert/strict";
import { test } from "node:test";
import { codeOf } from "./swift.mjs";

/**
 * @param {[source: string, code: string][]} cases Fuente y lo que queda de ella.
 */
function strips(cases) {
  for (const [source, code] of cases)
    assert.equal(codeOf(source), code, source);
}

test("un literal de texto se quita entero, con sus almohadillas, sus comillas triples y sus escapes", () => {
  strips([
    ['a"b"c', "ac"],
    ['a"""b"c"""d', "ad"],
    ['a#"b"c"#d', "ad"],
    ['a##"b"#c"##d', "ad"],
    ['a"b\\"c"d', "ad"],
    ['a#"b\\#"c"#d', "ad"],
    ['########"a"########b', "##b"],
    ['a"sin cerrar', "a"],
    ['a"x\\', "a"],
  ]);
});

test("de una interpolación queda su código, entre espacios, y nada del texto que la rodea", () => {
  strips([
    ['a"b\\(c)d"e', "a c e"],
    ['a"\\(f(g(h)))"e', "a f(g(h)) e"],
    ['a"\\(b)\\(c)"d', "a b  c d"],
    ['a#"\\(b)\\#(c)"#d', "a c d"],
    ['a"\\("x")"b', "a  b"],
    ['a"\\(b /* c */ d)"e', "a b   d e"],
    ['a"\\(b', "a b "],
    ['a"\\(b)', "a b "],
  ]);
});

test("un comentario deja un espacio si es de bloque, se anida, y el de línea acaba en el salto", () => {
  strips([
    ["a/*b*/c", "a c"],
    ["a/*b/*c*/d*/e", "a e"],
    ["a/*b", "a "],
    ["a/*b*", "a "],
    ["a/* /* */", "a "],
    ["a//b\nc", "a\nc"],
    ["a//b", "a"],
    ["x = /*c*/ d", "x =   d"],
    ["x = //c\n d", "x = \n d"],
  ]);
});

test("un literal de expresión regular se quita, con almohadillas o entre barras de una línea", () => {
  strips([
    ['x = /a"b/ ; y', "x =   ; y"],
    ['x = #/a\n"b/# ; y', "x =   ; y"],
    ["x = ##/a/#b/## ; y", "x =   ; y"],
    ["return /a/.x", "return  .x"],
    ["f(/a/)", "f( )"],
    ["[/a/]", "[ ]"],
    ["x = /a\\/b/ ; y", "x =   ; y"],
  ]);
});

test("una barra tras un operando, ante un espacio o sin cierre en su línea no abre nada", () => {
  strips([
    ["x = a / b / c", "x = a / b / c"],
    ["x = a /b/ c", "x = a /b/ c"],
    ["x = / a/", "x = / a/"],
    ["x = /a\nb/", "x = /a\nb/"],
    ["x = /", "x = /"],
    ["x = #/a", "x = #/a"],
    ["x = #y", "x = #y"],
    ["x = b) /c/ d", "x = b) /c/ d"],
    ["x = b] /c/ d", "x = b] /c/ d"],
    ["x = b} /c/ d", "x = b} /c/ d"],
    ["x = 3 /c/ d", "x = 3 /c/ d"],
    ["x = _ /c/ d", "x = _ /c/ d"],
    ["x = /=", "x = /="],
    ["x  \t /a/", "x  \t /a/"],
    ["returns /a/ b", "returns /a/ b"],
  ]);
});

test("tras una palabra que abre una expresión, la barra abre un literal; tras otra que solo se le parece, divide", () => {
  for (const keyword of [
    "return",
    "in",
    "case",
    "try",
    "await",
    "throw",
    "if",
    "guard",
    "while",
    "where",
    "else",
    "switch",
    "is",
    "as",
  ]) {
    assert.equal(codeOf(`${keyword} /a"/ b`), `${keyword}   b`, keyword);
    // La misma palabra con una letra más es un nombre: un operando.
    assert.equal(codeOf(`${keyword}s /a/ b`), `${keyword}s /a/ b`, keyword);
  }
});
