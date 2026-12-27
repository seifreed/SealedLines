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
  // `local`, `step` e `inner` son variables locales: no son miembros de nada.
  assert.deepEqual(facts.members, ["size", "grow"]);
});

test("lo declarado dentro de una función, de un cierre o de una propiedad calculada es local", () => {
  const facts = factsOf(
    [
      "struct Thing {",
      "  var size: Int { let half = 1; return half }",
      "  func grow() { if let painted = other { use(painted) } }",
      "  let make = { (seed: Int) in var grown = seed; return grown }",
      "  enum Kind { case small }",
      "}",
      "extension Thing {",
      "  func more() { let painted = 2 }",
      "}",
    ].join("\n"),
  );
  assert.deepEqual(facts.members, ["size", "grow", "make", "small"]);
  assert.deepEqual(facts.extended, ["more"]);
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

test("un nombre tras el nombre del módulo se nombra igual que sin él", () => {
  const text =
    "let a = App.CoreEngine()\nlet b: App.Shell.Kind? = App.make()\nlet c = Other.Thing()";
  const facts = factsOf(text, "App");
  for (const named of ["CoreEngine", "Shell", "make", "Other"])
    assert.ok(facts.names.includes(named), named);
  assert.deepEqual(facts.dotted, ["Kind", "Thing"]);
  // Sin saber el módulo, todo lo que va tras un punto es un miembro.
  assert.deepEqual(factsOf(text).dotted, [
    "CoreEngine",
    "Shell",
    "Kind",
    "make",
    "Thing",
  ]);
});

test("un literal de expresión regular no es código, y su comilla no abre un texto", () => {
  /** @type {[string, string[]][]} */
  const cases = [
    ['let a = /"/\nlet b = CoreEngine()', []],
    ['let a = text.firstMatch(of: /Theme"x/)\nlet b = CoreEngine()', ["Theme"]],
    ['let a = #/ Theme "/" /#\nlet b = CoreEngine()', ["Theme"]],
    ['let a = ##/\n  Theme "\n/##\nlet b = CoreEngine()', ["Theme"]],
    ['return /Theme\\/"/\nlet b = CoreEngine()', ["Theme"]],
    ['let a = [/Theme"/, /x/]\nlet b = CoreEngine()', ["Theme"]],
  ];
  for (const [source, hidden] of cases) {
    const { names } = factsOf(source);
    assert.ok(names.includes("CoreEngine"), source);
    for (const name of hidden) assert.ok(!names.includes(name), source);
  }
});

test("las cadenas crudas dejan visible lo que viene después de su cierre", () => {
  assert.deepEqual(
    factsOf('let a = #"x\\#""#\nstruct Visible {}').types,
    ["Visible"],
  );
});

test("los comentarios de bloque anidados no dejan escapar sus declaraciones", () => {
  assert.deepEqual(
    factsOf("/*/* inner */ struct Hidden {} */ struct Visible {}").types,
    ["Visible"],
  );
});

test("un regex al principio de la fuente no se lee como código Swift", () => {
  assert.deepEqual(factsOf("/Hidden/").names, []);
});

test("las barras escapadas no exponen el cuerpo de un regex como código", () => {
  for (const source of [
    String.raw`let value = /\/Hidden/; struct Visible {}`,
    String.raw`let value = /Hidden\//; struct Visible {}`,
  ]) {
    const facts = factsOf(source);
    assert.deepEqual(facts.types, ["Visible"], source);
    assert.deepEqual(facts.names, ["value", "Visible"], source);
  }
});

test("una barra que divide no abre un literal de expresión regular", () => {
  for (const source of [
    "let a = width / Theme.scale / 2",
    "let a = width/Theme.scale/2",
    "let a = size(of: x) /Theme.scale/ 2",
    "let a = list[0] /Theme.scale/ 2",
    "let a = 4 / Theme.scale\nlet b = 2 / other",
    "let a = x /Theme.scale",
  ])
    assert.ok(factsOf(source).names.includes("Theme"), source);
});

test("una fuente que acaba a medias no detiene la lectura", () => {
  assert.deepEqual(factsOf("let a = /sin cerrar\nstruct D {}").types, ["D"]);
  assert.deepEqual(factsOf("let a = #/sin cerrar struct E {}").names, [
    "a",
    "sin",
    "cerrar",
    "E",
  ]);
  assert.deepEqual(factsOf('struct A { let b = "sin cerrar').types, ["A"]);
  assert.deepEqual(factsOf("/* sin cerrar struct B {}").types, []);
  assert.deepEqual(factsOf("}} struct C {}").types, ["C"]);
  assert.deepEqual(factsOf("").names, []);
});

test("se leen los parámetros genéricos que declara la fuente, y una comparación no abre ninguno", () => {
  const facts = factsOf(
    [
      "struct Page<Content: View, Extra>: View {",
      "  func turn<Answer>(_ make: (Content) -> Answer) -> Result<Answer, Never> { .success(make(content)) }",
      "  init<Seed>(_ seed: Seed) {}",
      "  subscript<Key>(key: Key) -> Int { 0 }",
      "  func less(_ a: Int, _ b: Int) -> Bool { a < b }",
      "  typealias Pair<Left> = (Left, Left)",
      "}",
    ].join("\n"),
  );
  assert.deepEqual(facts.generics, [
    "Content",
    "Extra",
    "Answer",
    "Seed",
    "Key",
    "Left",
  ]);
});

test("se lee lo que se llama sin nada delante, y no lo que se llama tras un punto", () => {
  const facts = factsOf(
    "func run() { print(1); self.write(2); Swift.dump(3); let a = Thing(4); other.close() }",
    "Swift",
  );
  assert.deepEqual(facts.called, ["run", "print", "dump", "Thing"]);
});

test("se leen los nombres que la fuente da a algo suyo: lo declarado, los parámetros y los de cierres y bucles", () => {
  const facts = factsOf(
    [
      "struct Thing {",
      "  func run(_ task: () -> Void, with answer: (Int) -> Void) {",
      "    let local = { step in answer(step) }",
      "    func inner() {}",
      "    for item in [1] { local(item) }",
      "    task()",
      "  }",
      "}",
    ].join("\n"),
  );
  for (const name of [
    "run",
    "task",
    "answer",
    "local",
    "step",
    "inner",
    "item",
  ])
    assert.ok(facts.bound.includes(name), name);
  assert.ok(!facts.bound.includes("Thing"));
});
