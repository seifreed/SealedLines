// C1, C2 y C5: lo que cada crate declara como dependencia, según `cargo metadata`. Un crate solo
// puede nombrar en su código los crates que declara (lo impone el compilador), así que estas
// listas fijan con qué puede hablar cada capa. Decisión 0031.
import { measure } from "./report.mjs";

/** @import { Measure, Package } from "./types.mjs" */

const DOMAIN = "sealedlines-protocol";
const APPLICATION = "sealedlines-app";
const ADAPTERS = "sealedlines-store";
const PRESENTATION = "sealedlines-desktop";
const VERIFIER = "sealedlines-verifier";
const MOBILE = "sealedlines-mobile";
const IOS = "sealedlines-ios";
const CODES = "sealedlines-qr";
const DIAGNOSTICS = "sealedlines-diagnostics";
const COMPOSITION = "sealedlines";
const CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index";
const TESTING = "testing";

/**
 * Regla de un crate del proyecto.
 * @typedef {object} Rule
 * @property {string[]} project Crates del proyecto de los que puede depender.
 * @property {string[] | null} external Lista exacta de sus dependencias de crates.io; `null` en
 *   los crates del borde, que hablan con el sistema por definición y no tienen lista.
 */

/**
 * Dependencias que entran en el binario de cada crate (todas menos las de desarrollo). Añadir
 * una a una capa interna exige cambiar esta tabla: es una decisión de arquitectura, no un
 * detalle del manifiesto.
 *
 * - El dominio no declara disco, red, base de datos, reloj de pared, fuente de azar del sistema
 *   ni bibliotecas de códigos QR: el azar le llega por un puerto y los códigos los dibuja y los
 *   lee un adaptador.
 * - La aplicación solo declara el dominio: ni azar ni lectura del formato (`serde_json`).
 * - La presentación no declara el almacén ni el diagnóstico, y tampoco `serde_json`.
 * - Los adaptadores no declaran la presentación ni el diagnóstico. El de almacén declara
 *   `getrandom`: es quien conecta el generador del sistema al puerto de azar del dominio.
 * - El adaptador de códigos QR solo declara sus dos bibliotecas.
 * - El núcleo del verificador móvil declara el dominio, el caso de uso de lectura por códigos
 *   de la aplicación y el adaptador de códigos: los mismos que usa el escritorio. Escribe el
 *   JSON de cada respuesta, así que es el único de los tres crates móviles con `serde`.
 * - El puente JNI de Android y la frontera de C de iOS solo declaran ese núcleo; el puente,
 *   además, `jni`. Ninguno de los dos nombra al otro: Android no carga los símbolos de iOS ni
 *   iOS compila `jni`. Decisión 0039.
 * - `sealedlines` (src-tauri) es la raíz de composición: nombra la presentación, los
 *   adaptadores que le inyecta (almacén y códigos) y el diagnóstico; nunca el dominio ni la
 *   aplicación.
 * @type {ReadonlyMap<string, Rule>}
 */
export const RULES = new Map([
  [
    DOMAIN,
    {
      project: [],
      external: [
        "affinidi-sd-jwt",
        "base64",
        "jsonschema",
        "jsonwebtoken",
        "p256",
        "rand",
        "regex",
        "serde",
        "serde_json",
        "tracing",
        "unicode-normalization",
        "uuid",
        "zeroize",
      ],
    },
  ],
  [APPLICATION, { project: [DOMAIN], external: ["tracing", "zeroize"] }],
  [
    ADAPTERS,
    {
      project: [APPLICATION, DOMAIN],
      external: [
        "getrandom",
        "libc",
        "rusqlite",
        "tempfile",
        "tracing",
        "windows-sys",
        "zeroize",
      ],
    },
  ],
  [
    PRESENTATION,
    {
      project: [APPLICATION, DOMAIN],
      external: ["base64", "serde", "tracing", "uuid", "zeroize"],
    },
  ],
  [CODES, { project: [APPLICATION, DOMAIN], external: ["qrcode", "rqrr"] }],
  [
    VERIFIER,
    {
      project: [DOMAIN, APPLICATION, CODES],
      external: ["serde", "serde_json"],
    },
  ],
  [MOBILE, { project: [VERIFIER], external: ["jni"] }],
  [IOS, { project: [VERIFIER], external: [] }],
  [DIAGNOSTICS, { project: [], external: null }],
  [
    COMPOSITION,
    { project: [PRESENTATION, ADAPTERS, CODES, DIAGNOSTICS], external: null },
  ],
]);

/**
 * @param {Package} crate
 * @returns {string[]} Dependencias que entran en el binario (todas menos las de desarrollo).
 */
const shipped = (crate) => [
  ...new Set(
    crate.dependencies.filter((d) => d.kind !== "dev").map((d) => d.name),
  ),
];

/**
 * @param {Package[]} packages
 * @returns {Set<string>} Nombres de los crates del área de trabajo.
 */
const ownNames = (packages) => new Set(packages.map((crate) => crate.name));

