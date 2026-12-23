// C7 (cada límite y cada identificador del formato se define una vez) y C8 (errores tipados).
import { found, hits, measure } from "./scan.mjs";

/** @import { Measure, Tree } from "./types.mjs" */

// Un tamaño escrito como cuenta (`64 * 1024`) es un límite: debe llevar nombre.
const SIZE = /(^|[^0-9A-Za-z_.])[0-9]+ \* 1024([^0-9]|$)/;
const NAMED = /\b(const|static) [A-Z][A-Z0-9_]*:/;
// Tipos JOSE del formato (`typ`): el emisor y el verificador deben leer la misma constante.
const FORMAT_TYPE = /"sealedlines[a-z-]*\+[a-z-]+"/g;

/**
 * @param {Tree} tree
 * @param {string[]} production
 * @returns {string[]} Identificadores del formato escritos más de una vez; si no aparece
 *   ninguno, la medida ya no encuentra lo que vigila y también incumple.
 */
function repeatedTypes(tree, production) {
  /** @type {Map<string, string[]>} */
  const places = new Map();
  for (const hit of hits(tree, production, new RegExp(FORMAT_TYPE.source))) {
    for (const [literal] of hit.text.matchAll(FORMAT_TYPE))
      places.set(literal, [
        ...(places.get(literal) ?? []),
        `${hit.file}:${hit.line}`,
      ]);
  }
  if (places.size === 0) return ["ningún tipo JOSE del formato en producción"];
  return [...places]
    .filter(([, where]) => where.length > 1)
    .map(([literal, where]) => `${literal}: ${where.join(", ")}`);
}

const UNIT = /(^|[^A-Za-z])Result<[^;{]*, \(\)>([^>]|$)/;
const TUPLE = /Result<[^;{()]*, \([^)]+\)>/;
const UNTYPED =
  /Result<[^;{]*, (&(.static )?str|String|Box<dyn [^>]*>)>([^>]|$)/;
const TEXT_ONLY = /^\s*(Internal|Other|Message|Custom)\(String\)/;

/**
 * @param {Tree} tree
 * @param {string[]} production
 * @returns {Measure[]}
 */
export const definitionMeasures = (tree, production) => [
  measure(
    "C7",
    "Tamaños calculados fuera de una constante con nombre",
    hits(tree, production, SIZE)
      .filter((hit) => !NAMED.test(hit.text))
      .map((hit) => `${hit.file}:${hit.line}: ${hit.text.trim()}`),
  ),
  measure(
    "C7",
    "Tipos JOSE del formato escritos más de una vez",
    repeatedTypes(tree, production),
  ),
  measure("C8", "Result<_, ()>", found(tree, production, UNIT)),
  measure("C8", "Errores tupla", found(tree, production, TUPLE)),
  measure(
    "C8",
    "Errores sin tipo (&str, String o Box<dyn Error>)",
    found(tree, production, UNTYPED),
  ),
  measure(
    "C8",
    "Variantes de error que solo llevan un texto",
    found(tree, production, TEXT_ONLY),
  ),
];
