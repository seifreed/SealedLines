// Documentos que el ensayo lee de un archivo o de una firma: se comprueba su forma antes de
// entregarlos con tipo.
import assert from "node:assert/strict";
import { isRecord } from "../lib/json.mjs";

/**
 * Entrega firmada: los campos que el ensayo lee de ella, ya comprobados.
 * @typedef {object} SignedDelivery
 * @property {number} v
 * @property {string} receiptId
 * @property {number[]} slots
 * @property {string} presentation
 * @property {string} [requestId]
 */

/**
 * Sobre de una entrega tal como lo escribe Rust: los campos que el ensayo lee, ya comprobados.
 * La entrega inicial lleva la clave pública del emisor; una ampliación, no.
 * @typedef {object} DeliveryEnvelope
 * @property {string} delivery
 * @property {import("jose").JWK} [key]
 */

/**
 * Sobre de una petición de contexto, con los campos que el ensayo lee ya comprobados.
 * @typedef {object} RequestEnvelope
 * @property {string} receiptId
 * @property {string} requestId
 */

/**
 * Lo que el generador Rust v2 declara que debe verse, ya comprobado.
 * @typedef {object} Expectation
 * @property {string} receiptId
 * @property {number} positions
 * @property {number[]} firstVisible
 * @property {number[]} afterGrantVisible
 */

/**
 * Objeto anidado bajo una reclamación; falla si no lo es.
 * @param {Record<string, unknown>} claims Reclamaciones que lo contienen.
 * @param {string} name Nombre de la reclamación.
 * @returns {Record<string, unknown>} El objeto de esa reclamación.
 */
export function objectAt(claims, name) {
  const value = claims[name];
  assert.ok(isRecord(value), `La reclamación ${name} debe ser un objeto`);
  return value;
}

/**
 * @param {unknown} value
 * @returns {value is SignedDelivery}
 */
export const isSignedDelivery = (value) =>
  isRecord(value) &&
  typeof value.v === "number" &&
  typeof value.receiptId === "string" &&
  typeof value.presentation === "string" &&
  Array.isArray(value.slots) &&
  value.slots.every((slot) => typeof slot === "number") &&
  ["string", "undefined"].includes(typeof value.requestId);

/**
 * @param {unknown} value
 * @returns {value is number[]}
 */
const isNumberList = (value) =>
  Array.isArray(value) && value.every((item) => typeof item === "number");

/**
 * @param {unknown} value
 * @returns {value is DeliveryEnvelope}
 */
const isDeliveryEnvelope = (value) =>
  isRecord(value) &&
  typeof value.delivery === "string" &&
  (value.key === undefined ||
    (isRecord(value.key) && typeof value.key.kty === "string"));

/**
 * @param {unknown} value
 * @returns {value is RequestEnvelope}
 */
const isRequestEnvelope = (value) =>
  isRecord(value) &&
  typeof value.receiptId === "string" &&
  typeof value.requestId === "string";

/**
 * @param {unknown} value
 * @returns {value is Expectation}
 */
const isExpectation = (value) =>
  isRecord(value) &&
  typeof value.receiptId === "string" &&
  typeof value.positions === "number" &&
  isNumberList(value.firstVisible) &&
  isNumberList(value.afterGrantVisible);

/**
 * Lee un documento JSON y comprueba su forma antes de entregarlo con tipo.
 * @template T
 * @param {Buffer} bytes Documento tal como está en el archivo.
 * @param {(value: unknown) => value is T} isShape Guarda de la forma esperada.
 * @param {string} name Qué documento es, para el mensaje si no la cumple.
 * @returns {T} El documento, ya con su forma comprobada.
 */
function parseAs(bytes, isShape, name) {
  /** @type {unknown} */
  const value = JSON.parse(bytes.toString("utf8"));
  assert.ok(isShape(value), `${name} no tiene la forma esperada`);
  return value;
}

/**
 * Sobre de una entrega o de una ampliación.
 * @param {Buffer} bytes Archivo de intercambio.
 * @returns {DeliveryEnvelope} El sobre comprobado.
 */
export const parseDelivery = (bytes) =>
  parseAs(bytes, isDeliveryEnvelope, "El sobre de la entrega");

/**
 * Sobre de una petición de contexto.
 * @param {Buffer} bytes Archivo de intercambio.
 * @returns {RequestEnvelope} El sobre comprobado.
 */
export const parseRequest = (bytes) =>
  parseAs(bytes, isRequestEnvelope, "El sobre de la petición");

/**
 * Lo que el generador Rust v2 declara que debe verse.
 * @param {Buffer} bytes Contenido de `esperado.json`.
 * @returns {Expectation} Lo esperado, comprobado.
 */
export const parseExpectation = (bytes) =>
  parseAs(bytes, isExpectation, "El archivo de lo esperado");

/**
 * Clave pública del emisor de una entrega inicial; falla si el sobre no la lleva.
 * @param {DeliveryEnvelope} envelope Sobre de la entrega inicial.
 * @returns {import("jose").JWK} La clave, como JWK.
 */
export function issuerKey(envelope) {
  assert.ok(envelope.key, "La entrega inicial debe llevar la clave del emisor");
  return envelope.key;
}