/**
 * Diferencias entre las dependencias externas que un crate declara y su lista: las que declara
 * de más y las que la lista aún nombra sin que existan.
 * @param {Package[]} packages
 * @param {ReadonlyMap<string, Rule>} rules
 * @param {string[]} crates Crates que se comparan.
 * @returns {string[]}
 */
function outsideList(packages, rules, crates) {
  const own = ownNames(packages);
  return packages
    .filter((crate) => crates.includes(crate.name))
    .flatMap((crate) => {
      const listed = rules.get(crate.name)?.external ?? null;
      if (listed === null) return [];
      const declared = shipped(crate).filter((name) => !own.has(name));
      return [
        ...declared
          .filter((name) => !listed.includes(name))
          .map((name) => `${crate.name} -> ${name}`),
        ...listed
          .filter((name) => !declared.includes(name))
          .map(
            (name) => `${crate.name}: la lista nombra ${name} y no lo declara`,
          ),
      ];
    });
}

/**
 * @param {Package[]} packages
 * @param {ReadonlyMap<string, Rule>} rules
 * @returns {string[]} Flechas entre crates del proyecto que la tabla no admite.
 */
function arrows(packages, rules) {
  const own = ownNames(packages);
  return packages.flatMap((crate) =>
    shipped(crate)
      .filter(
        (name) =>
          own.has(name) &&
          !(rules.get(crate.name)?.project ?? []).includes(name),
      )
      .map((name) => `${crate.name} -> ${name}`),
  );
}

/**
 * La tabla y el área de trabajo deben nombrar los mismos crates: uno sin regla no está
 * vigilado, y una regla sin crate no vigila nada.
 * @param {Package[]} packages
 * @param {ReadonlyMap<string, Rule>} rules
 * @returns {string[]}
 */
function unmatched(packages, rules) {
  const own = ownNames(packages);
  return [
    ...[...own]
      .filter((name) => !rules.has(name))
      .map((name) => `crate sin regla: ${name}`),
    ...[...rules.keys()]
      .filter((name) => !own.has(name))
      .map((name) => `regla sin crate: ${name}`),
  ];
}

/**
 * Una dependencia solo puede venir de crates.io o ser otro crate del área de trabajo: así el
 * nombre de una lista designa siempre el mismo paquete, y no una copia local o de un
 * repositorio con ese nombre. Cuenta también las de desarrollo y las de compilación.
 * @param {Package[]} packages
 * @returns {string[]}
 */
function foreignSources(packages) {
  const own = ownNames(packages);
  return packages.flatMap((crate) =>
    crate.dependencies
      .filter(
        (d) =>
          d.source !== CRATES_IO && !(d.source === null && own.has(d.name)),
      )
      .map((d) => `${crate.name} -> ${d.name} (${d.source ?? "ruta local"})`),
  );
}

/**
 * El soporte de pruebas (`testing`) solo se activa desde dev-dependencies.
 * @param {Package[]} packages
 * @returns {string[]}
 */
const testingShipped = (packages) =>
  packages.flatMap((crate) =>
    crate.dependencies
      .filter((d) => d.kind !== "dev" && d.features.includes(TESTING))
      .map((d) => `${crate.name} -> ${d.name} activa ${TESTING}`),
  );

/**
 * @param {Package[]} packages
 * @returns {string[]} Crates que activan `testing` sin que nadie lo pida.
 */
const testingByDefault = (packages) =>
  packages
    .filter((crate) => crate.defaults.includes(TESTING))
    .map((crate) => `${crate.name}: default incluye ${TESTING}`);

/**
 * @param {Package[]} packages Paquetes del área de trabajo.
 * @param {ReadonlyMap<string, Rule>} [rules] Tabla de reglas; por omisión, la del proyecto.
 * @returns {Measure[]}
 */
export const dependencyMeasures = (packages, rules = RULES) => [
  measure(
    "C1",
    "Dependencias del dominio distintas de su lista",
    outsideList(packages, rules, [DOMAIN]),
  ),
  measure(
    "C1",
    "Dependencias de la aplicación distintas de su lista",
    outsideList(packages, rules, [APPLICATION]),
  ),
  measure(
    "C2",
    "Dependencias de las demás capas distintas de su lista",
    outsideList(
      packages,
      rules,
      [...rules.keys()].filter((name) => ![DOMAIN, APPLICATION].includes(name)),
    ),
  ),
  measure(
    "C2",
    "Dependencias entre crates del proyecto fuera de la tabla",
    arrows(packages, rules),
  ),
  measure(
    "C2",
    "Crates y reglas de dependencia que no se corresponden",
    unmatched(packages, rules),
  ),
  measure(
    "C2",
    "Dependencias que no son de crates.io ni del área de trabajo",
    foreignSources(packages),
  ),
  measure(
    "C5",
    "Característica testing activada fuera de dev-dependencies",
    testingShipped(packages),
  ),
  measure(
    "C5",
    "Característica testing activada por omisión",
    testingByDefault(packages),
  ),
];
