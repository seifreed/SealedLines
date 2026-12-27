// Capas de la aplicación de iOS: una infracción cada vez, y solo incumple su medida.
import assert from "node:assert/strict";
import { test } from "node:test";
import {
  application,
  failures,
  inputs,
  onlyFailure,
  swift,
} from "./fixture.mjs";
import { IOS_SOURCES, LAYERS, layerMeasures } from "./layers.mjs";

const NAMES = "iOS: nombres de una capa de la que no se puede depender";
const IMPORTS = "iOS: módulos importados fuera de la lista de su capa";
const OUTSIDE = "iOS: fuentes fuera de la carpeta de una capa";
const EMPTY = "iOS: capas sin ninguna fuente";
const TWICE = "iOS: tipos declarados con el mismo nombre en dos capas";

/**
 * Entradas con una fuente más en la aplicación de iOS.
 * @param {string} file
 * @param {string} text
 */
const adding = (file, text) => ({
  ...inputs(),
  swift: [...application(), swift(file, text)],
});

test("una aplicación con cada cosa en su capa cumple", () => {
  assert.deepEqual(failures(inputs()), {});
});

test("la tabla de capas va de dentro afuera y solo la raíz conoce adaptadores y vistas", () => {
  assert.deepEqual(
    [...LAYERS.keys()],
    ["Domain", "Presentation", "Platform", "UI", "App"],
  );
  const order = [...LAYERS.keys()];
  for (const [name, { uses }] of LAYERS) {
    assert.ok(!uses.includes(name));
    // Ninguna capa depende de una que vaya después de ella en la tabla.
    for (const used of uses)
      assert.ok(order.indexOf(used) < order.indexOf(name), `${name} → ${used}`);
  }
  assert.ok(!LAYERS.get("UI")?.uses.includes("Platform"));
  assert.ok(!LAYERS.get("Platform")?.uses.includes("UI"));
  for (const inner of ["Domain", "Presentation"]) {
    const imports = LAYERS.get(inner)?.imports ?? [];
    for (const forbidden of [
      "UIKit",
      "SwiftUI",
      "AVFoundation",
      "SealedLinesCore",
    ])
      assert.ok(!imports.includes(forbidden), `${inner}: ${forbidden}`);
  }
});

test("cada capa interior que nombra un tipo de una exterior incumple", () => {
  /** @type {[string, string, string][]} */
  const cases = [
    [
      "Domain/Bad.swift",
      "struct Bad { let engine: Engine }",
      "Engine (Presentation)",
    ],
    [
      "Domain/Bad.swift",
      "struct Bad { let engine = CoreEngine() }",
      "CoreEngine (Platform)",
    ],
    [
      "Presentation/Bad.swift",
      "struct Bad { let engine = CoreEngine() }",
      "CoreEngine (Platform)",
    ],
    [
      "Presentation/Bad.swift",
      "struct Bad { var root: RootView? }",
      "RootView (UI)",
    ],
    [
      "Presentation/Bad.swift",
      "struct Bad { let all = AppServices() }",
      "AppServices (App)",
    ],
    [
      "Platform/Bad.swift",
      "struct Bad { var root: RootView? }",
      "RootView (UI)",
    ],
    [
      "Platform/Bad.swift",
      "struct Bad { let all = AppServices() }",
      "AppServices (App)",
    ],
    [
      "UI/Bad.swift",
      "struct Bad { let engine = CoreEngine() }",
      "CoreEngine (Platform)",
    ],
    [
      "UI/Bad.swift",
      "struct Bad { let all = AppServices() }",
      "AppServices (App)",
    ],
  ];
  for (const [file, text, named] of cases)
    assert.deepEqual(
      onlyFailure(adding(file, text), NAMES),
      [`${IOS_SOURCES}/${file}: ${named}`],
      `${file}: ${text}`,
    );
});

