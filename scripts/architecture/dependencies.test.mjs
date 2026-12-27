// Medidas sobre las dependencias que declara cada crate.
import assert from "node:assert/strict";
import { test } from "node:test";
import { RULES, dependencyMeasures } from "./dependencies.mjs";
import {
  changing,
  dependency,
  depending,
  failures,
  inputs,
  onlyFailure,
  packages,
} from "./fixture.mjs";

const DOMAIN_LIST = "Dependencias del dominio distintas de su lista";
const APPLICATION_LIST = "Dependencias de la aplicación distintas de su lista";
const OTHER_LISTS = "Dependencias de las demás capas distintas de su lista";
const ARROWS = "Dependencias entre crates del proyecto fuera de la tabla";

test("el área de trabajo que sigue la tabla cumple todas las medidas", () => {
  assert.deepEqual(failures(inputs()), {});
});

test("C1: una dependencia nueva del dominio incumple, se llame como se llame", () => {
  for (const name of ["rusqlite", "tokio", "un-crate-cualquiera"])
    assert.deepEqual(
      onlyFailure(
        depending("sealedlines-protocol", dependency(name)),
        DOMAIN_LIST,
      ),
      [`sealedlines-protocol -> ${name}`],
    );
});

test("C1: la aplicación no declara azar ni lectura del formato", () => {
  for (const name of ["rand", "uuid", "serde_json"])
    assert.deepEqual(
      onlyFailure(
        depending("sealedlines-app", dependency(name)),
        APPLICATION_LIST,
      ),
      [`sealedlines-app -> ${name}`],
    );
});

test("C1: las dependencias de compilación cuentan y las de desarrollo no", () => {
  assert.deepEqual(
    onlyFailure(
      depending("sealedlines-app", dependency("cc", { kind: "build" })),
      APPLICATION_LIST,
    ),
    ["sealedlines-app -> cc"],
  );
  assert.deepEqual(
    failures(
      depending("sealedlines-app", dependency("tempfile", { kind: "dev" })),
    ),
    {},
  );
});

test("C1: una lista que nombra lo que el crate ya no declara incumple", () => {
  const without = changing("sealedlines-app", (entry) => ({
    ...entry,
    dependencies: entry.dependencies.filter((d) => d.name !== "zeroize"),
  }));
  assert.deepEqual(onlyFailure(without, APPLICATION_LIST), [
    "sealedlines-app: la lista nombra zeroize y no lo declara",
  ]);
});

test("C2: presentación, adaptadores y puente móvil tienen lista; el borde no", () => {
  assert.deepEqual(
    onlyFailure(
      depending("sealedlines-desktop", dependency("serde_json")),
      OTHER_LISTS,
    ),
    ["sealedlines-desktop -> serde_json"],
  );
  assert.deepEqual(
    onlyFailure(
      depending("sealedlines-mobile", dependency("rusqlite")),
      OTHER_LISTS,
    ),
    ["sealedlines-mobile -> rusqlite"],
  );
  // El JSON lo escribe el núcleo del verificador: ni el puente ni la frontera lo tocan.
  for (const bridge of ["sealedlines-mobile", "sealedlines-ios"])
    assert.deepEqual(
      onlyFailure(depending(bridge, dependency("serde_json")), OTHER_LISTS),
      [`${bridge} -> serde_json`],
    );
  for (const edge of ["sealedlines", "sealedlines-diagnostics"])
    assert.deepEqual(failures(depending(edge, dependency("libc"))), {});
});

test("C2: una misma dependencia declarada para dos plataformas cuenta una vez", () => {
  assert.deepEqual(
    failures(depending("sealedlines-store", dependency("libc"))),
    {},
  );
  assert.deepEqual(
    onlyFailure(
      {
        ...inputs(),
        packages: packages().map((entry) =>
          entry.name === "sealedlines-store"
            ? {
                ...entry,
                dependencies: [
                  ...entry.dependencies,
                  dependency("nix"),
                  dependency("nix"),
                ],
              }
            : entry,
        ),
      },
      OTHER_LISTS,
    ),
    ["sealedlines-store -> nix"],
  );
});

