// Material común de las pruebas: contratos fijos, claves efímeras y emisiones nuevas.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import {
  generateKeyPairSync,
  sign,
  randomBytes,
  randomUUID,
  createHash,
} from "node:crypto";
import { CompactSign } from "jose";
import { SdJwtInstance } from "@sd-jwt/core";
import { VerifyError, CODES } from "../verify.mjs";

/**
 * @import { ErrorCode } from "../errors.mjs"
 * @import { ChainResult } from "../types.mjs"
 */

/**
 * Emisor SD-JWT de la biblioteca sobre declaraciones sin esquema.
 * @typedef {SdJwtInstance<Record<string, unknown>>} Issuer
 */

/** Tipos que declara la cabecera de cada firma. Van escritos aquí: son parte del formato. */
export const DELIVERY_TYP = "sealedlines-delivery+jwt";
export const RECEIPT_TYP = "sealedlines+sd-jwt";

/** Carpeta del verificador y de los ejemplos, vistas desde las pruebas. */
export const VERIFY_DIR = new URL("../", import.meta.url);
export const EXAMPLES_DIR = new URL("../../examples/", import.meta.url);

/**
 * Exige el código concreto (y el archivo, si se indica): un rechazo por otro motivo no vale.
 * @param {ErrorCode} code
 * @param {number} [file]
 * @returns {(error: unknown) => true}
 */
export const fails = (code, file) => (error) => {
  assert.ok(error instanceof VerifyError, "debe ser VerifyError");
  assert.ok(CODES.includes(error.code));
  assert.equal(error.code, code);
  if (file !== undefined) assert.equal(error.file, file);
  assert.equal(error.message, "Formato o contexto no válido");
  return true;
};
/**
 * Documento JSON listo para leerse como archivo.
 * @param {unknown} value
 */
export const bytes = (value) => Buffer.from(JSON.stringify(value));
/**
 * Valor de un documento JSON, sin validar.
 * @param {Uint8Array} document
 */
export const parsed = (document) =>
  JSON.parse(Buffer.from(document).toString("utf8"));
/** @param {string} name Ejemplo fijo del formato 1, sin extensión. */
export const fixed = async (name) =>
  readFile(new URL(`interop/${name}.slines`, EXAMPLES_DIR));
export const initial = await fixed("01-inicial");
export const request = await fixed("02-pedir-contexto");
export const grant = await fixed("03-ampliacion");

/**
 * Recibo firmado de una presentación SD-JWT, sin sus revelaciones.
 * @param {string} sdJwt
 */
export function signedReceipt(sdJwt) {
  const [receipt] = sdJwt.split("~");
  assert.ok(receipt, "la presentación empieza por el recibo");
  return receipt;
}

/**
 * Identificador de un recibo: SHA-256 de su parte firmada, sin revelaciones.
 * @param {string} sdJwt
 */
export const receiptIdOf = (sdJwt) =>
  createHash("sha256").update(signedReceipt(sdJwt)).digest("base64url");

/**
 * Declaraciones que firma un recibo, sin validar.
 * @param {string} sdJwt
 */
export function receiptClaims(sdJwt) {
  const [, payload] = signedReceipt(sdJwt).split(".");
  assert.ok(payload, "el recibo es una JWS compacta");
  return parsed(Buffer.from(payload, "base64url"));
}

/**
 * La misma JWS compacta con un bit de la firma cambiado.
 * @param {string} compact
 * @param {number} [byte] Byte de la firma que se altera.
 */
export function withFlippedSignature(compact, byte = 0) {
  const [header, payload, encoded] = compact.split(".");
  assert.ok(header && payload && encoded, "JWS compacta de tres partes");
  const signature = Buffer.from(encoded, "base64url");
  signature.writeUInt8(signature.readUInt8(byte) ^ 1, byte);
  return [header, payload, signature.toString("base64url")].join(".");
}

/**
 * Texto de una posición; `undefined` si la posición es privada o no existe.
 * @param {ChainResult} result
 * @param {number} position Posición, desde 1.
 */
export function textAt(result, position) {
  const line = result.lines[position - 1];
  return line?.kind === "revealed" ? line.text : undefined;
}