test("nombrar hacia dentro, o desde la raíz de composición, cumple", () => {
  for (const [file, text] of [
    ["Presentation/Good.swift", "struct Good { let report: Report }"],
    ["Platform/Good.swift", "struct Good: Engine { let report: Report }"],
    ["UI/Good.swift", "struct Good { let engine: Engine; let report: Report }"],
    [
      "App/Good.swift",
      "struct Good { let a = CoreEngine(); var b: RootView? }",
    ],
  ])
    assert.deepEqual(failures(adding(file ?? "", text ?? "")), {}, file);
});

test("un nombre de otra capa en un comentario o en un texto no es nombrarlo", () => {
  assert.deepEqual(
    failures(
      adding(
        "Presentation/Good.swift",
        '/// Lo implementa `CoreEngine`; lo pinta RootView.\nstruct Good { let note = "CoreEngine" /* AppServices */ }',
      ),
    ),
    {},
  );
});

test("un tipo exterior nombrado dentro de una interpolación incumple", () => {
  assert.deepEqual(
    onlyFailure(
      adding("Domain/Bad.swift", 'struct Bad { let a = "x \\(CoreEngine())" }'),
      NAMES,
    ),
    [`${IOS_SOURCES}/Domain/Bad.swift: CoreEngine (Platform)`],
  );
});

test("un tipo anidado, un alias y una función global de una capa exterior también delatan", () => {
  const outer = swift(
    "Platform/Outer.swift",
    "struct Device { enum Lens {} }\ntypealias Maker = () -> Device\nfunc makeDevice() -> Device { Device() }\nlet sharedDevice = Device()",
  );
  for (const [text, named] of [
    ["struct Bad { var a: Lens? }", "Lens"],
    ["struct Bad { var a: Maker? }", "Maker"],
    ["struct Bad { let a = makeDevice() }", "makeDevice"],
    ["struct Bad { let a = sharedDevice }", "sharedDevice"],
  ])
    assert.deepEqual(
      onlyFailure(
        {
          ...inputs(),
          swift: [
            ...application(),
            outer,
            swift("Presentation/Bad.swift", text ?? ""),
          ],
        },
        NAMES,
      ),
      [`${IOS_SOURCES}/Presentation/Bad.swift: ${named} (Platform)`],
    );
});

test("usar un miembro que una capa exterior añade por extensión incumple", () => {
  const extension = swift(
    "UI/Painted.swift",
    "extension Report { func attributed() -> String { code } }",
  );
  const given = (/** @type {string} */ file) => ({
    ...inputs(),
    swift: [
      ...application(),
      extension,
      swift(
        file,
        "struct Uses { func a(_ r: Report) -> String { r.attributed() } }",
      ),
    ],
  });
  assert.deepEqual(onlyFailure(given("Presentation/Uses.swift"), NAMES), [
    `${IOS_SOURCES}/Presentation/Uses.swift: .attributed (UI)`,
  ]);
  assert.deepEqual(onlyFailure(given("Platform/Uses.swift"), NAMES), [
    `${IOS_SOURCES}/Platform/Uses.swift: .attributed (UI)`,
  ]);
  assert.deepEqual(failures(given("UI/Uses.swift")), {});
  assert.deepEqual(failures(given("App/Uses.swift")), {});
});

test("un nombre que declaran dos capas exteriores las nombra a las dos, en orden", () => {
  assert.deepEqual(
    onlyFailure(
      {
        ...inputs(),
        swift: [
          ...application(),
          swift("UI/Shared.swift", "func shared() -> Int { 1 }"),
          swift("Platform/Shared.swift", "func shared() -> Int { 2 }"),
          swift("Presentation/Bad.swift", "struct Bad { let a = shared() }"),
        ],
      },
      NAMES,
    ),
    [`${IOS_SOURCES}/Presentation/Bad.swift: shared (Platform, UI)`],
  );
});

