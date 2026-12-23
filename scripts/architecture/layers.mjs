// C2 en el código: qué crates nombra cada capa y por dónde pasa cada decisión.
import { found, measure, textOf, withoutComments } from "./scan.mjs";

/** @import { Layers, Measure, Tree } from "./types.mjs" */

/**
 * Crates del proyecto (`sealedlines_<nombre>`) que cada capa no puede nombrar. Repite en el
 * código lo que `cargo metadata` comprueba en los manifiestos.
 * @type {[keyof Layers, string, string[]][]}
 */
const UNNAMEABLE = [
  ["domain", "protocol", ["app", "store", "desktop", "diagnostics"]],
  ["application", "app", ["store", "desktop", "diagnostics"]],
  ["adapters", "store", ["desktop", "diagnostics"]],
  ["presentation", "desktop", ["store", "diagnostics"]],
  ["composition", "tauri", ["protocol", "app"]],
];

// La presentación no llama a los puertos del almacén ni de los archivos: se los entrega a un
// caso de uso. El reloj sí lo lee, para la inactividad.
const PORT_CALLS =
  /adapters\.(gate|files)\.[a-z_]+\(|\.(load_source|load_viewer|save_source|save_viewer|list_cases|contains_case|reserved|mark_written|outputs)\(/;
// El adaptador no decide: ni confirma borrados, ni lee sobres, ni elige qué bytes reservar.
const ADAPTER_RULES =
  /confirmed|Envelope::read|read_document|request_bytes|retry_export|request_id\(/;
// Ni la aplicación ni los adaptadores ni la presentación leen el formato a mano: reciben tipos
// del dominio.
const RAW_FORMAT =
  /serde_json::Value|\["(kind|slot|slots|receiptId|requestId|delivery|presentation|key|v|n)"\]|read_compact|read_document/;

/**
 * @param {Tree} tree
 * @param {string} file
 * @returns {Set<string>} Crates del proyecto que nombra el código, sin contar los comentarios.
 */
const named = (tree, file) =>
  new Set(
    [
      ...withoutComments(textOf(tree, file)).matchAll(
        /\bsealedlines_([a-z]+)/g,
      ),
    ].flatMap((match) => match[1] ?? []),
  );

/**
 * @param {Tree} tree
 * @param {Layers} layers
 * @returns {string[]}
 */
const imports = (tree, layers) =>
  UNNAMEABLE.flatMap(([layer, label, others]) =>
    layers[layer].flatMap((file) => {
      const names = named(tree, file);
      return others
        .filter((other) => names.has(other))
        .map((other) => `${file}: ${label} -> ${other}`);
    }),
  );

/**
 * @param {Tree} tree
 * @param {Layers} layers
 * @returns {Measure[]}
 */
export const layerMeasures = (tree, layers) => [
  measure(
    "C2",
    "Importaciones entre capas fuera de la regla",
    imports(tree, layers),
  ),
  measure(
    "C2",
    "Llamadas directas a puertos desde la presentación",
    found(tree, layers.presentation, PORT_CALLS),
  ),
  measure(
    "C2",
    "Reglas de negocio en el adaptador de almacén",
    found(tree, layers.adapters, ADAPTER_RULES),
  ),
  measure(
    "C2",
    "Lectura manual del formato fuera del dominio",
    found(tree, layers.outer, RAW_FORMAT),
  ),
];
