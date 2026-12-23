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

/** Clave P-256 efímera con su firmante JWS y su emisor SD-JWT. */
export function ephemeralIssuer() {
  const { privateKey, publicKey } = generateKeyPairSync("ec", {
    namedCurve: "P-256",
  });
  /**
   * @param {unknown} value
   * @param {string} [typ]
   */
  const signJws = (value, typ = "sealedlines-delivery+jwt") =>
    new CompactSign(bytes(value))
      .setProtectedHeader({ alg: "ES256", typ })
      .sign(privateKey);
  /** @type {Issuer} */
  const issuer = new SdJwtInstance({
    signAlg: "ES256",
    hashAlg: "sha-256",
    saltGenerator: async () => randomBytes(32).toString("base64url"),
    hasher: async (data) =>
      new Uint8Array(
        createHash("sha256")
          .update(typeof data === "string" ? data : new Uint8Array(data))
          .digest(),
      ),
    signer: async (data) =>
      sign("sha256", Buffer.from(data), {
        key: privateKey,
        dsaEncoding: "ieee-p1363",
      }).toString("base64url"),
  });
  const { kty, crv, x, y } = publicKey.export({ format: "jwk" });
  return { privateKey, signJws, issuer, key: { kty, crv, x, y } };
}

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
  return issuer.issue(claims, frame, {
    header: { typ: "sealedlines+sd-jwt" },
  });
}

/**
 * Emisión v1 nueva: tres mensajes, el tercero revelado y el segundo como ampliación.
 * @param {string} [text] Texto del mensaje revelado.
 */
export async function fresh(text = "Mensaje nuevo") {
  const { privateKey, signJws, issuer, key } = ephemeralIssuer();
  const full = await issueV1(issuer, text);
  const receiptId = receiptIdOf(full);
  const requestId = randomUUID();
  /**
   * @param {"initial" | "grant"} kind
   * @param {number} slot
   */
  const make = async (kind, slot) => ({
    v: 1,
    kind,
    receiptId,
    slots: [slot],
    presentation: await issuer.present(full, {
      [`m00${slot}`]: { [`m00${slot}`]: true },
    }),
    ...(kind === "grant" ? { requestId } : {}),
  });
  const first = await make("initial", 3);
  const second = await make("grant", 2);
  return {
    key,
    privateKey,
    signJws,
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
