// C4, C6 y C9 según Clippy: un único pase con los argumentos literales del control.
import { field, isRecord, parseJson } from "../lib/json.mjs";
import { CLIPPY_LINTS } from "./lints.mjs";
import { measure, toPosix } from "./scan.mjs";

/** @import { ClippyRun, Diagnostic, Measure } from "./types.mjs" */

const LONG_FUNCTION = "clippy::too_many_lines";
const UNREACHABLE = "unreachable_pub";
const CRITERION = new Set([
  "missing_docs",
  ...CLIPPY_LINTS.map((lint) => `clippy::${lint}`).filter(
    (l) => l !== LONG_FUNCTION,
  ),
]);

/**
 * @param {unknown} span
 * @returns {{ file: string, line: number, column: number } | undefined}
 */
function primary(span) {
  const file = field(span, "file_name");
  const line = field(span, "line_start");
  const column = field(span, "column_start");
  if (field(span, "is_primary") !== true || typeof file !== "string")
    return undefined;
  if (typeof line !== "number" || typeof column !== "number") return undefined;
  return { file: toPosix(file), line, column };
}

/**
 * @param {unknown} entry Un mensaje de `--message-format=json`.
 * @returns {Diagnostic | undefined} El lint y su posición, si el mensaje es un diagnóstico.
 */
function diagnosticOf(entry) {
  const code = field(entry, "message", "code", "code");
  const spans = field(entry, "message", "spans");
  if (field(entry, "reason") !== "compiler-message") return undefined;
  if (typeof code !== "string" || !Array.isArray(spans)) return undefined;
  const span = spans.map(primary).find((candidate) => candidate !== undefined);
  return span ? { code, ...span } : undefined;
}

/**
 * Lee la salida de Clippy. Cada diagnóstico cuenta una vez aunque lo repitan varios objetivos.
 * @param {string} output
 * @returns {{ diagnostics: Diagnostic[], finished: boolean }} `finished` indica que cargo llegó
 *   a cerrar la compilación: sin ese mensaje, la ausencia de diagnósticos no significa nada.
 */
export function readClippy(output) {
  /** @type {Map<string, Diagnostic>} */
  const unique = new Map();
  let finished = false;
  for (const line of output.split("\n")) {
    if (!line.startsWith("{")) continue;
    const entry = parseJson(line, "Salida de Clippy");
    if (!isRecord(entry)) continue;
    finished ||= entry.reason === "build-finished";
    const found = diagnosticOf(entry);
    if (found)
      unique.set(
        `${found.code} ${found.file}:${found.line}:${found.column}`,
        found,
      );
  }
  return { diagnostics: [...unique.values()], finished };
}

/**
 * @param {Diagnostic[]} diagnostics
 * @param {(diagnostic: Diagnostic) => boolean} keep
 * @returns {string[]}
 */
const listed = (diagnostics, keep) =>
  diagnostics
    .filter(keep)
    .map((d) => `${d.code} ${d.file}:${d.line}:${d.column}`)
    .sort();

/**
 * @param {ClippyRun} run
 * @param {string[]} production Producción según el árbol de módulos; lo demás son pruebas.
 * @returns {Measure[]}
 */
export function clippyMeasures(run, production) {
  const { diagnostics, finished } = readClippy(run.output);
  const inProduction = new Set(production);
  const status = [
    ...(run.failed ? ["cargo clippy termina con error"] : []),
    ...(finished ? [] : ["cargo clippy no llegó a cerrar la compilación"]),
  ];
  return [
    measure(
      "C4",
      "Funciones de más de 60 líneas (producción)",
      listed(
        diagnostics,
        (d) => d.code === LONG_FUNCTION && inProduction.has(d.file),
      ),
    ),
    measure(
      "C4",
      "Funciones de más de 60 líneas (pruebas)",
      listed(
        diagnostics,
        (d) => d.code === LONG_FUNCTION && !inProduction.has(d.file),
      ),
    ),
    measure(
      "C6",
      "Diagnósticos de los lints del criterio",
      listed(diagnostics, (d) => CRITERION.has(d.code)),
    ),
    measure("C6", "El Clippy literal del control falla (-D warnings)", status),
    measure(
      "C9",
      "unreachable_pub",
      listed(diagnostics, (d) => d.code === UNREACHABLE),
    ),
  ];
}
