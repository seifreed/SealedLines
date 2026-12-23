import { verifyChain } from "../verify/verify.mjs";
import assert from "node:assert/strict";
import {
  createHash,
  generateKeyPairSync,
  sign,
  randomBytes,
  randomUUID,
} from "node:crypto";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { spawnSync } from "node:child_process";
import { importJWK, compactVerify, CompactSign } from "jose";
import { SdJwtInstance } from "@sd-jwt/core";

const directory = await mkdtemp(join(tmpdir(), "sealedlines-interop-"));
// La salida de cargo se captura para no ensuciar un ensayo correcto; si falla, se muestra entera
// junto al motivo, que de otro modo se perdería tras la aserción.
function cargo(args, options, expectation) {
  const result = spawnSync("cargo", args, { encoding: "utf8", ...options });
  if (result.status !== 0) {
    process.stderr.write(result.stdout ?? "");
    process.stderr.write(result.stderr ?? "");
    const reason =
      result.error?.code ??
      (result.signal ? `señal ${result.signal}` : `estado ${result.status}`);
    console.error(`Falló cargo ${args[0]} (${reason}).`);
  }
  assert.equal(result.status, 0, expectation);
}
try {
  cargo(
    [
      "run",
      "--locked",
      "--quiet",
      "-p",
      "sealedlines-protocol",
      "--example",
      "interop_generate",
      "--",
      directory,
    ],
    {},
    "El generador Rust debe completar el ensayo",
  );
  const read = async (name) =>
    JSON.parse(await readFile(join(directory, name), "utf8"));
  const initial = await read("initial.slines"),
    grant = await read("grant.slines"),
    request = await read("request.slines");
  const independent = await verifyChain(
    Buffer.from(JSON.stringify(initial)),
    Buffer.from(JSON.stringify(request)),
    Buffer.from(JSON.stringify(grant)),
  );
  assert.equal(independent.lines[0].kind, "private");
  assert.equal(independent.lines[1].text, "Contexto sintético interop");
  const key = await importJWK(initial.key, "ES256");
  const outer = async (envelope) => {
    const result = await compactVerify(envelope.delivery, key, {
      algorithms: ["ES256"],
    });
    assert.equal(result.protectedHeader.typ, "sealedlines-delivery+jwt");
    return JSON.parse(Buffer.from(result.payload).toString("utf8"));
  };
  const first = await outer(initial),
    second = await outer(grant);
  assert.deepEqual(first.slots, [3]);
  assert.deepEqual(second.slots, [2]);
  assert.equal(second.requestId, request.requestId);
  assert.equal(second.receiptId, request.receiptId);
  const receipt = first.presentation.split("~")[0];
  assert.equal(receipt, second.presentation.split("~")[0]);
  assert.equal(
    createHash("sha256").update(receipt, "ascii").digest("base64url"),
    first.receiptId,
  );
  const sdjwt = new SdJwtInstance({
    hasher: async (data, algorithm) =>
      new Uint8Array(
        createHash(algorithm.replace("-", "")).update(data).digest(),
      ),
    hashAlg: "sha-256",
    verifier: async (data, signature) => {
      try {
        const result = await compactVerify(`${data}.${signature}`, key, {
          algorithms: ["ES256"],
        });
        return result.protectedHeader.typ === "sealedlines+sd-jwt";
      } catch {
        return false;
      }
    },
  });
  for (const [delivery, slot, expected] of [
    [first, 3, "Mensaje sintético interop"],
    [second, 2, "Contexto sintético interop"],
  ]) {
    const { payload } = await sdjwt.verify(delivery.presentation);
    assert.equal(payload[`m00${slot}`][`m00${slot}`].text, expected);
    assert.equal(Object.keys(payload.m001).length, 0);
    assert.ok(!JSON.stringify(payload).includes("PRIVADO_INTEROP_01"));
  }
  const { privateKey, publicKey } = generateKeyPairSync("ec", {
    namedCurve: "P-256",
  });
  const issuer = new SdJwtInstance({
    signAlg: "ES256",
    hashAlg: "sha-256",
    hasher: async (data, algorithm) =>
      new Uint8Array(
        createHash(algorithm.replace("-", "")).update(data).digest(),
      ),
    saltGenerator: async () => randomBytes(32).toString("base64url"),
    signer: async (data) =>
      sign("sha256", Buffer.from(data), {
        key: privateKey,
        dsaEncoding: "ieee-p1363",
      }).toString("base64url"),
  });
  const claims = { v: 1, iss: `urn:uuid:${randomUUID()}`, n: 3 };
  const frame = {};
  for (let i = 1; i <= 3; i++) {
    const name = `m00${i}`;
    claims[name] = {
      [name]: { alias: "A", text: `Mensaje ficticio de Node ${i}` },
    };
    frame[name] = { _sd: [name] };
  }
  const full = await issuer.issue(claims, frame, {
    header: { typ: "sealedlines+sd-jwt" },
  });
  const receiptId = createHash("sha256")
    .update(full.split("~")[0], "ascii")
    .digest("base64url");
  const requestId = randomUUID();
  const makeDelivery = async (kind, slot) => {
    const name = `m00${slot}`;
    const presentation = await issuer.present(full, {
      [name]: { [name]: true },
    });
    const payload = { v: 1, kind, receiptId, slots: [slot], presentation };
    if (kind === "grant") payload.requestId = requestId;
    return new CompactSign(Buffer.from(JSON.stringify(payload)))
      .setProtectedHeader({ alg: "ES256", typ: "sealedlines-delivery+jwt" })
      .sign(privateKey);
  };
  const { kty, crv, x, y } = publicKey.export({ format: "jwk" });
  await writeFile(
    join(directory, "initial.slines"),
    JSON.stringify({
      v: 1,
      kind: "initial",
      key: { kty, crv, x, y },
      delivery: await makeDelivery("initial", 3),
    }),
  );
  await writeFile(
    join(directory, "request.slines"),
    JSON.stringify({ v: 1, kind: "request", receiptId, requestId, slot: 2 }),
  );
  await writeFile(
    join(directory, "grant.slines"),
    JSON.stringify({
      v: 1,
      kind: "grant",
      delivery: await makeDelivery("grant", 2),
    }),
  );
  cargo(
    [
      "test",
      "--locked",
      "-p",
      "sealedlines-protocol",
      "interop_cross_platform",
      "--",
      "--ignored",
    ],
    { env: { ...process.env, SEALEDLINES_INTEROP_DIR: directory } },
    "Rust debe aceptar la emisión nueva de la segunda implementación",
  );
  console.log(
    "Interoperabilidad de ida y vuelta Rust ↔ Identity Common TS: firmas, recibo estable y selección exacta comprobados.",
  );

  // ---- Formato 2: recibo rellenado hasta un cubo con resúmenes señuelo ----
  const rustV2 = join(directory, "v2");
  await mkdir(rustV2);
  cargo(
    [
      "run",
      "--locked",
      "--quiet",
      "-p",
      "sealedlines-protocol",
      "--example",
      "interop_generate_v2",
      "--",
      rustV2,
    ],
    {},
    "El generador Rust v2 debe completar el ensayo",
  );
  const bytesOf = (name) => readFile(join(rustV2, name));
  const expected = JSON.parse(await bytesOf("esperado.json"));
  const initialV2 = await bytesOf("01-inicial.slines");
  const checked = await verifyChain(
    initialV2,
    await bytesOf("02-pedir-contexto.slines"),
    await bytesOf("03-ampliacion.slines"),
  );
  const visible = (lines) =>
    lines.filter((l) => l.kind === "revealed").map((l) => l.position);
  assert.equal(checked.format, 2);
  assert.equal(checked.receipt_id, expected.receiptId);
  assert.equal(checked.lines.length, expected.positions);
  assert.deepEqual(visible(checked.lines), expected.afterGrantVisible);
  assert.deepEqual(
    visible((await verifyChain(initialV2)).lines),
    expected.firstVisible,
  );
  assert.ok(!JSON.stringify(checked).includes("PRIVADO_INTEROP_01"));
  // La biblioteca TS, sin el verificador propio: dieciséis posiciones, una revelada, y ni el
  // mensaje real retenido ni el relleno se distinguen (ambos quedan como objeto vacío).
  const envelopeV2 = JSON.parse(initialV2.toString("utf8"));
  const keyV2 = await importJWK(envelopeV2.key, "ES256");
  const signedV2 = JSON.parse(
    Buffer.from(
      (
        await compactVerify(envelopeV2.delivery, keyV2, {
          algorithms: ["ES256"],
        })
      ).payload,
    ).toString("utf8"),
  );
  assert.equal(signedV2.v, 2);
  const readerV2 = new SdJwtInstance({
    hasher: async (data, algorithm) =>
      new Uint8Array(
        createHash(algorithm.replace("-", "")).update(data).digest(),
      ),
    hashAlg: "sha-256",
    verifier: async (data, signature) => {
      try {
        await compactVerify(`${data}.${signature}`, keyV2, {
          algorithms: ["ES256"],
        });
        return true;
      } catch {
        return false;
      }
    },
  });
  const resolved = (await readerV2.verify(signedV2.presentation)).payload;
  assert.equal(resolved.v, 2);
  assert.equal(resolved.n, 16);
  const slotName = (slot) => `m${String(slot).padStart(3, "0")}`;
  for (let slot = 1; slot <= 16; slot++)
    assert.equal(
      Object.keys(resolved[slotName(slot)]).length,
      slot === expected.firstVisible[0] ? 1 : 0,
    );
  // Emisión v2 de Node con los señuelos de su biblioteca (`_sd_decoy`): tramo de tres mensajes
  // en las posiciones 9 a 11 de un cubo de 16.
  const claimsV2 = { v: 2, iss: `urn:uuid:${randomUUID()}`, n: 16 };
  const frameV2 = {};
  for (let slot = 1; slot <= 16; slot++) {
    const name = slotName(slot);
    if (slot >= 9 && slot <= 11) {
      claimsV2[name] = {
        [name]: { alias: "A", text: `Mensaje ficticio v2 de Node ${slot}` },
      };
      frameV2[name] = { _sd: [name] };
    } else {
      claimsV2[name] = {};
      frameV2[name] = { _sd_decoy: 1 };
    }
  }
  const fullV2 = await issuer.issue(claimsV2, frameV2, {
    header: { typ: "sealedlines+sd-jwt" },
  });
  const receiptIdV2 = createHash("sha256")
    .update(fullV2.split("~")[0], "ascii")
    .digest("base64url");
  const requestIdV2 = randomUUID();
  const makeDeliveryV2 = async (kind, slot) => {
    const name = slotName(slot);
    const payload = {
      v: 2,
      kind,
      receiptId: receiptIdV2,
      slots: [slot],
      presentation: await issuer.present(fullV2, { [name]: { [name]: true } }),
    };
    if (kind === "grant") payload.requestId = requestIdV2;
    return new CompactSign(Buffer.from(JSON.stringify(payload)))
      .setProtectedHeader({ alg: "ES256", typ: "sealedlines-delivery+jwt" })
      .sign(privateKey);
  };
  const nodeV2 = join(directory, "v2-node");
  await mkdir(nodeV2);
  await writeFile(
    join(nodeV2, "initial.slines"),
    JSON.stringify({
      v: 2,
      kind: "initial",
      key: { kty, crv, x, y },
      delivery: await makeDeliveryV2("initial", 11),
    }),
  );
  await writeFile(
    join(nodeV2, "request.slines"),
    JSON.stringify({
      v: 1,
      kind: "request",
      receiptId: receiptIdV2,
      requestId: requestIdV2,
      slot: 10,
    }),
  );
  await writeFile(
    join(nodeV2, "grant.slines"),
    JSON.stringify({
      v: 2,
      kind: "grant",
      delivery: await makeDeliveryV2("grant", 10),
    }),
  );
  cargo(
    [
      "test",
      "--locked",
      "-p",
      "sealedlines-protocol",
      "interop_v2_cross_platform",
      "--",
      "--ignored",
    ],
    { env: { ...process.env, SEALEDLINES_INTEROP_DIR: nodeV2 } },
    "Rust debe aceptar la emisión v2 de la segunda implementación",
  );
  console.log(
    "Interoperabilidad v2 de ida y vuelta Rust ↔ Identity Common TS: cubo de 16, señuelos de ambas bibliotecas y posiciones del recibo comprobados.",
  );
} finally {
  await rm(directory, { recursive: true, force: true });
}