/**
 * Clave P-256 efímera con su firmante JWS y su emisor SD-JWT.
 * @param {() => string} [salt] Sal de cada revelación; por defecto, 32 bytes aleatorios.
 */
export function ephemeralIssuer(
  salt = () => randomBytes(32).toString("base64url"),
) {
  const { privateKey, publicKey } = generateKeyPairSync("ec", {
    namedCurve: "P-256",
  });
  /**
   * Firma ES256 de un texto, en base64url.
   * @param {string} data
   */
  const signature = (data) =>
    sign("sha256", Buffer.from(data), {
      key: privateKey,
      dsaEncoding: "ieee-p1363",
    }).toString("base64url");
  /**
   * @param {unknown} value
   * @param {string} [typ]
   */
  const signJws = (value, typ = DELIVERY_TYP) =>
    new CompactSign(bytes(value))
      .setProtectedHeader({ alg: "ES256", typ })
      .sign(privateKey);
  /**
   * JWS compacta con la cabecera y el contenido ya codificados, tal cual: la firma es válida
   * para esos dos textos, sean o no lo que escribiría la biblioteca.
   * @param {string} header
   * @param {string} payload
   */
  const signEncoded = (header, payload) =>
    `${header}.${payload}.${signature(`${header}.${payload}`)}`;
  /** @type {Issuer} */
  const issuer = new SdJwtInstance({
    signAlg: "ES256",
    hashAlg: "sha-256",
    saltGenerator: async () => salt(),
    hasher: async (data) =>
      new Uint8Array(
        createHash("sha256")
          .update(typeof data === "string" ? data : new Uint8Array(data))
          .digest(),
      ),
    signer: async (data) => signature(data),
  });
  const { kty, crv, x, y } = publicKey.export({ format: "jwk" });
  assert.ok(x && y, "la clave pública tiene sus dos coordenadas");
  return { privateKey, signJws, signEncoded, issuer, key: { kty, crv, x, y } };
}

/** Emisor efímero: su clave, su firmante y su emisor SD-JWT. */
/** @typedef {ReturnType<typeof ephemeralIssuer>} Emitter */

/**
 * @param {Issuer} issuer
 * @param {string} text
 */
function issueV1(issuer, text) {
  /** @type {Record<string, unknown>} */
  const claims = {
    v: 1,
    iss: `urn:uuid:${randomUUID()}`,
    n: 3,
    m001: { m001: { alias: "A", text: "PRIVADO_NUEVO_01" } },
    m002: { m002: { alias: "A", text: "Contexto nuevo" } },
    m003: { m003: { alias: "B", text } },
  };
  /** @type {Record<string, object>} */
  const frame = {
    m001: { _sd: ["m001"] },
    m002: { _sd: ["m002"] },
    m003: { _sd: ["m003"] },
  };
  return issuer.issue(claims, frame, { header: { typ: RECEIPT_TYP } });
}

/**
 * Emisión v1 nueva: tres mensajes, el tercero revelado y el segundo como ampliación.
 * @param {string} [text] Texto del mensaje revelado.
 * @param {Emitter} [emitter] Quien la firma; por defecto, una clave nueva. Dos emisiones del
 *   mismo emisor son dos recibos distintos que verifica la misma clave.
 */
export async function fresh(
  text = "Mensaje nuevo",
  emitter = ephemeralIssuer(),
) {
  const { privateKey, signJws, signEncoded, issuer, key } = emitter;
  const full = await issueV1(issuer, text);
  const receiptId = receiptIdOf(full);
  const requestId = randomUUID();
  /**
   * Entrega que revela esas posiciones del recibo.
   * @param {"initial" | "grant"} kind
   * @param {...number} slots
   */
  const make = async (kind, ...slots) => ({
    v: 1,
    kind,
    receiptId,
    slots,
    presentation: await issuer.present(
      full,
      Object.fromEntries(
        slots.map((slot) => [`m00${slot}`, { [`m00${slot}`]: true }]),
      ),
    ),
    ...(kind === "grant" ? { requestId } : {}),
  });
  const first = await make("initial", 3);
  const second = await make("grant", 2);
  return {
    key,
    privateKey,
    signJws,
    signEncoded,
    make,
    receiptId,
    requestId,
    first,
    second,
    initial: bytes({
      v: 1,
      kind: "initial",
      key,
      delivery: await signJws(first),
    }),
    request: bytes({ v: 1, kind: "request", receiptId, requestId, slot: 2 }),
    grant: bytes({ v: 1, kind: "grant", delivery: await signJws(second) }),
  };
}
export const newCase = await fresh();

