import { SdJwtInstance } from "@sd-jwt/core";
import { readDocument } from "./document.mjs";
import { decodeBase64Url, sha256, utf8, utf8Length } from "./encoding.mjs";
import { VerifyError, check, regroup } from "./errors.mjs";
import { isRecord } from "./guards.mjs";
import { verifyJws } from "./jws.mjs";
import {
  MAX_DISCLOSURE_BASE64URL,
  MAX_SALT_BASE64URL,
  MAX_SALT_BYTES,
  MAX_TEXT_BYTES,
  MIN_SALT_BYTES,
} from "./limits.mjs";

/**
 * @import { Validators } from "./contracts.mjs"
 * @import { JwsProfile } from "./jws.mjs"
 * @import { Disclosure, Line, Message } from "./types.mjs"
 */

const SD_HASH_ALGORITHM = "sha-256";
const VISIBLE_CHARACTER = /[^\p{White_Space}]/u;
const FORBIDDEN_CHARACTER = /[\r\0]/;

/**
 * Una revelación descodificada: sal, nombre de posición y mensaje.
 * @param {string} encoded
 * @param {Validators} validators
 * @returns {Disclosure}
 */
function readDisclosure(encoded, validators) {
  try {
    return readDocument(
      validators,
      "disclosure",
      decodeBase64Url(encoded, MAX_DISCLOSURE_BASE64URL, "E_DISCLOSURE"),
    );
  } catch (error) {
    throw regroup("E_DISCLOSURE", error);
  }
}

/**
 * Lee las revelaciones de la presentación: sal canónica de tamaño admitido, texto visible sin
 * caracteres prohibidos y una sola revelación por posición.
 * @param {string[]} encodedDisclosures
 * @param {Validators} validators
 * @returns {Map<string, Message>} Mensaje revelado por nombre de posición.
 */
export function readDisclosures(encodedDisclosures, validators) {
  /** @type {Map<string, Message>} */
  const disclosed = new Map();
  for (const encoded of encodedDisclosures) {
    const [salt, name, message] = readDisclosure(encoded, validators);
    const saltBytes = decodeBase64Url(salt, MAX_SALT_BASE64URL, "E_DISCLOSURE");
    check(
      saltBytes.length >= MIN_SALT_BYTES && saltBytes.length <= MAX_SALT_BYTES,
      "E_DISCLOSURE",
    );
    check(
      utf8Length(message.text) <= MAX_TEXT_BYTES &&
        VISIBLE_CHARACTER.test(message.text) &&
        !FORBIDDEN_CHARACTER.test(message.text) &&
        !disclosed.has(name),
      "E_DISCLOSURE",
    );
    disclosed.set(name, message);
  }
  return disclosed;
}

/**
 * Verificador SD-JWT de la biblioteca, limitado a SHA-256 y a la firma del recibo.
 * @param {JwsProfile<"receipt">} receiptProfile
 * @returns {SdJwtInstance<Record<string, unknown>>}
 */
const sdJwtVerifier = (receiptProfile) =>
  new SdJwtInstance({
    hashAlg: SD_HASH_ALGORITHM,
    hasher: async (data, algorithm) => {
      check(algorithm === SD_HASH_ALGORITHM, "E_SD_JWT");
      return sha256(
        typeof data === "string" ? utf8(data) : new Uint8Array(data),
      );
    },
    verifier: async (data, signature) => {
      try {
        await verifyJws(`${data}.${signature}`, receiptProfile);
        return true;
      } catch {
        return false;
      }
    },
  });

/**
 * Hace que la biblioteca verifique la presentación y reconstruya el recibo con lo revelado.
 * @param {string} presentation
 * @param {JwsProfile<"receipt">} receiptProfile
 * @returns {Promise<Record<string, unknown>>} Declaraciones del recibo ya resueltas.
 */
export async function resolvePresentation(presentation, receiptProfile) {
  try {
    const { payload } =
      await sdJwtVerifier(receiptProfile).verify(presentation);
    return payload;
  } catch (error) {
    throw new VerifyError("E_SD_JWT", { cause: error });
  }
}

/**
 * Línea de una posición revelada: lo que reconstruye la biblioteca es exactamente la revelación leída.
 * @param {Record<string, unknown>} resolved Declaración de la posición ya resuelta.
 * @param {string} name
 * @param {Message} message Revelación leída para esa posición.
 * @param {number} position
 * @returns {Line}
 */
function revealedLine(resolved, name, message, position) {
  check(
    Object.keys(resolved).length === 1 && Object.hasOwn(resolved, name),
    "E_DISCLOSURE",
  );
  const rebuilt = resolved[name];
  check(
    isRecord(rebuilt) &&
      rebuilt.alias === message.alias &&
      rebuilt.text === message.text &&
      Object.keys(rebuilt).length === 2,
    "E_DISCLOSURE",
  );
  return {
    kind: "revealed",
    position,
    alias: message.alias,
    text: message.text,
  };
}

/**
 * Una línea por posición del recibo: revelada con su mensaje, o privada y sin contenido.
 * @param {string[]} names Nombres de posición, en orden.
 * @param {Record<string, unknown>} payload Recibo resuelto por la biblioteca.
 * @param {Map<string, Message>} disclosed Revelaciones leídas, por nombre de posición.
 * @returns {Line[]}
 */
export function linesOf(names, payload, disclosed) {
  return names.map((name, i) => {
    const resolved = payload[name];
    check(isRecord(resolved), "E_SD_JWT");
    const message = disclosed.get(name);
    if (!message) {
      check(Object.keys(resolved).length === 0, "E_DISCLOSURE");
      return { kind: "private", position: i + 1 };
    }
    return revealedLine(resolved, name, message, i + 1);
  });
}

/**
 * Lo revelado coincide, posición por posición, con lo que declara la entrega.
 * @param {Line[]} lines
 * @param {Map<string, Message>} disclosed
 * @param {number[]} slots Posiciones que declara la entrega.
 */
export function checkRevealedSlots(lines, disclosed, slots) {
  const revealed = lines
    .filter((line) => line.kind === "revealed")
    .map((line) => line.position);
  check(
    disclosed.size === slots.length && revealed.join(",") === slots.join(","),
    "E_POSITION",
  );
}
