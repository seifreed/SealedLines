import { CODES, VerifyError } from "./errors.mjs";
import { InputError, inputs } from "./input.mjs";

/**
 * @import { ErrorCode } from "./errors.mjs"
 * @import { ChainResult, Line } from "./types.mjs"
 */

/**
 * Línea de órdenes ya interpretada.
 * @typedef {object} Options
 * @property {boolean} show Mostrar alias y texto de las posiciones reveladas.
 * @property {string | null} expected Referencia del recibo indicada con `--receipt-id`.
 * @property {boolean} help
 * @property {string[]} files Rutas en orden: inicial, petición, ampliación.
 */

const USAGE =
  "Uso: node verify/cli.mjs inicial.slines [peticion.slines ampliacion.slines] [--receipt-id IDENTIFICADOR] [--show-text] [--help]";
const TOOL = "SealedLines Verify";
const SCOPE =
  "Coherencia con el tramo firmado. No acredita autoría, identidad humana, origen ni chat completo. El par petición/respuesta se audita sin importarlo como estado local del visor.";
const PADDING_NOTICE =
  "Formato 2: el número de posiciones es un cubo fijo y una posición privada puede ser relleno sin mensaje. No indica cuántos mensajes tiene el tramo.";
const EXIT_REJECTED = 1;
const EXIT_USAGE = 2;
/** Una inicial sola o el trío inicial, petición y ampliación. */
const FILE_COUNTS = [1, 3];
/** @type {readonly number[]} */
const FILE_INDEXES = [1, 2, 3];
const JSON_INDENT = 2;
const OPTION_PREFIX = "--";

/**
 * Única línea de error: texto constante, código estable e índice de archivo. Nunca incluye
 * contenido de los archivos, argumentos, rutas ni mensajes de bibliotecas.
 * @param {ErrorCode} code
 * @param {number | null} [file]
 */
function fail(code, file = null) {
  const where =
    file !== null && FILE_INDEXES.includes(file) ? `, archivo ${file}` : "";
  console.error(
    `No se pudo verificar (${code}${where}). No se muestra contenido.`,
  );
  process.exitCode = EXIT_REJECTED;
}

/**
 * Interpreta la línea de órdenes.
 * @param {string[]} args
 * @returns {Options | null} `null` ante cualquier uso incorrecto: opción desconocida,
 *   `--receipt-id` repetido o sin valor, o un número de archivos distinto de uno o tres.
 */
function parse(args) {
  /** @type {Options} */
  const options = { show: false, expected: null, help: false, files: [] };
  const pending = args.values();
  for (const arg of pending) {
    if (arg === "--show-text") options.show = true;
    else if (arg === "--help") options.help = true;
    else if (arg === "--receipt-id") {
      // El valor es el argumento siguiente, que así deja de leerse como opción o archivo.
      const value = pending.next().value;
      if (options.expected !== null || !value) return null;
      options.expected = value;
    } else if (arg.startsWith(OPTION_PREFIX)) return null;
    else options.files.push(arg);
  }
  const counted = options.help || FILE_COUNTS.includes(options.files.length);
  return counted ? options : null;
}

/**
 * JSON.stringify solo escapa C0. Se escapan además DEL, C1 (incluido el CSI de 8 bits), los
 * separadores de línea Unicode, las marcas y controles bidireccionales y U+FEFF, que alterarían
 * un terminal. Fuera de las cadenas el JSON es ASCII, así que el documento sigue siendo válido
 * y se recupera el mismo texto al analizarlo.
 * @param {string} json
 * @returns {string}
 */
const terminalSafe = (json) =>
  json.replace(
    /[\u007f-\u009f\u061c\u200e\u200f\u2028-\u202e\u2066-\u2069\ufeff]/g,
    (c) => `\\u${c.charCodeAt(0).toString(16).padStart(4, "0")}`,
  );

/**
 * Una línea sin alias ni texto, salvo que se haya autorizado mostrarlos.
 * @param {Line} line
 * @param {boolean} show
 */
const visible = (line, show) =>
  line.kind === "revealed" && !show
    ? { kind: line.kind, position: line.position }
    : line;

/**
 * Informe que se imprime: el resultado, su alcance y, en el formato 2, el aviso de relleno.
 * @param {ChainResult} result
 * @param {boolean} show
 * @returns {string}
 */
function report(result, show) {
  const summary = {
    herramienta: TOOL,
    ...result,
    lines: result.lines.map((line) => visible(line, show)),
    alcance: SCOPE,
    ...(result.format === 2 && { relleno: PADDING_NOTICE }),
  };
  return terminalSafe(JSON.stringify(summary, null, JSON_INDENT));
}

/**
 * Código y archivo que se comunican por un fallo. Solo un `VerifyError` con código conocido
 * se muestra tal cual; lo demás es un fallo interno sin archivo.
 * @param {unknown} error
 * @returns {{ code: ErrorCode, file: number | null }}
 */
function diagnosis(error) {
  const failedInput = error instanceof InputError;
  const source = failedInput ? error.cause : error;
  if (!(source instanceof VerifyError && CODES.includes(source.code)))
    return { code: "E_INTERNAL", file: null };
  return { code: source.code, file: failedInput ? error.file : source.file };
}

/**
 * Importación diferida: sin dependencias instaladas se informa con un código, no con una traza.
 * @returns {Promise<typeof import("./verify.mjs") | null>} `null` si ya se informó del fallo.
 */
async function loadVerifier() {
  try {
    return await import("./verify.mjs");
  } catch (error) {
    const missing =
      error instanceof Error &&
      "code" in error &&
      error.code === "ERR_MODULE_NOT_FOUND";
    fail(missing ? "E_DEPENDENCIES" : "E_INTERNAL");
    return null;
  }
}

/**
 * Lee los archivos, verifica la cadena e imprime el informe o la línea de error.
 * @param {Options} options
 */
async function run(options) {
  const verifier = await loadVerifier();
  if (!verifier) return;
  try {
    const [initial, request = null, grant = null] = await inputs(options.files);
    if (!initial) throw new VerifyError("E_USAGE");
    const result = await verifier.verifyChain(
      initial,
      request,
      grant,
      options.expected,
    );
    console.log(report(result, options.show));
  } catch (error) {
    const { code, file } = diagnosis(error);
    fail(code, file);
  }
}

async function main() {
  const options = parse(process.argv.slice(2));
  if (!options) {
    console.error(USAGE);
    process.exitCode = EXIT_USAGE;
    return;
  }
  if (options.help) {
    console.log(USAGE);
    return;
  }
  await run(options);
}

await main();
