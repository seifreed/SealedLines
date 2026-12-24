// Formas de nombrar una capa exterior que la medida de capas de iOS no veía (décima
// auditoría): con el nombre del módulo delante, tras un punto, detrás de un literal de
// expresión regular o con una variable local que se llama igual.
import assert from "node:assert/strict";
import { test } from "node:test";
import {
  application,
  failures,
  inputs,
  onlyFailure,
  swift,
} from "./fixture.mjs";
import { IOS_MODULE, IOS_SOURCES } from "./layers.mjs";

const NAMES = "iOS: nombres de una capa de la que no se puede depender";

/**
 * Entradas con una fuente más en la aplicación de iOS.
 * @param {string} file
 * @param {string} text
 */
const adding = (file, text) => ({
  ...inputs(),
  swift: [...application(), swift(file, text)],
});

test("escribir delante el nombre del módulo no esconde el nombre de una capa exterior", () => {
  assert.equal(IOS_MODULE, IOS_SOURCES.split("/").at(-1));
  const outer = swift(
    "Platform/Outer.swift",
    "func makeDevice() -> CoreEngine { CoreEngine() }",
  );
  /** @type {[string, string, string][]} */
  const cases = [
    [
      "Presentation/Bad.swift",
      `struct Bad { let engine = ${IOS_MODULE}.CoreEngine() }`,
      "CoreEngine (Platform)",
    ],
    [
      "UI/Bad.swift",
      `struct Bad { func a(_ c: Engine) -> Bool { c is ${IOS_MODULE}.CoreEngine } }`,
      "CoreEngine (Platform)",
    ],
    [
      "Domain/Bad.swift",
      `struct Bad { var root: ${IOS_MODULE} . RootView? }`,
      "RootView (UI)",
    ],
    [
      "Presentation/Bad.swift",
      `struct Bad { let made = ${IOS_MODULE}.makeDevice() }`,
      "makeDevice (Platform)",
    ],
  ];
  for (const [file, text, named] of cases)
    assert.deepEqual(
      onlyFailure(
        { ...inputs(), swift: [...application(), outer, swift(file, text)] },
        NAMES,
      ),
      [`${IOS_SOURCES}/${file}: ${named}`],
      text,
    );
  // Hacia dentro, con el módulo delante, sigue cumpliendo.
  assert.deepEqual(
    failures(
      adding(
        "Presentation/Good.swift",
        `struct Good { let report: ${IOS_MODULE}.Report }`,
      ),
    ),
    {},
  );
});

test("un tipo que una capa exterior anida por extensión delata aunque vaya tras un punto", () => {
  const given = (/** @type {string} */ file) => ({
    ...inputs(),
    swift: [
      ...application(),
      swift("UI/Painted.swift", "extension Report { struct Painted {} }"),
      swift(file, "struct Uses { var a: Report.Painted? }"),
    ],
  });
  assert.deepEqual(onlyFailure(given("Presentation/Uses.swift"), NAMES), [
    `${IOS_SOURCES}/Presentation/Uses.swift: .Painted (UI)`,
  ]);
  assert.deepEqual(failures(given("UI/Uses.swift")), {});
  assert.deepEqual(failures(given("App/Uses.swift")), {});
});

test("un literal de expresión regular con una comilla no esconde lo que viene detrás", () => {
  assert.deepEqual(
    onlyFailure(
      adding(
        "Presentation/Bad.swift",
        'struct Bad { let quote = /"/\n let engine = CoreEngine() }',
      ),
      NAMES,
    ),
    [`${IOS_SOURCES}/Presentation/Bad.swift: CoreEngine (Platform)`],
  );
});

test("una variable local con el nombre de un miembro añadido fuera por extensión no lo esconde", () => {
  const extension = swift(
    "UI/Painted.swift",
    "extension Report { func painted() -> String { code } }",
  );
  for (const [file, text] of [
    [
      "Presentation/Uses.swift",
      "struct Uses { func a(_ r: Report) -> String { let painted = 1; return r.painted() } }",
    ],
    [
      "Presentation/Uses.swift",
      "func a(_ r: Report) -> String { let painted = 1; return r.painted() }",
    ],
    [
      "Presentation/Uses.swift",
      "struct Uses { let make = { (r: Report) in var painted = 1; return r.painted() } }",
    ],
  ])
    assert.deepEqual(
      onlyFailure(
        {
          ...inputs(),
          swift: [...application(), extension, swift(file ?? "", text ?? "")],
        },
        NAMES,
      ),
      [`${IOS_SOURCES}/Presentation/Uses.swift: .painted (UI)`],
      text,
    );
  // La local puede estar en otra fuente de una capa alcanzable: tampoco excusa.
  assert.deepEqual(
    onlyFailure(
      {
        ...inputs(),
        swift: [
          ...application(),
          extension,
          swift(
            "Domain/Local.swift",
            "func read(_ other: Int?) { if let painted = other { _ = painted } }",
          ),
          swift(
            "Presentation/Uses.swift",
            "struct Uses { func a(_ r: Report) -> String { r.painted() } }",
          ),
        ],
      },
      NAMES,
    ),
    [`${IOS_SOURCES}/Presentation/Uses.swift: .painted (UI)`],
  );
});