/** Emisión nueva del formato 1, con sus tres archivos. */
/** @typedef {Awaited<ReturnType<typeof fresh>>} Emission */

/**
 * Archivo inicial de una emisión con otra entrega, firmada por su misma clave: la firma exterior
 * es válida y lo que se prueba es el contenido.
 * @param {Pick<Emission, "key" | "signJws">} emission
 * @param {object} delivery
 */
export const initialWith = async ({ key, signJws }, delivery) =>
  bytes({ v: 1, kind: "initial", key, delivery: await signJws(delivery) });

/**
 * Archivo de ampliación con una entrega firmada por la clave de una emisión.
 * @param {Pick<Emission, "signJws">} emission
 * @param {object} delivery
 */
export const grantWith = async ({ signJws }, delivery) =>
  bytes({ v: 1, kind: "grant", delivery: await signJws(delivery) });

const BASE64URL =
  "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
const BITS_PER_CHARACTER = 6;
const BITS_PER_BYTE = 8;

/**
 * El mismo base64url con un bit sobrante del último carácter a 1: descodifica a los mismos
 * bytes, pero no es la forma canónica de escribirlos.
 * @param {string} encoded Texto canónico cuyo tamaño deja bits sobrantes.
 */
export function withSpareBit(encoded) {
  assert.notEqual(
    (encoded.length * BITS_PER_CHARACTER) % BITS_PER_BYTE,
    0,
    "el último carácter no tiene bits sobrantes",
  );
  const last = BASE64URL.indexOf(encoded.slice(-1));
  assert.equal(last % 2, 0, "el texto de partida debe ser canónico");
  const loose = encoded.slice(0, -1) + BASE64URL[last + 1];
  assert.deepEqual(
    Buffer.from(loose, "base64url"),
    Buffer.from(encoded, "base64url"),
  );
  return loose;
}

/**
 * Resumen SHA-256 de un texto en base64url: el de una revelación o el de un recibo.
 * @param {string} text
 */
export const digestOf = (text) =>
  createHash("sha256").update(text).digest("base64url");

/**
 * Recibo hecho a mano.
 * @typedef {object} Handmade
 * @property {Record<string, unknown>} positions Declaraciones de posición, tal cual.
 * @property {string[]} disclosures Revelaciones ya codificadas, tal cual.
 * @property {unknown[]} slots Posiciones que declara la entrega.
 * @property {Record<string, unknown>} [claims] Declaraciones fijas que se cambian o añaden.
 */

/**
 * Archivo inicial con un recibo hecho a mano y sus dos firmas válidas: lo que se prueba es lo
 * que el recibo, las revelaciones o la entrega llevan escrito, no cómo lo escribe la biblioteca.
 * @param {Pick<Emission, "key" | "signJws">} emission
 * @param {Handmade} handmade
 */
export async function handmadeInitial(emission, handmade) {
  const { positions, disclosures, slots, claims = {} } = handmade;
  const receipt = await emission.signJws(
    {
      v: 1,
      iss: `urn:uuid:${randomUUID()}`,
      n: Object.keys(positions).length,
      _sd_alg: "sha-256",
      ...positions,
      ...claims,
    },
    RECEIPT_TYP,
  );
  return initialWith(emission, {
    v: 1,
    kind: "initial",
    receiptId: digestOf(receipt),
    slots,
    presentation: [receipt, ...disclosures, ""].join("~"),
  });
}

/**
 * Revelación codificada de un mensaje, con una sal nueva de 32 bytes salvo que se indique otra.
 * @param {string} name Nombre de la posición que dice revelar.
 * @param {object} message
 * @param {string} [salt]
 */
export const disclosureOf = (
  name,
  message,
  salt = randomBytes(32).toString("base64url"),
) => bytes([salt, name, message]).toString("base64url");

/** Declaración de una posición del recibo con el resumen de esa revelación, o de ninguna. */
export const sealed = (disclosure = randomBytes(32).toString("base64url")) => ({
  _sd: [digestOf(disclosure)],
});
