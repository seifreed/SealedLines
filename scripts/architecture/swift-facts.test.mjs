// Los hechos que se leen de una fuente Swift (`factsOf`), caso a caso y lista a lista. Cada caso
// fija un borde que la medida por mutación dejó vivo.
import assert from "node:assert/strict";
import { test } from "node:test";
import { factsOf } from "./swift.mjs";

test("tras import puede ir la clase de lo importado, que no declara nada", () => {
  assert.deepEqual(
    factsOf(
      "import struct Foundation.Data\nimport class A.B\nimport enum A.B\nimport protocol A.B\nimport actor A.B\nimport typealias A.B\nimport associatedtype A.B\nimport func A.b\nimport var A.b\nimport let A.b\nimport UIKit\nimport",
    ),
    {
      imports: [
        "Foundation",
        "A",
        "A",
        "A",
        "A",
        "A",
        "A",
        "A",
        "A",
        "A",
        "UIKit",
      ],
      types: [],
      globals: [],
      members: [],
      extended: [],
      names: [
        "struct",
        "Foundation",
        "class",
        "A",
        "enum",
        "A",
        "protocol",
        "A",
        "actor",
        "A",
        "typealias",
        "A",
        "associatedtype",
        "A",
        "func",
        "A",
        "var",
        "A",
        "let",
        "A",
        "UIKit",
        "import",
      ],
      dotted: ["Data", "B", "B", "B", "B", "B", "B", "b", "b", "b"],
      generics: [],
      called: [],
      bound: [],
    },
  );
});

test("una palabra clave tras un punto, sin nombre detrás o ante un número no declara nada", () => {
  assert.deepEqual(
    factsOf(
      "x.struct Foo {}\nx.typealias Bar\nx.func baz\nstruct 3\nextension 3 {}\nfunc\ntypealias\nextension\nstruct",
    ),
    {
      imports: [],
      types: ["extension"],
      globals: ["typealias"],
      members: [],
      extended: [],
      names: [
        "x",
        "Foo",
        "x",
        "Bar",
        "x",
        "baz",
        "struct",
        "extension",
        "struct",
      ],
      dotted: ["struct", "typealias", "func"],
      generics: [],
      called: [],
      bound: ["typealias"],
    },
  );
});

test("class func, class var y class let son miembros, no una clase", () => {
  assert.deepEqual(
    factsOf(
      "class func a() {}\nclass var b: Int\nclass let c = 1\nclass case d",
    ),
    {
      imports: [],
      types: [],
      globals: ["a", "b", "c"],
      members: [],
      extended: [],
      names: ["a", "b", "Int", "c", "d"],
      dotted: [],
      generics: [],
      called: ["a"],
      bound: ["a", "b", "b", "c"],
    },
  );
});

test("lo global, los miembros, lo añadido por extensión y lo local, con sus casos", () => {
  assert.deepEqual(
    factsOf(
      "struct S { func m() { let l = 1 }; var p: Int { let q = 2; return q } }\nextension S { func e() {}; case z }\nfunc g() {}\nlet h = 1\ncase k",
    ),
    {
      imports: [],
      types: ["S"],
      globals: ["g", "h"],
      members: ["m", "p"],
      extended: ["e", "z"],
      names: [
        "S",
        "m",
        "l",
        "p",
        "Int",
        "q",
        "return",
        "q",
        "S",
        "e",
        "z",
        "g",
        "h",
        "k",
      ],
      dotted: [],
      generics: [],
      called: ["m", "e", "g"],
      bound: ["m", "l", "p", "p", "q", "e", "g", "h"],
    },
  );
});

test("los casos de un enum son miembros y no nombres dados", () => {
  assert.deepEqual(factsOf("enum E { case a, b; case c(Int) }"), {
    imports: [],
    types: ["E"],
    globals: [],
    members: ["a", "c"],
    extended: [],
    names: ["E", "a", "b", "c", "Int"],
    dotted: [],
    generics: [],
    called: ["c"],
    bound: [],
  });
});

test("los genéricos de una declaración, de init y de subscript, y no los de un uso ni una comparación", () => {
  assert.deepEqual(
    factsOf(
      "func f<T: P, U>(x: T) -> U where T: Q {}\nstruct G<A> {}\ntypealias H<B> = G<B>\ninit<C>(c: C) {}\nsubscript<D>(d: D) -> D {}\nclass K<V<W>, X> {}\nlet a = b<c, d>e\nx.f<Y>()\n3 <Z> 4\nfunc<N>",
    ),
    {
      imports: [],
      types: ["G", "H", "K"],
      globals: ["f", "a"],
      members: [],
      extended: [],
      names: [
        "f",
        "T",
        "P",
        "U",
        "x",
        "T",
        "U",
        "where",
        "T",
        "Q",
        "G",
        "A",
        "H",
        "B",
        "G",
        "B",
        "init",
        "C",
        "c",
        "C",
        "subscript",
        "D",
        "d",
        "D",
        "D",
        "K",
        "V",
        "W",
        "X",
        "a",
        "b",
        "c",
        "d",
        "e",
        "x",
        "Y",
        "Z",
        "func",
        "N",
      ],
      dotted: ["f"],
      generics: ["T", "U", "A", "B", "C", "D", "V", "X"],
      called: [],
      bound: ["f", "T", "x", "T", "c", "d", "a"],
    },
  );
});

