// C10: `examples/` y `schemas/` son contratos congelados. Se comparan con un manifiesto de
// huellas versionado, que no depende del historial de Git ni de la profundidad del clon.
import { measure } from "./report.mjs";

/** @import { Contracts, Measure } from "./types.mjs" */

export const CONTRACT_DIRECTORIES = ["examples", "schemas"];
export const MANIFEST = "scripts/architecture/contracts.sha256";
// Mismo formato que `sha256sum`: huella, dos espacios y ruta con `/`.
const ENTRY = /^([0-9a-f]{64}) {2}(\S.*)$/;

/**
 * @param {string} text Texto del manifiesto.
 * @returns {{ entries: Map<string, string>, malformed: string[] }} Huella de cada ruta y las
 *   líneas que no se entienden o repiten una ruta.
 */
export function parseManifest(text) {
  /** @type {Map<string, string>} */
  const entries = new Map();
  /** @type {string[]} */
  const malformed = [];
  for (const raw of text.split("\n")) {
    const line = raw.replace(/\r$/, "");
    if (line === "" || line.startsWith("#")) continue;
    const [, hash, path] = ENTRY.exec(line) ?? [];
    if (hash === undefined || path === undefined || entries.has(path))
      malformed.push(line);
    else entries.set(path, hash);
  }
  return { entries, malformed };
}

/**
 * @param {Contracts} contracts
 * @returns {string[]} Lo que difiere, falta o sobra respecto al manifiesto.
 */
export function compareContracts({ manifest, actual }) {
  const { entries, malformed } = parseManifest(manifest);
  /** @type {string[]} */
  const findings = malformed.map(
    (line) => `línea no válida en el manifiesto: ${line}`,
  );
  if (entries.size === 0)
    findings.push("el manifiesto no lista ningún archivo");
  for (const [path, hash] of entries) {
    const found = actual.get(path);
    if (found === undefined) findings.push(`falta: ${path}`);
    else if (found !== hash) findings.push(`difiere: ${path}`);
  }
  for (const path of [...actual.keys()].sort())
    if (!entries.has(path))
      findings.push(`sobra (no consta en el manifiesto): ${path}`);
  return findings;
}

/**
 * Añade al manifiesto los archivos que aún no constan. No toca las líneas existentes: un
 * archivo que difiere o falta sigue incumpliendo hasta que alguien edite su línea a mano.
 * @param {Contracts} contracts
 * @returns {{ text: string, added: string[] }}
 */
export function extendManifest({ manifest, actual }) {
  const { entries } = parseManifest(manifest);
  const added = [...actual.keys()].filter((path) => !entries.has(path)).sort();
  const lines = added.map((path) => `${actual.get(path)}  ${path}`);
  const base =
    manifest === "" || manifest.endsWith("\n") ? manifest : `${manifest}\n`;
  return { text: base + lines.map((line) => `${line}\n`).join(""), added };
}

/**
 * @param {Contracts} contracts
 * @returns {Measure}
 */
export const contractMeasure = (contracts) =>
  measure(
    "C10",
    "Archivos de examples/ y schemas/ distintos del manifiesto",
    compareContracts(contracts),
  );
