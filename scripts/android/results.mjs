// Lee los informes JUnit de las pruebas en dispositivo y decide si la ejecución cuenta. Gradle ya
// falla si una prueba falla; aquí se niega lo que Gradle da por bueno: que no se haya ejecutado
// ninguna o que las de cámara se hayan omitido. No toca el disco: recibe el texto de cada informe.

/**
 * Una prueba de un informe.
 * @typedef {object} TestCase
 * @property {string} name «Clase.prueba», con el nombre completo de la clase.
 * @property {"passed" | "skipped" | "failed"} outcome
 */

/**
 * Etiqueta de un informe, ya separada.
 * @typedef {object} Tag
 * @property {string} name
 * @property {Record<string, string>} attributes
 * @property {boolean} opens No es una etiqueta de cierre.
 * @property {boolean} closes Es de cierre o se cierra a sí misma.
 */

/**
 * Clases de las pruebas de cámara. Se omiten enteras en un dispositivo sin cámara trasera, y
 * entonces la lectura de códigos queda sin probar: cada una debe ejecutar al menos una prueba y
 * no omitir ninguna.
 */
export const CAMERA_CLASSES = ["CameraReleaseTest", "ScanScreenTest"];

/** Lo que no es etiqueta ni texto: comentarios, secciones CDATA e instrucciones de proceso. */
const NOISE = /<!--[\s\S]*?-->|<!\[CDATA\[[\s\S]*?\]\]>|<\?[\s\S]*?\?>/g;
/** Una etiqueta completa. Los valores van entre comillas y pueden contener `>`. */
const TAG =
  /<(\/)?([A-Za-z_][\w.:-]*)((?:\s+[\w.:-]+\s*=\s*(?:"[^"<]*"|'[^'<]*'))*)\s*(\/)?>/g;
const ATTRIBUTE = /([\w.:-]+)\s*=\s*(?:"([^"]*)"|'([^']*)')/g;
const ENTITY = /&(?:#(\d+)|#x([0-9a-fA-F]+)|(\w+));/g;
/** @type {Record<string, string>} */
const NAMED_ENTITIES = { lt: "<", gt: ">", amp: "&", quot: '"', apos: "'" };
const SUITE = "testsuite";
const SUITES = "testsuites";
const CASE = "testcase";
/** Hijos de una prueba que dicen cómo terminó. */
const SKIPPED = "skipped";
const FAILURES = ["failure", "error"];

/**
 * Texto de un atributo, con sus entidades resueltas.
 * @param {string} value
 * @throws {Error} Si nombra una entidad que XML no define.
 */
function decoded(value) {
  return value.replace(
    ENTITY,
    (
      entity,
      /** @type {string | undefined} */ decimal,
      /** @type {string | undefined} */ hex,
      /** @type {string | undefined} */ name,
    ) => {
      if (decimal) return String.fromCodePoint(Number(decimal));
      if (hex) return String.fromCodePoint(Number.parseInt(hex, 16));
      const character = name ? NAMED_ENTITIES[name] : undefined;
      if (character === undefined)
        throw new Error(`entidad desconocida ${entity}`);
      return character;
    },
  );
}

/**
 * @param {string} source Atributos de una etiqueta, tal como están escritos.
 * @returns {Record<string, string>}
 */
function attributesOf(source) {
  /** @type {Record<string, string>} */
  const attributes = {};
  for (const [, name = "", double, single] of source.matchAll(ATTRIBUTE))
    attributes[name] = decoded(double ?? single ?? "");
  return attributes;
}

/**
 * Etiquetas de un informe, en orden.
 * @param {string} xml
 * @returns {Tag[]}
 * @throws {Error} Si queda algo que parece una etiqueta y no lo es: el informe está cortado o
 *   mal formado, y de él no se puede afirmar nada.
 */
function tagsOf(xml) {
  const text = xml.replace(NOISE, "");
  if (text.replace(TAG, "").includes("<"))
    throw new Error("etiqueta mal formada");
  return [...text.matchAll(TAG)].map(
    ([, closing, name = "", attributes = "", selfClosing]) => ({
      name,
      attributes: attributesOf(attributes),
      opens: !closing,
      closes: Boolean(closing ?? selfClosing),
    }),
  );
}

/**
 * «Clase.prueba» de una etiqueta `testcase`.
 * @param {Tag} tag
 * @throws {Error} Si le falta el nombre de la clase o el de la prueba.
 */
function caseName({ attributes }) {
  const { classname, name } = attributes;
  if (!classname || !name) throw new Error("prueba sin clase o sin nombre");
  return `${classname}.${name}`;
}

/**
 * Estado del recorrido de un informe.
 * @typedef {object} Reading
 * @property {string[]} open Etiquetas abiertas, de fuera adentro.
 * @property {TestCase | null} current Última prueba abierta: es la que contiene a una etiqueta
 *   cuya madre es `testcase`, porque una prueba no puede ir dentro de otra.
 * @property {TestCase[]} cases
 */

/**
 * Cómo queda una prueba al encontrar uno de sus hijos. Un fallo manda sobre una omisión: lo que
 * falló no se cuenta como omitido.
 * @param {TestCase["outcome"]} outcome Lo que se sabía de la prueba.
 * @param {string} child Nombre de la etiqueta hija.
 * @returns {TestCase["outcome"]}
 */
function outcomeAfter(outcome, child) {
  if (FAILURES.includes(child)) return "failed";
  return child === SKIPPED && outcome === "passed" ? "skipped" : outcome;
}

/**
 * Anota una etiqueta que se abre.
 * @param {Reading} reading
 * @param {Tag} tag
 * @throws {Error} Si la raíz no es un conjunto de pruebas o una prueba está fuera de sitio.
 */
function enter(reading, tag) {
  const parent = reading.open.at(-1);
  if (parent === undefined && tag.name !== SUITE && tag.name !== SUITES)
    throw new Error("no es un informe de pruebas");
  if (tag.name === CASE) {
    if (parent !== SUITE) throw new Error("prueba fuera de su conjunto");
    reading.current = { name: caseName(tag), outcome: "passed" };
    reading.cases.push(reading.current);
  } else if (reading.current && parent === CASE) {
    reading.current.outcome = outcomeAfter(reading.current.outcome, tag.name);
  }
  reading.open.push(tag.name);
}

/**
 * Anota una etiqueta que se cierra.
 * @param {Reading} reading
 * @param {Tag} tag
 * @throws {Error} Si no cierra la última abierta.
 */
function leave(reading, tag) {
  if (reading.open.pop() !== tag.name)
    throw new Error("etiquetas mal anidadas");
}

/**
 * Pruebas de un informe JUnit.
 * @param {string} xml Contenido de un `TEST-*.xml`.
 * @returns {TestCase[]}
 * @throws {Error} Si el texto no es un informe bien formado.
 */
export function testCases(xml) {
  /** @type {Reading} */
  const reading = { open: [], current: null, cases: [] };
  const tags = tagsOf(xml);
  if (tags.length === 0) throw new Error("no es un informe de pruebas");
  for (const tag of tags) {
    if (tag.opens) enter(reading, tag);
    if (tag.closes) leave(reading, tag);
  }
  if (reading.open.length > 0) throw new Error("informe cortado");
  return reading.cases;
}

/**
 * Resultado de una ejecución en dispositivo.
 * @typedef {object} Summary
 * @property {number} executed Pruebas que se ejecutaron y pasaron.
 * @property {string[]} skipped «Clase.prueba» de las omitidas.
 * @property {string[]} failed «Clase.prueba» de las que fallaron.
 * @property {string[]} cameraSkipped Omitidas que son de cámara.
 * @property {string[]} cameraMissing Clases de cámara de las que no se ejecutó ninguna prueba.
 */

/**
 * @param {TestCase} test
 * @param {string} className Nombre de la clase, sin paquete.
 */
const belongsTo = ({ name }, className) => name.includes(`.${className}.`);

/**
 * Resume las pruebas de todos los informes de una ejecución.
 * @param {TestCase[]} cases
 * @returns {Summary}
 */
export function summarize(cases) {
  /** @param {TestCase["outcome"]} outcome */
  const named = (outcome) =>
    cases.filter((test) => test.outcome === outcome).map(({ name }) => name);
  const passed = cases.filter(({ outcome }) => outcome === "passed");
  const skipped = cases.filter(({ outcome }) => outcome === "skipped");
  return {
    executed: passed.length,
    skipped: named("skipped"),
    failed: named("failed"),
    cameraSkipped: skipped
      .filter((test) => CAMERA_CLASSES.some((name) => belongsTo(test, name)))
      .map(({ name }) => name),
    cameraMissing: CAMERA_CLASSES.filter(
      (name) => !passed.some((test) => belongsTo(test, name)),
    ),
  };
}

/**
 * Motivos por los que una ejecución no cuenta; ninguno si cuenta.
 * @param {Summary} summary
 * @returns {string[]}
 */
export function objections({ executed, failed, cameraSkipped, cameraMissing }) {
  if (failed.length > 0)
    return [`Han fallado pruebas en dispositivo: ${failed.join(", ")}`];
  if (executed === 0)
    return ["Las pruebas en dispositivo no dejaron ninguna prueba ejecutada."];
  if (cameraSkipped.length > 0 || cameraMissing.length > 0)
    return [
      "No se han ejecutado todas las pruebas de cámara: hace falta un dispositivo con cámara trasera (en el emulador, -camera-back emulated).",
    ];
  return [];
}
