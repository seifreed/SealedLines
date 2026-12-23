// C1, C2 y parte de C5: dependencias de cada crate según `cargo metadata`.
import { measure } from "./scan.mjs";

/** @import { Measure, Package } from "./types.mjs" */

const DOMAIN = "sealedlines-protocol";
const APPLICATION = "sealedlines-app";
// El dominio no habla con el disco, el sistema, la red ni el reloj de pared.
const FORBIDDEN = [
  "rusqlite",
  "tempfile",
  "libc",
  "windows-sys",
  "time",
  "chrono",
  "tokio",
  "reqwest",
  "ureq",
];
// La aplicación, además, no genera azar: lo que haga falta lo genera el dominio en `entropy`.
const FORBIDDEN_IN_APPLICATION = [
  ...FORBIDDEN,
  "rand",
  "uuid",
  "getrandom",
  "p256",
];
/**
 * Flechas admitidas entre los crates del proyecto (sin contar las de pruebas). `sealedlines`
 * (src-tauri) es la raíz de composición: nombra la presentación, los adaptadores que le inyecta
 * y el diagnóstico; nunca el dominio ni la aplicación. `sealedlines-mobile` es el puente JNI del
 * verificador de Android: solo el dominio, sin almacén.
 * @type {ReadonlyMap<string, string[]>}
 */
const ALLOWED = new Map([
  [DOMAIN, []],
  ["sealedlines-diagnostics", []],
  [APPLICATION, [DOMAIN]],
  ["sealedlines-store", [APPLICATION, DOMAIN]],
  ["sealedlines-desktop", [APPLICATION, DOMAIN]],
  ["sealedlines-mobile", [DOMAIN]],
  [
    "sealedlines",
    ["sealedlines-desktop", "sealedlines-store", "sealedlines-diagnostics"],
  ],
]);

/**
 * @param {Package} crate
 * @returns {string[]} Dependencias que entran en el binario (todas menos las de desarrollo).
 */
const shipped = (crate) =>
  crate.dependencies.filter((d) => d.kind !== "dev").map((d) => d.name);

/**
 * @param {Package[]} packages
 * @param {string} name
 * @param {string[]} forbidden
 * @returns {string[]}
 */
const forbiddenIn = (packages, name, forbidden) =>
  packages
    .filter((crate) => crate.name === name)
    .flatMap(shipped)
    .filter((dependency) => forbidden.includes(dependency))
    .map((dependency) => `${name} -> ${dependency}`);

/**
 * @param {Package[]} packages
 * @returns {string[]} Flechas entre crates del proyecto que la lista no admite.
 */
function arrows(packages) {
  const own = new Set(packages.map((crate) => crate.name));
  return packages.flatMap((crate) =>
    shipped(crate)
      .filter((d) => own.has(d) && !(ALLOWED.get(crate.name) ?? []).includes(d))
      .map((dependency) => `${crate.name} -> ${dependency}`),
  );
}

/**
 * La lista y el área de trabajo deben nombrar los mismos crates: uno sin regla no está
 * vigilado, y una regla sin crate no vigila nada.
 * @param {Package[]} packages
 * @returns {string[]}
 */
function unmatched(packages) {
  const own = new Set(packages.map((crate) => crate.name));
  return [
    ...[...own]
      .filter((n) => !ALLOWED.has(n))
      .map((n) => `crate sin regla: ${n}`),
    ...[...ALLOWED.keys()]
      .filter((name) => !own.has(name))
      .map((name) => `regla sin crate: ${name}`),
  ];
}

/**
 * El soporte de pruebas (`testing`) solo se activa desde dev-dependencies.
 * @param {Package[]} packages
 * @returns {string[]}
 */
function testingOutsideDev(packages) {
  const own = new Set(packages.map((crate) => crate.name));
  return packages.flatMap((crate) =>
    crate.dependencies
      .filter((d) => d.kind !== "dev" && own.has(d.name))
      .filter((d) => d.features.includes("testing"))
      .map((d) => `${crate.name} -> ${d.name} activa testing`),
  );
}

/**
 * @param {Package[]} packages Paquetes del área de trabajo.
 * @returns {Measure[]}
 */
export const dependencyMeasures = (packages) => [
  measure(
    "C1",
    "Dependencias prohibidas en el dominio",
    forbiddenIn(packages, DOMAIN, [...FORBIDDEN, ...ALLOWED.keys()]),
  ),
  measure(
    "C1",
    "Dependencias prohibidas en la aplicación",
    forbiddenIn(packages, APPLICATION, FORBIDDEN_IN_APPLICATION),
  ),
  measure(
    "C2",
    "Dependencias entre crates fuera de la lista",
    arrows(packages),
  ),
  measure(
    "C2",
    "Crates y reglas de dependencia que no se corresponden",
    unmatched(packages),
  ),
  measure(
    "C5",
    "Característica testing activada fuera de dev-dependencies",
    testingOutsideDev(packages),
  ),
];