test("un miembro que una capa alcanzable añade por extensión excusa al del mismo nombre de fuera", () => {
  assert.deepEqual(
    failures({
      ...inputs(),
      swift: [
        ...application(),
        swift(
          "UI/Painted.swift",
          "extension Report { func painted() -> String { code } }",
        ),
        swift(
          "Domain/Note.swift",
          "struct Note {}\nextension Note { func painted() -> String { String() } }",
        ),
        swift(
          "Presentation/Uses.swift",
          "struct Uses { func a(_ note: Note) -> String { note.painted() } }",
        ),
      ],
    }),
    {},
  );
});

test("un miembro propio con el nombre de uno añadido fuera por extensión no incumple", () => {
  assert.deepEqual(
    failures({
      ...inputs(),
      swift: [
        ...application(),
        swift(
          "UI/Painted.swift",
          "extension Report { var text: String { code } }",
        ),
        swift(
          "Presentation/Own.swift",
          "struct Own { let text: String\n func a() -> String { self.text } }",
        ),
      ],
    }),
    {},
  );
});

test("importar un módulo que no es de la capa incumple", () => {
  /** @type {[string, string][]} */
  const cases = [
    ["Domain", "UIKit"],
    ["Domain", "Observation"],
    ["Presentation", "UIKit"],
    ["Presentation", "SwiftUI"],
    ["Presentation", "AVFoundation"],
    ["Presentation", "SealedLinesCore"],
    ["Platform", "SwiftUI"],
    ["UI", "AVFoundation"],
    ["UI", "SealedLinesCore"],
    ["App", "AVFoundation"],
    ["App", "SealedLinesCore"],
    ["App", "Network"],
  ];
  for (const [layer, module] of cases)
    assert.deepEqual(
      onlyFailure(
        adding(
          `${layer}/Bad.swift`,
          `@preconcurrency import ${module}\nstruct Bad {}`,
        ),
        IMPORTS,
      ),
      [`${IOS_SOURCES}/${layer}/Bad.swift: import ${module}`],
    );
});

test("una fuente suelta o en una carpeta que no es una capa incumple", () => {
  assert.deepEqual(
    onlyFailure(adding("Loose.swift", "struct Loose {}"), OUTSIDE),
    [`${IOS_SOURCES}/Loose.swift`],
  );
  assert.deepEqual(
    onlyFailure(adding("Helpers/Util.swift", "struct Util {}"), OUTSIDE),
    [`${IOS_SOURCES}/Helpers/Util.swift`],
  );
});

test("una capa sin fuentes incumple: la medida no puede quedarse sin nada que medir", () => {
  assert.deepEqual(
    onlyFailure(
      {
        ...inputs(),
        swift: [
          ...application().filter(({ path }) => !/\/(UI|App)\//.test(path)),
          // Sin vistas, la raíz de composición no tiene ninguna que nombrar.
          swift("App/AppServices.swift", "final class AppServices {}"),
        ],
      },
      EMPTY,
    ),
    ["UI"],
  );
  assert.deepEqual(
    layerMeasures([]).find(({ name }) => name === EMPTY)?.findings,
    [...LAYERS.keys()],
  );
});

test("el mismo nombre de tipo en dos capas incumple: escondería a cuál se nombra", () => {
  assert.deepEqual(
    onlyFailure(adding("UI/Status.swift", "struct Report {}"), TWICE),
    ["Report (Domain, UI)"],
  );
  // En la misma capa, dos tipos anidados pueden llamarse igual.
  assert.deepEqual(
    failures(
      adding(
        "Domain/More.swift",
        "struct A { enum Status {} }\nstruct B { enum Status {} }",
      ),
    ),
    {},
  );
});

test("la medida acepta otra tabla de capas", () => {
  const layers = new Map([
    ["Core", { uses: [], imports: [] }],
    ["Shell", { uses: ["Core"], imports: ["Foundation"] }],
  ]);
  const measures = layerMeasures(
    [
      swift("Core/A.swift", "struct A { var b: B? }"),
      swift("Shell/B.swift", "import Foundation\nstruct B { let a: A }"),
    ],
    layers,
  );
  assert.deepEqual(
    measures.flatMap(({ findings }) => findings),
    [`${IOS_SOURCES}/Core/A.swift: B (Shell)`],
  );
});