test("C2: las flechas entre crates siguen la tabla", () => {
  assert.deepEqual(
    onlyFailure(
      depending("sealedlines-app", dependency("sealedlines-store")),
      ARROWS,
    ),
    ["sealedlines-app -> sealedlines-store"],
  );
  assert.deepEqual(
    onlyFailure(
      depending("sealedlines", dependency("sealedlines-protocol")),
      ARROWS,
    ),
    ["sealedlines -> sealedlines-protocol"],
  );
  // Android e iOS solo hablan con el núcleo del verificador, nunca entre sí ni con el dominio.
  for (const { from, to } of [
    { from: "sealedlines-ios", to: "sealedlines-mobile" },
    { from: "sealedlines-mobile", to: "sealedlines-ios" },
    { from: "sealedlines-ios", to: "sealedlines-protocol" },
  ])
    assert.deepEqual(onlyFailure(depending(from, dependency(to)), ARROWS), [
      `${from} -> ${to}`,
    ]);
  // Las pruebas sí pueden usar cualquier crate del proyecto.
  assert.deepEqual(
    failures(
      depending(
        "sealedlines-app",
        dependency("sealedlines-store", { kind: "dev" }),
      ),
    ),
    {},
  );
});

test("C2: un crate sin regla y una regla sin crate incumplen", () => {
  const extra = {
    ...inputs(),
    packages: [
      ...packages().filter((entry) => entry.name !== "sealedlines-mobile"),
      {
        name: "sealedlines-extra",
        directory: "crates/extra",
        dependencies: [],
        defaults: [],
        targets: [],
      },
    ],
  };
  assert.deepEqual(
    onlyFailure(extra, "Crates y reglas de dependencia que no se corresponden"),
    [
      "crate sin regla: sealedlines-extra",
      "regla sin crate: sealedlines-mobile",
    ],
  );
});

test("C2: el nombre de una lista no vale para una copia local ni de un repositorio", () => {
  const name = "Dependencias que no son de crates.io ni del área de trabajo";
  assert.deepEqual(
    onlyFailure(
      changing("sealedlines-app", (entry) => ({
        ...entry,
        dependencies: entry.dependencies.map((d) =>
          d.name === "zeroize" ? { ...d, source: null } : d,
        ),
      })),
      name,
    ),
    ["sealedlines-app -> zeroize (ruta local)"],
  );
  assert.deepEqual(
    onlyFailure(
      depending(
        "sealedlines",
        dependency("tauri-plugin", {
          kind: "dev",
          source: "git+https://example.invalid/plugin",
        }),
      ),
      name,
    ),
    ["sealedlines -> tauri-plugin (git+https://example.invalid/plugin)"],
  );
  // Llamarse como un crate del área de trabajo tampoco vale si viene de otro sitio.
  const copy = "git+https://example.invalid/protocol";
  assert.deepEqual(
    onlyFailure(
      changing("sealedlines-app", (entry) => ({
        ...entry,
        dependencies: entry.dependencies.map((d) =>
          d.name === "sealedlines-protocol" ? { ...d, source: copy } : d,
        ),
      })),
      name,
    ),
    [`sealedlines-app -> sealedlines-protocol (${copy})`],
  );
});

test("C5: testing solo se activa desde dev-dependencies y nunca por omisión", () => {
  assert.deepEqual(
    onlyFailure(
      changing("sealedlines-app", (entry) => ({
        ...entry,
        dependencies: entry.dependencies.map((d) =>
          d.name === "sealedlines-protocol"
            ? { ...d, features: ["testing"] }
            : d,
        ),
      })),
      "Característica testing activada fuera de dev-dependencies",
    ),
    ["sealedlines-app -> sealedlines-protocol activa testing"],
  );
  assert.deepEqual(
    failures(
      depending(
        "sealedlines-app",
        dependency("sealedlines-protocol", {
          kind: "dev",
          features: ["testing"],
        }),
      ),
    ),
    {},
  );
  assert.deepEqual(
    onlyFailure(
      changing("sealedlines-store", (entry) => ({
        ...entry,
        defaults: ["testing"],
      })),
      "Característica testing activada por omisión",
    ),
    ["sealedlines-store: default incluye testing"],
  );
});

test("la tabla del proyecto no deja que una capa interna nombre a una externa", () => {
  /** @param {string} name */
  const project = (name) => RULES.get(name)?.project;
  assert.deepEqual(project("sealedlines-protocol"), []);
  assert.deepEqual(project("sealedlines-app"), ["sealedlines-protocol"]);
  assert.ok(!project("sealedlines-desktop")?.includes("sealedlines-store"));
  assert.ok(!project("sealedlines")?.includes("sealedlines-protocol"));
  // Otra tabla, otras medidas: las reglas son un dato de la función.
  assert.deepEqual(
    dependencyMeasures(packages(), new Map()).find(
      (entry) =>
        entry.name === "Crates y reglas de dependencia que no se corresponden",
    )?.findings.length,
    packages().length,
  );
});
