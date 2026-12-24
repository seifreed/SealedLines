// Adaptador de Node: línea de órdenes del verificador.
import { escapeUnsafe } from "./display.mjs";
import { diagnosis } from "./errors.mjs";
import { readChainFiles } from "./files.mjs";
import { readInput } from "./input.mjs";

/**
 * @import { ErrorCode, FileIndex } from "./errors.mjs"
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
const JSON_INDENT = 2;
const OPTION_PREFIX = "--";
/** Opciones de la orden. Ninguna puede ocupar el lugar del valor de `--receipt-id`. */
const SHOW_TEXT = "--show-text";
const HELP = "--help";
const RECEIPT_ID = "--receipt-id";
const OPTIONS = [SHOW_TEXT, HELP, RECEIPT_ID];

/**
 * Única línea de error: texto constante, código estable e índice de archivo. Nunca incluye
 * contenido de los archivos, argumentos, rutas ni mensajes de bibliotecas.
 * @param {ErrorCode} code
 * @param {FileIndex | null} [file]
 */
function fail(code, file = null) {
  const where = file === null ? "" : `, archivo ${file}`;
  console.error(
    `No se pudo verificar (${code}${where}). No se muestra contenido.`,
  );
  process.exitCode = EXIT_REJECTED;
}

/**
 * Valor de `--receipt-id`: el argumento siguiente, que así deja de leerse como opción o archivo.
 * Una referencia es base64url y puede empezar por «--»: solo se rechazan las opciones de la
 * orden, porque ahí lo que falta es el valor.
 * @param {Iterator<string, undefined>} pending Argumentos que quedan por leer.
 * @returns {string | null} `null` si no hay valor.
 */
function referenceAfter(pending) {
  const value = pending.next().value;
  return !value || OPTIONS.includes(value) ? null : value;
}

/**
 * Interpreta la línea de órdenes.
 * @param {string[]} args
 * @returns {Options | null} `null` ante cualquier uso incorrecto: opción desconocida,
 *   `--receipt-id` repetido, sin valor o seguido de otra opción de la orden, o un número de
 *   archivos distinto de uno o tres.
 */
function parse(args) {
  /** @type {Options} */
  const options = { show: false, expected: null, help: false, files: [] };
  const pending = args.values();
  for (const arg of pending) {
    if (arg === SHOW_TEXT) options.show = true;
    else if (arg === HELP) options.help = true;
    else if (arg === RECEIPT_ID) {
      const value = referenceAfter(pending);
      if (options.expected !== null || value === null) return null;
      options.expected = value;
    } else if (arg.startsWith(OPTION_PREFIX)) return null;
    else options.files.push(arg);
  }
  const counted = options.help || FILE_COUNTS.includes(options.files.length);
  return counted ? options : null;
}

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
  // `JSON.stringify` solo escapa C0: se escapan además los caracteres de `display.mjs`, que
  // alterarían un terminal. Fuera de las cadenas el JSON es ASCII, así que el documento sigue
  // siendo válido y se recupera el mismo texto al analizarlo.
  return escapeUnsafe(JSON.stringify(summary, null, JSON_INDENT));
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
    const { initial, request, grant } = await readChainFiles(
      options.files,
      readInput,
    );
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