test("con el módulo de la fuente, lo nombrado tras él no es miembro, y sí lo de otro", () => {
  assert.deepEqual(
    factsOf(
      "Mod.Name.member; Other.Name; a.b(c); d(e); f: g; for h in i {}; { j in k }; x.y: z; x.y in w; Mod.call(); Mod.p: q",
      "Mod",
    ),
    {
      imports: [],
      types: [],
      globals: [],
      members: [],
      extended: [],
      names: [
        "Mod",
        "Name",
        "Other",
        "a",
        "c",
        "d",
        "e",
        "f",
        "g",
        "for",
        "h",
        "in",
        "i",
        "j",
        "in",
        "k",
        "x",
        "z",
        "x",
        "in",
        "w",
        "Mod",
        "call",
        "Mod",
        "p",
        "q",
      ],
      dotted: ["member", "Name", "b", "y", "y"],
      generics: [],
      called: ["d", "call"],
      bound: ["f", "h", "j", "p"],
    },
  );
});

test("sin módulo, todo lo que va tras un punto es miembro", () => {
  assert.deepEqual(factsOf("Mod.Name; x.y; Mod.call(); Mod.p: q"), {
    imports: [],
    types: [],
    globals: [],
    members: [],
    extended: [],
    names: ["Mod", "x", "Mod", "Mod", "q"],
    dotted: ["Name", "y", "call", "p"],
    generics: [],
    called: [],
    bound: [],
  });
});

test("un nombre entre acentos graves se lee sin ellos", () => {
  assert.deepEqual(factsOf("`class`.x; `in` y"), {
    imports: [],
    types: [],
    globals: [],
    members: [],
    extended: [],
    names: ["class", "in", "y"],
    dotted: ["x"],
    generics: [],
    called: [],
    bound: [],
  });
});

test("una llave de más al cerrar no descuadra lo que sigue", () => {
  assert.deepEqual(factsOf("a { b } c } d { struct T { var t: Int } }"), {
    imports: [],
    types: ["T"],
    globals: [],
    members: ["t"],
    extended: [],
    names: ["a", "b", "c", "d", "T", "t", "Int"],
    dotted: [],
    generics: [],
    called: [],
    bound: ["t", "t"],
  });
});

test("cada llave se cierra con lo que abrió: tipo dentro de tipo y tipo dentro de extensión", () => {
  assert.deepEqual(
    factsOf(
      "struct A { struct B { var x: Int } var y: Int } var z: Int\nextension C { struct D { var u: Int } var v: Int }",
    ),
    {
      imports: [],
      types: ["A", "B", "D"],
      globals: ["z"],
      members: ["x", "y", "u"],
      extended: ["v"],
      names: [
        "A",
        "B",
        "x",
        "Int",
        "y",
        "Int",
        "z",
        "Int",
        "C",
        "D",
        "u",
        "Int",
        "v",
        "Int",
      ],
      dotted: [],
      generics: [],
      called: [],
      bound: ["x", "x", "y", "y", "z", "z", "u", "u", "v", "v"],
    },
  );
});

test("una llave suelta tras un tipo o una extensión ya cerrados no es de ellos", () => {
  assert.deepEqual(
    factsOf("struct A {} { var w: Int }\nextension B {} { var v: Int }"),
    {
      imports: [],
      types: ["A"],
      globals: [],
      members: [],
      extended: [],
      names: ["A", "w", "Int", "B", "v", "Int"],
      dotted: [],
      generics: [],
      called: [],
      bound: ["w", "w", "v", "v"],
    },
  );
});

test("protocolos con tipos asociados y actores", () => {
  assert.deepEqual(
    factsOf(
      "protocol P { associatedtype T; func r() }\nactor Ac { var s: Int }",
    ),
    {
      imports: [],
      types: ["P", "T", "Ac"],
      globals: [],
      members: ["r", "s"],
      extended: [],
      names: ["P", "T", "r", "Ac", "s", "Int"],
      dotted: [],
      generics: [],
      called: ["r"],
      bound: ["r", "s", "s"],
    },
  );
});
