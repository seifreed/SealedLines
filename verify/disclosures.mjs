import { SdJwtInstance } from "@sd-jwt/core";
import { readDocument } from "./document.mjs";
import { decodeBase64Url, sha256, utf8, utf8Length } from "./encoding.mjs";
import { VerifyError, check, regroup } from "./errors.mjs";
import { verifyJws } from "./jws.mjs";
import {
  MAX_DISCLOSURE_BASE64URL,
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
  check(encoded.length <= MAX_DISCLOSURE_BASE64URL, "E_DISCLOSURE");
  const bytes = decodeBase64Url(encoded, "E_DISCLOSURE");
  try {
    return readDocument(validators, "disclosure", bytes);
  } catch (error) {
    throw regroup("E_DISCLOSURE", error);
  }
}

/**
 * Texto que puede llevar un mensaje revelado: cabe en su límite medido en bytes, tiene algo
 * visible y no lleva retorno de carro ni carácter nulo. Son las reglas del núcleo Rust
 * (`crates/protocol/src/document/disclosure.rs`), que el contrato no expresa.
 * @param {string} text
 * @returns {boolean}
 */
const isAdmittedText = (text) =>
  utf8Length(text) <= MAX_TEXT_BYTES &&
  VISIBLE_CHARACTER.test(text) &&
  !FORBIDDEN_CHARACTER.test(text);

/**
 * Lee las revelaciones de la presentación: sal canónica de tamaño admitido, texto admitido y
 * una sola revelación por posición.
 * @param {string[]} encodedDisclosures
 * @param {Validators} validators
 * @returns {Map<string, Message>} Mensaje revelado por nombre de posición.
 */
export function readDisclosures(encodedDisclosures, validators) {
  /** @type {Map<string, Message>} */
  const disclosed = new Map();
  for (const encoded of encodedDisclosures) {
    const [salt, name, message] = readDisclosure(encoded, validators);
    const saltBytes = decodeBase64Url(salt, "E_DISCLOSURE").length;
    check(
      saltBytes >= MIN_SALT_BYTES && saltBytes <= MAX_SALT_BYTES,
      "E_DISCLOSURE",
    );
    check(isAdmittedText(message.text) && !disclosed.has(name), "E_DISCLOSURE");
    disclosed.set(name, message);
  }
  return disclosed;
}

/**
 * Verificador SD-JWT de la biblioteca, limitado a SHA-256 y a la firma del recibo. La firma la
 * verifica el mismo paso que el resto de la cadena; si falla, la biblioteca rechaza la
 * presentación.
 * @param {JwsProfile<"receipt">} receiptProfile
 * @returns {SdJwtInstance<Record<string, unknown>>}
 */
const sdJwtVerifier = (receiptProfile) =>
  new SdJwtInstance({
    hasher: async (data, algorithm) => {
      // Lo que se lance aquí lo recoge la biblioteca y acaba en el rechazo de la presentación.
      if (algorithm !== SD_HASH_ALGORITHM) throw new TypeError();
      return sha256(
        typeof data === "string" ? utf8(data) : new Uint8Array(data),
      );
    },
    verifier: async (data, signature) => {
      await verifyJws(`${data}.${signature}`, receiptProfile);
      return true;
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

/** Cómo se escribe una posición del recibo en la que la biblioteca no ha reconstruido nada. */
const NOTHING = "{}";

/**
 * Una línea por posición del recibo: revelada con su mensaje, o privada y sin contenido. Lo que
 * la biblioteca reconstruye en cada posición, escrito como JSON, es exactamente lo leído: la
 * revelación de esa posición bajo su nombre, o nada. Una revelación cuyo resumen el recibo selló
 * en otra posición no llega así a enseñarse en la suya.
 * @param {string[]} names Nombres de posición, en orden.
 * @param {Record<string, unknown>} payload Recibo resuelto por la biblioteca.
 * @param {Map<string, Message>} disclosed Revelaciones leídas, por nombre de posición.
 * @returns {Line[]}
 */
export function linesOf(names, payload, disclosed) {
  return names.map((name, i) => {
    const position = i + 1;
    const rebuilt = JSON.stringify(payload[name]);
    const message = disclosed.get(name);
    if (message === undefined) {
      check(rebuilt === NOTHING, "E_DISCLOSURE");
      return { kind: "private", position };
    }
    check(rebuilt === JSON.stringify({ [name]: message }), "E_DISCLOSURE");
    return {
      kind: "revealed",
      position,
      alias: message.alias,
      text: message.text,
    };
  });
}

/**
 * Lo revelado es, posición por posición y en su orden, lo que declara la entrega. Como las
 * posiciones reveladas son del recibo y van en orden creciente, las declaradas también: fuera de
 * rango, repetidas o desordenadas se rechazan aquí. Y no hay revelación que quede fuera: cada
 * una está en la posición de su nombre o `linesOf` ya ha rechazado la entrega.
 * @param {Line[]} lines
 * @param {number[]} slots Posiciones que declara la entrega.
 */
export function checkRevealedSlots(lines, slots) {
  const revealed = lines
    .filter((line) => line.kind === "revealed")
    .map((line) => line.position);
  check(
    revealed.length === slots.length &&
      revealed.every((position, i) => position === slots[i]),
    "E_POSITION",
  );
}
