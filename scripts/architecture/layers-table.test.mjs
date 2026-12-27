// La tabla de capas de la aplicación de iOS, escrita otra vez: qué capas nombra cada una y qué
// módulos importa. Las demás pruebas parten de la tabla; esta la fija, y cambiarla exige cambiar
// la prueba a la vista de quien revise.
import assert from "node:assert/strict";
import { test } from "node:test";
import { swift } from "./fixture.mjs";
import {
  IOS_MODULE,
  IOS_SOURCES,
  LAYERS,
  layerMeasures,
  unusedAllowed,
} from "./layers.mjs";

const OUTSIDE = "iOS: fuentes fuera de la carpeta de una capa";
const SYSTEM = "iOS: API del sistema que no son de la capa que las usa";
const LISTED = "iOS: nombres del sistema que no están en la lista de su capa";

/**
 * @param {import("./types.mjs").Measure[]} measures
 * @param {string} name
 */
const found = (measures, name) =>
  measures.find((entry) => entry.name === name)?.findings;

test("la tabla de capas dice qué capas nombra y qué módulos importa cada una", () => {
  assert.deepEqual(
    [...LAYERS].map(([name, { uses, imports }]) => [name, uses, imports]),
    [
      ["Domain", [], ["Foundation"]],
      ["Presentation", ["Domain"], ["Foundation", "Observation", "os"]],
      [
        "Platform",
        ["Domain", "Presentation"],
        [
          "AVFoundation",
          "Foundation",
          "SealedLinesCore",
          "UIKit",
          "UniformTypeIdentifiers",
          "os",
        ],
      ],
      [
        "UI",
        ["Domain", "Presentation"],
        ["Foundation", "SwiftUI", "UIKit", "UniformTypeIdentifiers"],
      ],
      [
        "App",
        ["Domain", "Presentation", "Platform", "UI"],
        ["Foundation", "SwiftUI", "UIKit"],
      ],
    ],
  );
  assert.equal(IOS_SOURCES, "mobile/ios/SealedLinesVerify");
  assert.equal(IOS_MODULE, "SealedLinesVerify");
});

// Auditoría 15: una capa es una carpeta. Una fuente suelta no está en ninguna, se llame como se
// llame la capa.
test("una fuente suelta no está en una capa aunque una capa se llame como el archivo", () => {
  const layers = new Map([["Core.swift", { uses: [], imports: [] }]]);
  const measures = layerMeasures(
    [swift("Core.swift", "struct Loose {}")],
    layers,
  );
  assert.deepEqual(found(measures, OUTSIDE), [`${IOS_SOURCES}/Core.swift`]);
  assert.deepEqual(
    found(
      layerMeasures([swift("Core.swift/A.swift", "struct A {}")], layers),
      OUTSIDE,
    ),
    [],
  );
});

// Auditoría 15: el `*` de un permiso o de una prohibición vale por lo que empieza exactamente
// por lo escrito delante, con todas sus letras.
test("un prefijo admite o prohíbe solo lo que empieza por todas sus letras", () => {
  const layers = new Map([
    [
      "Core",
      {
        uses: [],
        imports: [],
        forbids: ["Net*", "write"],
        allows: { types: [], functions: ["core_*"], members: [] },
      },
    ],
  ]);
  const source = (/** @type {string} */ text) => [swift("Core/A.swift", text)];
  const near = source("func a(_ b: Int) { coreopen(b); core_(b) }");
  assert.deepEqual(found(layerMeasures(near, layers), LISTED), [
    `${IOS_SOURCES}/Core/A.swift: función coreopen (Core)`,
  ]);
  assert.deepEqual(
    unusedAllowed(source("func a(_ b: Int) { coreopen(b) }"), layers).filter(
      (entry) => entry.startsWith("Core: "),
    ),
    ["Core: función core_*"],
  );
  assert.deepEqual(
    found(
      layerMeasures(
        source(
          "struct A { let Ne = 1; let Neo = 2; let Net = 3; let Network = 4; let writes = 5 }",
        ),
        layers,
      ),
      SYSTEM,
    ),
    [
      `${IOS_SOURCES}/Core/A.swift: Net (Core)`,
      `${IOS_SOURCES}/Core/A.swift: Network (Core)`,
    ],
  );
});
