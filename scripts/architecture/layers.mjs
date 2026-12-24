// Capas de la aplicación de iOS (`mobile/ios/SealedLinesVerify`, decisión 0040). Toda la
// aplicación es un solo módulo de Swift, así que el compilador no impide que una capa use otra:
// lo impide esta medida. No vigila nombres escritos a mano: los nombres de cada capa salen de lo
// que sus propias fuentes declaran, y renombrar algo no la esquiva.
//
// - Cada fuente está en la carpeta de una capa.
// - Cada capa solo importa los módulos de su lista.
// - Ninguna fuente nombra un tipo, una función o una variable global que declare una capa de la
//   que la suya no puede depender, ni usa un miembro que una de esas capas añada por extensión.
// - Ningún tipo se declara con el mismo nombre en dos capas: la medida anterior no sabría de
//   cuál se habla.
import { measure } from "./report.mjs";
import { factsOf } from "./swift.mjs";

/** @import { Measure, SwiftFacts, SwiftSource } from "./types.mjs" */

export const IOS_SOURCES = "mobile/ios/SealedLinesVerify";

/**
 * Regla de una capa.
 * @typedef {object} Layer
 * @property {string[]} uses Capas que puede nombrar, además de sí misma.
 * @property {string[]} imports Módulos que puede importar.
 */

/**
 * De dentro afuera. El dominio es lo que dice el núcleo, ya leído; la presentación es el estado,
 * sus transiciones y los puertos por los que habla con el dispositivo; los adaptadores de
 * plataforma y las vistas implementan o pintan eso sin conocerse entre sí; la raíz de
 * composición es la única que los conoce a todos.
 * @type {ReadonlyMap<string, Layer>}
 */
export const LAYERS = new Map([
  ["Domain", { uses: [], imports: ["Foundation"] }],
  [
    "Presentation",
    { uses: ["Domain"], imports: ["Foundation", "Observation", "os"] },
  ],
  [
    "Platform",
    {
      uses: ["Domain", "Presentation"],
      imports: ["AVFoundation", "Foundation", "SealedLinesCore", "UIKit", "os"],
    },
  ],
  [
    "UI",
    {
      uses: ["Domain", "Presentation"],
      imports: ["Foundation", "SwiftUI", "UIKit", "UniformTypeIdentifiers"],
    },
  ],
  [
    "App",
    {
      uses: ["Domain", "Presentation", "Platform", "UI"],
      imports: ["Foundation", "SwiftUI", "UIKit"],
    },
  ],
]);

/**
 * Fuente con su capa y lo leído de ella.
 * @typedef {object} Read
 * @property {string} path
 * @property {string} layer
 * @property {SwiftFacts} facts
 */

/**
 * @param {string} path Ruta relativa a la raíz del repositorio.
 * @returns {string} Carpeta de primer nivel bajo las fuentes de la aplicación, o vacío.
 */
function layerOf(path) {
  const inside = path.slice(IOS_SOURCES.length + 1).split("/");
  return inside.length > 1 ? (inside[0] ?? "") : "";
}

/**
 * @param {Read[]} sources
 * @param {(facts: SwiftFacts) => string[]} pick
 * @returns {Map<string, Set<string>>} Capas que declaran cada nombre.
 */
function owners(sources, pick) {
  /** @type {Map<string, Set<string>>} */
  const found = new Map();
  for (const { layer, facts } of sources)
    for (const name of pick(facts)) {
      const layers = found.get(name) ?? new Set();
      found.set(name, layers.add(layer));
    }
  return found;
}

/**
 * Nombres que una fuente usa y que solo declaran capas de las que la suya no puede depender.
 * @param {string[]} used
 * @param {Map<string, Set<string>>} declared
 * @param {string[]} reachable La capa de la fuente y las que puede nombrar.
 * @returns {Map<string, string>} Cada nombre con la capa que lo declara.
 */
function foreign(used, declared, reachable) {
  /** @type {Map<string, string>} */
  const found = new Map();
  for (const name of used) {
    const layers = declared.get(name);
    if (layers && !reachable.some((layer) => layers.has(layer)))
      found.set(name, [...layers].sort().join(", "));
  }
  return found;
}

/**
 * @param {Read[]} sources
 * @param {ReadonlyMap<string, Layer>} layers
 * @returns {string[]}
 */
function outerNames(sources, layers) {
  const symbols = owners(sources, (facts) => [
    ...facts.types,
    ...facts.globals,
  ]);
  const extended = owners(sources, (facts) => facts.extended);
  // Un miembro añadido por extensión solo delata a su capa si ninguna capa alcanzable declara
  // un miembro con ese nombre.
  const members = owners(sources, (facts) => [
    ...facts.members,
    ...facts.extended,
  ]);
  return sources.flatMap(({ path, layer, facts }) => {
    const reachable = [layer, ...(layers.get(layer)?.uses ?? [])];
    const names = foreign(facts.names, symbols, reachable);
    const dotted = foreign(
      facts.dotted.filter(
        (name) => !reachable.some((own) => members.get(name)?.has(own)),
      ),
      extended,
      reachable,
    );
    return [
      ...[...names].map(([name, owner]) => `${path}: ${name} (${owner})`),
      ...[...dotted].map(([name, owner]) => `${path}: .${name} (${owner})`),
    ].sort();
  });
}

/**
 * @param {SwiftSource[]} swift Fuentes de la aplicación de iOS, con rutas relativas a la raíz.
 * @param {ReadonlyMap<string, Layer>} [layers] Tabla de capas; por omisión, la del proyecto.
 * @returns {Measure[]}
 */
export function layerMeasures(swift, layers = LAYERS) {
  const all = swift.map(({ path, text }) => ({
    path,
    layer: layerOf(path),
    facts: factsOf(text),
  }));
  const sources = all.filter(({ layer }) => layers.has(layer));
  const types = owners(sources, (facts) => facts.types);
  return [
    measure(
      "C2",
      "iOS: fuentes fuera de la carpeta de una capa",
      all.filter(({ layer }) => !layers.has(layer)).map(({ path }) => path),
    ),
    measure(
      "C2",
      "iOS: capas sin ninguna fuente",
      [...layers.keys()].filter(
        (name) => !sources.some(({ layer }) => layer === name),
      ),
    ),
    measure(
      "C2",
      "iOS: módulos importados fuera de la lista de su capa",
      sources.flatMap(({ path, layer, facts }) =>
        [...new Set(facts.imports)]
          .filter((module) => !layers.get(layer)?.imports.includes(module))
          .map((module) => `${path}: import ${module}`),
      ),
    ),
    measure(
      "C2",
      "iOS: nombres de una capa de la que no se puede depender",
      outerNames(sources, layers),
    ),
    measure(
      "C2",
      "iOS: tipos declarados con el mismo nombre en dos capas",
      [...types]
        .filter(([, declaring]) => declaring.size > 1)
        .map(
          ([name, declaring]) =>
            `${name} (${[...declaring].sort().join(", ")})`,
        )
        .sort(),
    ),
  ];
}
