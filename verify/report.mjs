// Informe que imprime la línea de órdenes. No depende de Node: solo compone el texto.
import { shown } from "./display.mjs";

/** @import { ChainResult, Comparison, Line } from "./types.mjs" */

const TOOL = "SealedLines Verify";
const SCOPE =
  "Coherencia con el tramo firmado. No acredita autoría, identidad humana, origen ni chat completo. El par petición/respuesta se audita sin importarlo como estado local del visor.";
const PADDING_NOTICE =
  "Formato 2: el número de posiciones es un cubo fijo y una posición privada puede ser relleno sin mensaje. No indica cuántos mensajes tiene el tramo.";
/**
 * Cómo se escribe cada cotejo en el informe.
 * @type {Readonly<Record<Comparison, string>>}
 */
const COMPARISONS = {
  pending: "pendiente",
  matched: "identificador coincidente",
};
const JSON_INDENT = 2;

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
 * Valor que se escribe: en todo valor de texto, los caracteres señalados van por su nombre
 * `U+XXXX`. Las claves, los números y la estructura no pasan por aquí o no cambian.
 * @param {string} _key
 * @param {unknown} value
 * @returns {unknown}
 */
const written = (_key, value) =>
  typeof value === "string" ? shown(value) : value;

/**
 * Informe que se imprime: el resultado, su alcance y, en el formato 2, el aviso de relleno.
 * La sustitución se hace en los valores antes de escribir el JSON, no sobre el JSON escrito:
 * así los controles C0 salen también como `U+XXXX` y no como escapes de JSON. El documento es
 * JSON válido y solo lleva ASCII fuera de las letras del propio texto; el valor que se obtiene
 * al analizarlo lleva el nombre del carácter, no el carácter.
 * @param {ChainResult} result
 * @param {boolean} show
 * @returns {string}
 */
export function report(result, show) {
  const summary = {
    herramienta: TOOL,
    format: result.format,
    receipt_id: result.receipt_id,
    comparison: COMPARISONS[result.comparison],
    lines: result.lines.map((line) => visible(line, show)),
    alcance: SCOPE,
    ...(result.format === 2 && { relleno: PADDING_NOTICE }),
  };
  return JSON.stringify(summary, written, JSON_INDENT);
}
