// Lo que cada capa de la aplicación de iOS puede nombrar del sistema: solo lo que está en su
// lista. Lo demás queda vetado sin que nadie tenga que haber pensado en prohibirlo.
import assert from "node:assert/strict";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { readSwiftSources } from "./disk.mjs";
import { application, failures, inputs, swift } from "./fixture.mjs";
import {
  IOS_SOURCES,
  LAYERS,
  layerMeasures,
  unusedAllowed,
} from "./layers.mjs";

const LISTED = "iOS: nombres del sistema que no están en la lista de su capa";
const ROOT = fileURLToPath(new URL("../..", import.meta.url));

/**
 * Hallazgos de la medida al añadir una fuente a la aplicación.
 * @param {string} file
 * @param {string} text
 * @returns {string[]}
 */
const listed = (file, text) =>
  failures({ ...inputs(), swift: [...application(), swift(file, text)] })[
    LISTED
  ] ?? [];

test("un tipo del sistema que no está en la lista de la capa incumple, se use como se use", () => {
  /** @type {[string, string][]} */
  const uses = [
    ["let a = CLLocationManager()", "CLLocationManager"],
    ["let a: PHPhotoLibrary? = nil", "PHPhotoLibrary"],
    ["let a = Foundation.HTTPCookieStorage.shared", "HTTPCookieStorage"],
    ["let a = text is NSItemProviderWriting", "NSItemProviderWriting"],
    ["@Published var kept = 1", "Published"],
    ["let a = UIDevice.BatteryState.full", "BatteryState"],
  ];
  for (const layer of LAYERS.keys())
    for (const [code, named] of uses)
      assert.ok(
        listed(
          `${layer}/Bad.swift`,
          `struct Bad { func bad(_ text: Any) { ${code} } }`,
        ).includes(
          `${IOS_SOURCES}/${layer}/Bad.swift: tipo ${named} (${layer})`,
        ),
        `${layer}: ${code}`,
      );
});

test("un tipo anidado del sistema, tras un punto, es un tipo y no además un miembro", () => {
  assert.deepEqual(
    listed("Domain/Bad.swift", "func bad() { _ = UIDevice.BatteryState.full }"),
    [
      `${IOS_SOURCES}/Domain/Bad.swift: tipo BatteryState (Domain)`,
      `${IOS_SOURCES}/Domain/Bad.swift: tipo UIDevice (Domain)`,
      `${IOS_SOURCES}/Domain/Bad.swift: miembro full (Domain)`,
    ],
  );
});

test("una función de C que empieza por mayúscula cuenta como un tipo: tampoco pasa", () => {
  for (const layer of LAYERS.keys())
    assert.deepEqual(
      listed(
        `${layer}/Bad.swift`,
        "func bad(_ query: Query) { _ = SecItemCopyMatching(query, nil) }",
      ).filter((finding) => !finding.includes("Query")),
      [
        `${IOS_SOURCES}/${layer}/Bad.swift: tipo SecItemCopyMatching (${layer})`,
      ],
    );
});

test("una función suelta que no está en la lista de la capa incumple", () => {
  for (const layer of LAYERS.keys())
    for (const name of ["syslog", "vprintf", "system", "malloc"])
      assert.deepEqual(
        listed(`${layer}/Bad.swift`, `func bad(_ a: Int) { ${name}(a) }`),
        [`${IOS_SOURCES}/${layer}/Bad.swift: función ${name} (${layer})`],
        `${layer}: ${name}`,
      );
});

test("un miembro del sistema que no está en la lista de la capa incumple", () => {
  /** @type {[string, string][]} */
  const uses = [
    ["let a = text.lines", "lines"],
    [
      "let a = report.code.data(using: .utf8)?.base64EncodedString()",
      "base64EncodedString",
    ],
    ["shown.onOpenURL { _ in }", "onOpenURL"],
    ["shown.exportsItemProviders([]) { [] }", "exportsItemProviders"],
    ["shown.pasteDestination(for: String.self) { _ in }", "pasteDestination"],
  ];
  for (const layer of LAYERS.keys())
    for (const [code, named] of uses)
      assert.ok(
        listed(
          `${layer}/Bad.swift`,
          `struct Bad { func bad(_ text: String, _ report: Report, _ shown: Shown) { ${code} } }\nstruct Shown {}`,
        ).includes(
          `${IOS_SOURCES}/${layer}/Bad.swift: miembro ${named} (${layer})`,
        ),
        `${layer}: ${code}`,
      );
});

test("lo que la propia aplicación declara no es del sistema, lo declare la capa que lo declare", () => {
  for (const layer of LAYERS.keys())
    assert.deepEqual(
      listed(
        `${layer}/Good.swift`,
        [
          "struct Good<Value: Equatable, Other> {",
          "  let kept: Value",
          "  func made(_ build: (Value) -> Other, _ report: Report) -> Other {",
          "    let answer = { (value: Value) in build(value) }",
          "    func local(_ value: Value) -> Other { answer(value) }",
          "    _ = report.code.count",
          "    return own(local(kept))",
          "  }",
          "  func own(_ other: Other) -> Other { other }",
          "  init<Seed>(_ seed: Seed, _ turn: (Seed) -> Value) { kept = turn(seed) }",
          "}",
        ].join("\n"),
      ),
      [],
      layer,
    );
});

