// Utilidades de lectura compartidas por las medidas. Todas son funciones puras sobre el árbol.

/** @import { Hit, Measure, Tree } from "./types.mjs" */

/**
 * @param {string} criterion
 * @param {string} name
 * @param {string[]} findings
 * @returns {Measure}
 */
export const measure = (criterion, name, findings) => ({
  criterion,
  name,
  findings,
});

/**
 * Ruta con `/`: cargo y Node escriben `\` en Windows y las medidas comparan con rutas POSIX.
 * @param {string} path
 * @returns {string}
 */
export const toPosix = (path) => path.replaceAll("\\", "/");

/**
 * Contenido de un archivo del árbol. Pedir uno que no está es un error de la medida, no un
 * archivo vacío: así ninguna medida pasa por leer de menos.
 * @param {Tree} tree
 * @param {string} file
 * @returns {string}
 */
export function textOf(tree, file) {
  const text = tree.get(file);
  if (text === undefined) throw new Error(`La medida no ha leído ${file}`);
  return text;
}

/**
 * @param {Tree} tree
 * @param {string} file
 * @returns {string[]} Líneas del archivo, sin el salto ni el retorno de carro.
 */
export const linesOf = (tree, file) =>
  textOf(tree, file)
    .split("\n")
    .map((line) => line.replace(/\r$/, ""));

/**
 * Líneas que casan con un patrón, como `grep -n`.
 * @param {Tree} tree
 * @param {string[]} files
 * @param {RegExp} pattern Sin el indicador `g`: se prueba línea a línea.
 * @returns {Hit[]}
 */
export const hits = (tree, files, pattern) =>
  files.flatMap((file) =>
    linesOf(tree, file).flatMap((text, index) =>
      pattern.test(text) ? [{ file, line: index + 1, text }] : [],
    ),
  );

/**
 * @param {Hit} hit
 * @returns {string} `archivo:línea: texto`.
 */
export const describe = (hit) => `${hit.file}:${hit.line}: ${hit.text.trim()}`;

/**
 * @param {Tree} tree
 * @param {string[]} files
 * @param {RegExp} pattern
 * @returns {string[]} Hallazgos listos para una medida.
 */
export const found = (tree, files, pattern) =>
  hits(tree, files, pattern).map(describe);

/**
 * Código sin comentarios de línea: una mención en la documentación no es un uso.
 * @param {string} source
 * @returns {string}
 */
export const withoutComments = (source) => source.replace(/\/\/.*$/gm, "");

/**
 * Líneas de una tabla de un TOML sencillo (`[tabla]` hasta la siguiente cabecera).
 * @param {string} text
 * @param {string} table Nombre sin corchetes.
 * @returns {string[]} Líneas recortadas, sin comentarios ni vacías.
 */
export function tableOf(text, table) {
  /** @type {string[]} */
  const rows = [];
  let inside = false;
  for (const raw of text.split("\n")) {
    const line = raw.trim();
    if (line.startsWith("[")) inside = line === `[${table}]`;
    else if (inside && line !== "" && !line.startsWith("#")) rows.push(line);
  }
  return rows;
}

/**
 * Archivos del árbol cuya ruta casa con un patrón, en orden.
 * @param {Tree} tree
 * @param {RegExp} pattern
 * @returns {string[]}
 */
export const filesMatching = (tree, pattern) =>
  [...tree.keys()].filter((file) => pattern.test(file)).sort();
