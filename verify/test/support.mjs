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

/** Carpeta del verificador y de los ejemplos, vistas desde las pruebas. */
export const VERIFY_DIR = new URL("../", import.meta.url);
export const EXAMPLES_DIR = new URL("../../examples/", import.meta.url);

// Exige el código concreto (y el archivo, si se indica): un rechazo por otro motivo no vale.
export const fails = (code, file) => (error) => {
  assert.ok(error instanceof VerifyError, "debe ser VerifyError");
  assert.ok(CODES.includes(error.code));
  assert.equal(error.code, code);
  if (file !== undefined) assert.equal(error.file, file);
  assert.equal(error.message, "Formato o contexto no válido");
  return true;
};
export const bytes = (value) => Buffer.from(JSON.stringify(value));
export const fixed = async (name) =>
  readFile(new URL(`interop/${name}.slines`, EXAMPLES_DIR));
export const initial = await fixed("01-inicial");
export const request = await fixed("02-pedir-contexto");
export const grant = await fixed("03-ampliacion");

/** Identificador de un recibo: SHA-256 de su parte firmada, sin revelaciones. */
export const receiptIdOf = (sdJwt) =>
  createHash("sha256").update(sdJwt.split("~")[0]).digest("base64url");

/** Clave P-256 efímera con su firmante JWS y su emisor SD-JWT. */
export function ephemeralIssuer() {
  const { privateKey, publicKey } = generateKeyPairSync("ec", {
    namedCurve: "P-256",
  });
  const signJws = (value, typ = "sealedlines-delivery+jwt") =>
    new CompactSign(bytes(value))
      .setProtectedHeader({ alg: "ES256", typ })
      .sign(privateKey);
  const issuer = new SdJwtInstance({
    signAlg: "ES256",
    hashAlg: "sha-256",
    saltGenerator: async () => randomBytes(32).toString("base64url"),
    hasher: async (data) =>
      new Uint8Array(createHash("sha256").update(data).digest()),
    signer: async (data) =>
      sign("sha256", Buffer.from(data), {
        key: privateKey,
        dsaEncoding: "ieee-p1363",
      }).toString("base64url"),
  });
  const { kty, crv, x, y } = publicKey.export({ format: "jwk" });
  return { privateKey, signJws, issuer, key: { kty, crv, x, y } };
}

const issueV1 = (issuer, text) =>
  issuer.issue(
    {
      v: 1,
      iss: `urn:uuid:${randomUUID()}`,
      n: 3,
      m001: { m001: { alias: "A", text: "PRIVADO_NUEVO_01" } },
      m002: { m002: { alias: "A", text: "Contexto nuevo" } },
      m003: { m003: { alias: "B", text } },
    },
    {
      m001: { _sd: ["m001"] },
      m002: { _sd: ["m002"] },
      m003: { _sd: ["m003"] },
    },
    { header: { typ: "sealedlines+sd-jwt" } },
  );

/** Emisión v1 nueva: tres mensajes, el tercero revelado y el segundo como ampliación. */
export async function fresh(text = "Mensaje nuevo") {
  const { privateKey, signJws, issuer, key } = ephemeralIssuer();
  const full = await issueV1(issuer, text);
  const receiptId = receiptIdOf(full);
  const requestId = randomUUID();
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
