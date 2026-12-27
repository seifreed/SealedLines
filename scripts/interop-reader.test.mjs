// El lector de la segunda implementación: solo ES256, con la clave del emisor y el tipo pedido.
import assert from "node:assert/strict";
import { generateKeyPairSync, randomBytes, sign } from "node:crypto";
import { test } from "node:test";
import { CompactSign, importJWK } from "jose";
import { DELIVERY_TYPE, RECEIPT_TYPE } from "./interop/format.mjs";
import { createSigner } from "./interop/issuer.mjs";
import { createReader, openDelivery } from "./interop/reader.mjs";
import { sdJwt } from "./interop/sdjwt.mjs";

const INVALID = { message: "Verify Error: Invalid JWT Signature" };
const PAYLOAD = { v: 1, receiptId: "r", slots: [1], presentation: "a~" };

/**
 * Emisor efímero con otra curva: firma entregas y recibos que el formato no admite.
 * @param {"P-256" | "P-384"} namedCurve
 */
async function foreign(namedCurve) {
  const alg = namedCurve === "P-256" ? "ES256" : "ES384";
  const hash = namedCurve === "P-256" ? "sha256" : "sha384";
  const { privateKey, publicKey } = generateKeyPairSync("ec", { namedCurve });
  const issuer = sdJwt({
    signAlg: alg,
    saltGenerator: async () => randomBytes(32).toString("base64url"),
    signer: async (data) =>
      sign(hash, Buffer.from(data), {
        key: privateKey,
        dsaEncoding: "ieee-p1363",
      }).toString("base64url"),
  });
  return {
    key: await importJWK(publicKey.export({ format: "jwk" }), alg),
    receipt: await issuer.issue(
      { v: 1 },
      {},
      { header: { typ: RECEIPT_TYPE } },
    ),
    delivery: await new CompactSign(Buffer.from(JSON.stringify(PAYLOAD)))
      .setProtectedHeader({ alg, typ: DELIVERY_TYPE })
      .sign(privateKey),
  };
}

test("una entrega bien firmada con otro algoritmo no se abre", async () => {
  const admitted = await foreign("P-256");
  assert.deepEqual(await openDelivery(admitted, admitted.key), {
    type: DELIVERY_TYPE,
    payload: PAYLOAD,
  });
  const other = await foreign("P-384");
  await assert.rejects(openDelivery(other, other.key), {
    code: "ERR_JOSE_ALG_NOT_ALLOWED",
  });
});

test("un recibo bien firmado con otro algoritmo, o con otra clave, no se lee", async () => {
  const admitted = await foreign("P-256");
  const read = await createReader(admitted.key).verify(admitted.receipt);
  assert.equal(read.payload.v, 1);
  const other = await foreign("P-384");
  // El fallo es el de la biblioteca: la firma no vale, sin el detalle de `jose`.
  await assert.rejects(createReader(other.key).verify(other.receipt), INVALID);
  const stranger = await importJWK(createSigner().jwk, "ES256");
  await assert.rejects(
    createReader(stranger).verify(admitted.receipt),
    INVALID,
  );
  await assert.rejects(
    createReader(admitted.key, "otro+tipo").verify(admitted.receipt),
    INVALID,
  );
  const typed = createReader(admitted.key, RECEIPT_TYPE);
  assert.equal((await typed.verify(admitted.receipt)).payload.v, 1);
});
