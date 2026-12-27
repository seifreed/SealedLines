// Límites de tamaño que el contrato no expresa, cada uno en su frontera: lo que mide justo el
// límite se lee y un byte más se rechaza, con firmas válidas en los dos casos.
import assert from "node:assert/strict";
import { test } from "node:test";
import { verifyChain } from "../verify.mjs";
import {
  bytes,
  DELIVERY_TYP,
  digestOf,
  fails,
  initialWith,
  newCase,
  parsed,
  receiptClaims,
  RECEIPT_TYP,
  textAt,
} from "./support.mjs";

const REQUEST_LIMIT = 4096;
const HEADER_LIMIT = 1024;
const RECEIPT_LIMIT = 256 * 1024;
const SIGNATURE_LENGTH = 86;

/**
 * Un documento JSON rellenado con blancos finales, que JSON admite, hasta un tamaño en bytes.
 * @param {unknown} value
 * @param {number} size
 */
const padded = (value, size) => Buffer.from(JSON.stringify(value).padEnd(size));

test("límites: una petición ocupa 4096 bytes como mucho, y solo la petición", async () => {
  const { initial, request, grant } = newCase;
  const atLimit = padded(parsed(request), REQUEST_LIMIT);
  assert.equal(atLimit.length, REQUEST_LIMIT);
  assert.equal(
    textAt(await verifyChain(initial, atLimit, grant), 2),
    "Contexto nuevo",
  );
  await assert.rejects(
    verifyChain(initial, padded(parsed(request), REQUEST_LIMIT + 1), grant),
    fails("E_SIZE", 2),
  );
  // El tope es de la petición: una entrega mayor se lee, y una petición mayor se rechaza por
  // su tamaño esté donde esté.
  const large = REQUEST_LIMIT * 4;
  const chain = await verifyChain(
    padded(parsed(initial), large),
    request,
    padded(parsed(grant), large),
  );
  assert.equal(textAt(chain, 2), "Contexto nuevo");
  await assert.rejects(
    verifyChain(padded(parsed(request), REQUEST_LIMIT + 1)),
    fails("E_SIZE", 1),
  );
});

test("límites: la cabecera protegida de una firma ocupa 1024 bytes como mucho", async () => {
  const { first, signEncoded } = newCase;
  const envelope = parsed(newCase.initial);
  const payload = bytes(first).toString("base64url");
  /** @param {number} size Tamaño de la cabecera, en bytes. */
  const withHeader = (size) => {
    const header = padded({ alg: "ES256", typ: DELIVERY_TYP }, size);
    assert.equal(header.length, size);
    return bytes({
      ...envelope,
      delivery: signEncoded(header.toString("base64url"), payload),
    });
  };
  assert.equal(
    textAt(await verifyChain(withHeader(HEADER_LIMIT)), 3),
    "Mensaje nuevo",
  );
  await assert.rejects(
    verifyChain(withHeader(HEADER_LIMIT + 1)),
    fails("E_OUTER_SIGNATURE", 1),
  );
});

/**
 * El recibo del caso nuevo firmado de nuevo con blancos en su contenido, de modo que la JWS
 * compacta mida exactamente `size` caracteres.
 * @param {number} size
 */
function receiptOfSize(size) {
  const claims = receiptClaims(newCase.first.presentation);
  // Un contenido en base64url no puede medir 4k+1 caracteres: un blanco en la cabecera lo evita.
  for (const headerSize of [0, 1, 2]) {
    const header = Buffer.from(
      JSON.stringify({ alg: "ES256", typ: RECEIPT_TYP }) +
        " ".repeat(headerSize),
    ).toString("base64url");
    const room = size - header.length - SIGNATURE_LENGTH - "..".length;
    if (room % 4 === 1) continue;
    const payload = padded(claims, Math.floor((room * 3) / 4));
    const receipt = newCase.signEncoded(header, payload.toString("base64url"));
    assert.equal(receipt.length, size);
    return receipt;
  }
  throw new Error("No hay recibo de ese tamaño");
}

test("límites: el recibo firmado ocupa 256 KiB como mucho", async () => {
  const [, ...disclosures] = newCase.first.presentation.split("~");
  /** @param {number} size */
  const sealing = (size) => {
    const receipt = receiptOfSize(size);
    return initialWith(newCase, {
      ...newCase.first,
      receiptId: digestOf(receipt),
      presentation: [receipt, ...disclosures].join("~"),
    });
  };
  assert.equal(
    textAt(await verifyChain(await sealing(RECEIPT_LIMIT)), 3),
    "Mensaje nuevo",
  );
  await assert.rejects(
    verifyChain(await sealing(RECEIPT_LIMIT + 1)),
    fails("E_SIZE", 1),
  );
});
