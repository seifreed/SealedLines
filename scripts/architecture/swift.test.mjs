// Lectura de fuentes Swift para la medida de capas.
import assert from "node:assert/strict";
import { test } from "node:test";
import { codeOf, factsOf } from "./swift.mjs";

test("los comentarios y los literales de texto no son código", () => {
  const code = codeOf(
    [
      "// usa DeviceCamera",
      "/// `Shell` lo pinta",
      "/* un bloque /* anidado con RootView */ sigue Theme */",
      'let a = "FileSource // no es comentario"',
      'let b = #"crudo "con" CoreEngine \\(nada)"#',
      'let c = """',
      "  varias líneas con CoverView",
      '  """',
      "let d = Report()",
    ].join("\n"),
  );
  for (const hidden of [
    "DeviceCamera",
    "Shell",
    "RootView",
    "Theme",
    "FileSource",
    "CoreEngine",
    "nada",
    "CoverView",
  ])
    assert.ok(!code.includes(hidden), hidden);
  assert.match(code, /let d = Report\(\)/);
});

test("el código de una interpolación sí cuenta", () => {
  const { names } = factsOf(
    'let a = "antes \\(Theme.width(of: "\\(Inner.self)")) después"\nlet b = #"x \\#(Raw.value) y \\(NoCuenta.x)"#',
  );
  for (const used of ["Theme", "Inner", "Raw"]) assert.ok(names.includes(used));
  assert.ok(!names.includes("NoCuenta"));
  assert.ok(!names.includes("antes") && !names.includes("después"));
});

test("se leen los módulos importados, con atributos o con clase", () => {
  assert.deepEqual(
    factsOf(
      "import Foundation\n@preconcurrency import AVFoundation\n@testable import SealedLinesVerify\nimport struct SwiftUI.Color\nimport os",
    ).imports,
    ["Foundation", "AVFoundation", "SealedLinesVerify", "SwiftUI", "os"],
  );
});

test("se leen los tipos declarados, también los anidados y los alias", () => {
  const facts = factsOf(
    [
      "struct Report: Equatable {",
      "  enum Status { case verified }",
      "  final class Box<Value> {}",
      "  class func make() -> Report { Report() }",
      "  class var shared: Report { Report() }",
      "}",
      "protocol Engine: Sendable { associatedtype Answer }",
      "actor Worker {}",
      "typealias Executor = () -> Void",
      "extension Report { struct Line {} }",
    ].join("\n"),
  );
  assert.deepEqual(facts.types, [
    "Report",
    "Status",
    "Box",
    "Engine",
    "Answer",
    "Worker",
    "Executor",
    "Line",
  ]);
  assert.deepEqual(facts.members, ["verified", "make", "shared"]);
});

test("se distinguen lo global, los miembros y lo añadido por extensión", () => {
  const facts = factsOf(
    [
      "let shared = Thing()",
      "func build() -> Thing { let local = 1; return Thing() }",
      "struct Thing {",
      "  var size = 0",
      "  func grow() { var step = 1 }",
      "}",
      "extension Thing: CustomStringConvertible where Size == Int {",
      "  var description: String { text }",
      "  static func empty() -> Thing { Thing() }",
      "  func painted() -> String { let inner = 2; return text }",
      "}",
      "typealias Maker = () -> Thing",
      "extension Other {",
      "  func more() {}",
      "}",
    ].join("\n"),
  );
  assert.deepEqual(facts.globals, ["shared", "build"]);
  assert.deepEqual(facts.extended, ["description", "empty", "painted", "more"]);
  assert.deepEqual(facts.members, ["local", "size", "grow", "step", "inner"]);
});

test("un nombre tras un punto es un miembro, no un tipo nombrado", () => {
  const facts = factsOf(
    "let a = shown.attributed()\nlet b = Shown.of(x)\nswitch s { case .result: break }\nlet c = `default`",
  );
  assert.deepEqual(facts.dotted, ["attributed", "of", "result"]);
  assert.ok(facts.names.includes("Shown") && facts.names.includes("shown"));
  assert.ok(facts.names.includes("default"));
  assert.ok(!facts.names.includes("attributed"));
});

test("una fuente que acaba a medias no detiene la lectura", () => {
  assert.deepEqual(factsOf('struct A { let b = "sin cerrar').types, ["A"]);
  assert.deepEqual(factsOf("/* sin cerrar struct B {}").types, []);
  assert.deepEqual(factsOf("}} struct C {}").types, ["C"]);
  assert.deepEqual(factsOf("").names, []);
});
