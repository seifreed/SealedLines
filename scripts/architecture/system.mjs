// C3: el dominio, la aplicación y la presentación no tocan el sistema.
import { found, measure } from "./scan.mjs";

/** @import { Layers, Measure, Tree } from "./types.mjs" */

// Azar: identificadores, claves y muestreo.
const RANDOM =
  /(^|[^A-Za-z_])(rand::|Uuid::new_v4|uuid::Uuid|try_generate|OsRng|getrandom|thread_rng|random_range)/;
const SYSTEM = /(^|[^A-Za-z_])(std::)?(env|process|net)::[a-zA-Z_]/;
const WALL_CLOCK =
  /(^|[^A-Za-z_:])(time|chrono)::(OffsetDateTime|Date|Utc|Local|Time|PrimitiveDateTime)/;

/**
 * Único archivo de una capa al que se permite lo que la medida prohíbe al resto.
 * @typedef {{ layer: keyof Layers, file: string, reason: string }} Exemption
 */

/** @type {Record<"metrics" | "entropy" | "ids", Exemption>} */
const EXEMPT = {
  metrics: { layer: "domain", file: "metrics.rs", reason: "lee Instant::now" },
  entropy: { layer: "domain", file: "entropy.rs", reason: "pide azar" },
  ids: { layer: "presentation", file: "ids.rs", reason: "pide azar" },
};

/**
 * @param {string[]} files
 * @param {Exemption} exemption
 * @returns {string[]} Los archivos menos el exento.
 */
const except = (files, exemption) =>
  files.filter((file) => !file.endsWith(`/${exemption.file}`));

/**
 * Una exención que no corresponde a un único archivo de su capa ya no describe el código:
 * o sobra, o exime a más de uno.
 * @param {Layers} layers
 * @returns {string[]}
 */
const staleExemptions = (layers) =>
  Object.values(EXEMPT).flatMap((exemption) => {
    const files = layers[exemption.layer].filter((file) =>
      file.endsWith(`/${exemption.file}`),
    );
    return files.length === 1
      ? []
      : [`${exemption.file} (${exemption.reason}): ${files.length} archivos`];
  });

/**
 * @param {Tree} tree
 * @param {Layers} layers
 * @returns {Measure[]}
 */
export function systemMeasures(tree, layers) {
  const { inner } = layers;
  const timed = [
    ...except(layers.domain, EXEMPT.metrics),
    ...layers.application,
    ...layers.presentation,
  ];
  /**
   * @param {string} name
   * @param {string[]} files
   * @param {RegExp} pattern
   */
  const row = (name, files, pattern) =>
    measure("C3", name, found(tree, files, pattern));
  return [
    row(
      "std::fs en dominio, aplicación y presentación",
      inner,
      /(^|[^A-Za-z_])fs::/,
    ),
    row(
      "SystemTime en dominio, aplicación y presentación",
      inner,
      /SystemTime/,
    ),
    row(
      "thread_local! en dominio, aplicación y presentación",
      inner,
      /thread_local!/,
    ),
    row("Instant::now fuera de metrics.rs", timed, /Instant::now/),
    row(
      "std::env, std::process o std::net en las capas internas",
      inner,
      SYSTEM,
    ),
    row(
      "Crates de tiempo (time, chrono) en las capas internas",
      inner,
      WALL_CLOCK,
    ),
    row(
      "Azar en el dominio fuera de entropy.rs",
      except(layers.domain, EXEMPT.entropy),
      RANDOM,
    ),
    row("Azar en la aplicación", layers.application, RANDOM),
    row(
      "Azar en la presentación fuera de ids.rs",
      except(layers.presentation, EXEMPT.ids),
      RANDOM,
    ),
    measure(
      "C3",
      "Exenciones que no corresponden a un único archivo",
      staleExemptions(layers),
    ),
  ];
}
