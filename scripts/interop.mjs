import { verifyChain } from "../verify/verify.mjs";
import assert from "node:assert/strict";
import {
  createHash,
  generateKeyPairSync,
  sign,
  randomBytes,
  randomUUID,
} from "node:crypto";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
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
} finally {
  await rm(directory, { recursive: true, force: true });
}
