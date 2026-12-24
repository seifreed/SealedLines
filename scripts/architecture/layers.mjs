// Capas de la aplicación de iOS (`mobile/ios/SealedLinesVerify`, decisión 0040). Toda la
// aplicación es un solo módulo de Swift, así que el compilador no impide que una capa use otra:
// lo impide esta medida. No vigila nombres escritos a mano: los nombres de cada capa salen de lo
// que sus propias fuentes declaran, y renombrar algo no la esquiva.
//
// - Cada fuente está en la carpeta de una capa.
// - Cada capa solo importa los módulos de su lista.
// - Ninguna fuente nombra un tipo, una función o una variable global que declare una capa de la
//   que la suya no puede depender, ni usa un miembro que una de esas capas añada por extensión.
//   Escribir delante el nombre del módulo (`SealedLinesVerify.CoreEngine`) no lo esconde.
// - Ningún tipo se declara con el mismo nombre en dos capas: la medida anterior no sabría de
//   cuál se habla.
// - Ninguna capa usa las API del sistema que no le tocan. Importar `Foundation` trae los
//   archivos, los ajustes, la red y el registro, e importar UIKit o SwiftUI trae el portapapeles
//   y el compartir: solo los adaptadores de `Platform` tocan el dispositivo, y nadie toca la red,
//   registra, escribe un archivo ni saca el contenido por otra vía.
import { measure } from "./report.mjs";
import { factsOf } from "./swift.mjs";

/** @import { Measure, SwiftFacts, SwiftSource } from "./types.mjs" */

export const IOS_SOURCES = "mobile/ios/SealedLinesVerify";
/** El módulo de Swift se llama como su objetivo, que se llama como su carpeta. */
export const IOS_MODULE = "SealedLinesVerify";

/**
 * Regla de una capa.
 * @typedef {object} Layer
 * @property {string[]} uses Capas que puede nombrar, además de sí misma.
 * @property {string[]} imports Módulos que puede importar.
 * @property {string[]} [forbids] API del sistema que no puede usar. Un nombre acabado en `*`
 *   vale por todos los que empiezan así.
 */

// Las API del sistema no las declara ninguna fuente de la aplicación: estas listas sí están
// escritas a mano, y son nombres del SDK de Apple, no de este proyecto.

/**
 * La red y la sincronización con otros equipos, también por las vistas que cargan una dirección.
 * La aplicación no las usa en ninguna capa.
 */
const NETWORK = [
  "URLSession*",
  "NSURLSession*",
  "URLRequest",
  "NSURLConnection",
  "NSUbiquitousKeyValueStore",
  "NWConnection",
  "AsyncImage",
  "WKWebView",
  "SFSafariViewController",
];

/**
 * Lo que guarda el estado de la pantalla sin que nadie lo pida: ajustes y restauración desde
 * una vista de SwiftUI, y archivado de objetos. Nada del contenido se guarda, en ninguna capa.
 */
const KEPT_STATE = [
  "AppStorage",
  "SceneStorage",
  "NSKeyedArchiver",
  "NSKeyedUnarchiver",
];

/**
 * El registro y la salida estándar. Todas las capas tienen contenido en las manos (el dominio
 * lo lee del núcleo, la presentación lo guarda en el estado, los adaptadores leen el archivo y
 * la imagen, las vistas lo pintan y la raíz recibe las direcciones de lo entregado), así que
 * un registro en cualquiera puede llevárselo: ninguna registra nada.
 */
const LOGGING = [
  "print",
  "debugPrint",
  "dump",
  "NSLog",
  "NSLogv",
  "os_log",
  "os_signpost",
  "Logger",
  "OSLog",
  "OSSignposter",
];

/**
 * Escribir un archivo. La aplicación no escribe ninguno, tampoco desde un adaptador: `write` es
 * `write(to:)` y `write(toFile:)` de `Data` y `String`, y lo que escribe `FileHandle`.
 */
const WRITING = ["write", "OutputStream", "createFile", "fopen", "fwrite"];

/**
 * Por donde el contenido sale de la aplicación sin pasar por `LocalClipboard`: compartirlo,
 * abrir un enlace, arrastrarlo, imprimirlo, dejar que SwiftUI lo copie (`textSelection`) o
 * anunciar al sistema lo que se está haciendo (`userActivity`). En ninguna capa.
 */
const LEAVING = [
  "ShareLink",
  "Link",
  "UIActivityViewController",
  "UIDocumentInteractionController",
  "openURL",
  "OpenURLAction",
  "textSelection",
  "draggable",
  "onDrag",
  "UIPrint*",
  "userActivity",
];