test("el nombre de un parámetro genérico solo vale en la fuente que lo declara", () => {
  assert.deepEqual(
    listed(
      "Domain/Bad.swift",
      "struct Good<Wanted> { let kept: Wanted }\nstruct Bad { let other: Missing? = nil }",
    ),
    [`${IOS_SOURCES}/Domain/Bad.swift: tipo Missing (Domain)`],
  );
});

test("una palabra del lenguaje seguida de un paréntesis no es una llamada", () => {
  assert.deepEqual(
    listed(
      "Presentation/Good.swift",
      [
        "struct Good {",
        "  private(set) var kept = 1",
        "  func read() throws(Failure) -> Int { for (a, b) in pairs { if (a) { return b } }; return kept }",
        "  let pairs: [(Bool, Int)] = []",
        "}",
        "struct Failure: Error {}",
      ].join("\n"),
    ),
    [],
  );
});

test("la lista de un adaptador no vale para las vistas, ni la de las vistas para el dominio", () => {
  assert.deepEqual(
    listed(
      "UI/Bad.swift",
      "import UIKit\nfunc bad() { _ = FileManager.default; _ = UserDefaults.standard }",
    ),
    [
      `${IOS_SOURCES}/UI/Bad.swift: tipo FileManager (UI)`,
      `${IOS_SOURCES}/UI/Bad.swift: tipo UserDefaults (UI)`,
      `${IOS_SOURCES}/UI/Bad.swift: miembro default (UI)`,
      `${IOS_SOURCES}/UI/Bad.swift: miembro standard (UI)`,
    ],
  );
  assert.deepEqual(
    listed(
      "Domain/Bad.swift",
      'import Foundation\nfunc bad() { _ = Text("a").padding(4) }',
    ),
    [
      `${IOS_SOURCES}/Domain/Bad.swift: tipo Text (Domain)`,
      `${IOS_SOURCES}/Domain/Bad.swift: miembro padding (Domain)`,
    ],
  );
});

test("un nombre del sistema en un comentario o en un texto no incumple", () => {
  assert.deepEqual(
    listed(
      "Domain/Good.swift",
      '/// No usa `CLLocationManager` ni syslog(1).\nstruct Good { let note = "PHPhotoLibrary.shared.lines" }',
    ),
    [],
  );
});

test("una capa sin lista no se mide", () => {
  const layers = new Map(
    [...LAYERS].map(([name, { uses, imports }]) => [name, { uses, imports }]),
  );
  const sources = [
    ...application(),
    swift("Domain/Bad.swift", "let a = CLLocationManager()"),
  ];
  const found = (/** @type {typeof LAYERS} */ table) =>
    layerMeasures(sources, table).find(({ name }) => name === LISTED)?.findings;
  assert.deepEqual(found(layers), []);
  assert.deepEqual(found(LAYERS), [
    `${IOS_SOURCES}/Domain/Bad.swift: tipo CLLocationManager (Domain)`,
  ]);
});

test("las listas no guardan permisos que ninguna fuente de la aplicación usa", async () => {
  const sources = await readSwiftSources(ROOT);
  assert.ok(sources.length > 0, "no se han leído las fuentes de la aplicación");
  assert.deepEqual(unusedAllowed(sources), []);
});

// Cada permiso de las listas lo usa alguna fuente (prueba anterior) y ninguna fuente usa lo que
// no está: quitar un nombre de una lista, o un módulo de los que una capa importa, incumple aquí.
test("las fuentes de verdad de la aplicación cumplen todas las medidas de capas", async () => {
  const sources = await readSwiftSources(ROOT);
  assert.deepEqual(
    layerMeasures(sources).flatMap(({ name, findings }) =>
      findings.map((finding) => `${name}: ${finding}`),
    ),
    [],
  );
});

test("cada lista de permisos va en orden alfabético y sin repetir", () => {
  for (const [layer, { allows }] of LAYERS)
    for (const [kind, names] of Object.entries(allows ?? {}))
      assert.deepEqual(names, [...new Set(names)].sort(), `${layer}: ${kind}`);
});

// Decimotercera auditoría, menor 4. `Report.lines` hacía de `lines` un nombre de la aplicación,
// y con él leer una dirección línea a línea desde cualquier capa pasaba la medida de verdad.
test("con las fuentes de verdad, leer una dirección línea a línea incumple en todas las capas", async () => {
  const sources = await readSwiftSources(ROOT);
  for (const layer of LAYERS.keys()) {
    const probe = swift(
      `${layer}/Probe.swift`,
      "func probe(_ address: URL) async throws { for try await line in address.lines { _ = line } }",
    );
    const found =
      layerMeasures([...sources, probe]).find(({ name }) => name === LISTED)
        ?.findings ?? [];
    assert.ok(
      found.includes(
        `${IOS_SOURCES}/${layer}/Probe.swift: miembro lines (${layer})`,
      ),
      `${layer}: ${found.join(", ")}`,
    );
  }
});

test("un permiso que nadie usa se delata, también el de un prefijo", () => {
  const layers = new Map([
    [
      "Domain",
      {
        uses: [],
        imports: [],
        allows: {
          types: ["Data", "Unused"],
          functions: ["core_*", "other_*"],
          members: ["count", "idle"],
        },
      },
    ],
  ]);
  const found = unusedAllowed(
    [
      swift(
        "Domain/Report.swift",
        "func read(_ data: Data) -> Int { core_open(data); return data.count }",
      ),
    ],
    layers,
  );
  assert.deepEqual(
    found.filter((entry) => !entry.startsWith("común: ")),
    ["Domain: tipo Unused", "Domain: función other_*", "Domain: miembro idle"],
  );
});