/**
 * La actividad que el sistema guarda para restaurar o continuar en otro equipo. Solo la nombra
 * la raíz de composición, y solo porque el delegado de la escena tiene que contestar al sistema
 * que no hay ninguna (`stateRestorationActivity`).
 */
const ACTIVITY = ["NSUserActivity"];

/**
 * El dispositivo: archivos, ajustes, recursos de la aplicación, avisos del sistema, el proceso,
 * el portapapeles y la cámara. Solo lo toca un adaptador. `contentsOf` y `contentsOfFile` son
 * las etiquetas con las que `Data` y `String` leen un archivo o una dirección, y `resourceBytes`
 * la lectura asíncrona de una dirección.
 */
const DEVICE = [
  "FileManager",
  "FileHandle",
  "NSFileCoordinator",
  "InputStream",
  "UserDefaults",
  "Bundle",
  "NotificationCenter",
  "ProcessInfo",
  "UIPasteboard",
  "AVCapture*",
  "contentsOf",
  "contentsOfFile",
  "resourceBytes",
];

/** Lo que no hace ninguna capa. */
const NOWHERE = [...NETWORK, ...KEPT_STATE, ...LOGGING, ...WRITING, ...LEAVING];
const NOT_AN_ADAPTER = [...NOWHERE, ...ACTIVITY, ...DEVICE];

/**
 * De dentro afuera. El dominio es lo que dice el núcleo, ya leído; la presentación es el estado,
 * sus transiciones y los puertos por los que habla con el dispositivo; los adaptadores de
 * plataforma y las vistas implementan o pintan eso sin conocerse entre sí; la raíz de
 * composición es la única que los conoce a todos.
 * @type {ReadonlyMap<string, Layer>}
 */
export const LAYERS = new Map([
  ["Domain", { uses: [], imports: ["Foundation"], forbids: NOT_AN_ADAPTER }],
  [
    "Presentation",
    {
      uses: ["Domain"],
      imports: ["Foundation", "Observation", "os"],
      forbids: NOT_AN_ADAPTER,
    },
  ],
  [
    "Platform",
    {
      uses: ["Domain", "Presentation"],
      imports: [
        "AVFoundation",
        "Foundation",
        "SealedLinesCore",
        "UIKit",
        "UniformTypeIdentifiers",
        "os",
      ],
      forbids: [...NOWHERE, ...ACTIVITY],
    },
  ],
  [
    "UI",
    {
      uses: ["Domain", "Presentation"],
      imports: ["Foundation", "SwiftUI", "UIKit", "UniformTypeIdentifiers"],
      forbids: NOT_AN_ADAPTER,
    },
  ],
  [
    "App",
    {
      uses: ["Domain", "Presentation", "Platform", "UI"],
      imports: ["Foundation", "SwiftUI", "UIKit"],
      forbids: [...NOWHERE, ...DEVICE],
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
  // Tras un punto puede ir un miembro añadido por extensión o un tipo anidado, que también
  // puede venir de una extensión (`extension Report { struct Painted {} }`).
  const extended = owners(sources, (facts) => [
    ...facts.extended,
    ...facts.types,
  ]);
  // Un nombre tras un punto solo delata a su capa si ninguna capa alcanzable declara un
  // miembro con ese nombre.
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
 * @param {Read[]} sources
 * @param {ReadonlyMap<string, Layer>} layers
 * @returns {string[]} API del sistema que cada fuente usa y su capa no puede usar.
 */
function systemNames(sources, layers) {
  return sources.flatMap(({ path, layer, facts }) => {
    const forbidden = layers.get(layer)?.forbids ?? [];
    const exact = new Set(forbidden.filter((name) => !name.endsWith("*")));
    const prefixes = forbidden
      .filter((name) => name.endsWith("*"))
      .map((name) => name.slice(0, -1));
    // Con el módulo delante (`Foundation.FileManager`) el nombre va tras un punto.
    const used = new Set([...facts.names, ...facts.dotted]);
    return [...used]
      .filter(
        (name) =>
          exact.has(name) || prefixes.some((prefix) => name.startsWith(prefix)),
      )
      .sort()
      .map((name) => `${path}: ${name} (${layer})`);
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
    facts: factsOf(text, IOS_MODULE),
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
      "iOS: API del sistema que no son de la capa que las usa",
      systemNames(sources, layers),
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
