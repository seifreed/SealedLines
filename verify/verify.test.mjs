import { fileURLToPath } from "node:url";
import assert from "node:assert/strict";
import { test } from "node:test";
import { readFile, mkdtemp, writeFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { spawnSync } from "node:child_process";
import {
  generateKeyPairSync,
  sign,
  randomBytes,
  randomUUID,
  createHash,
} from "node:crypto";
import { CompactSign } from "jose";
import { SdJwtInstance } from "@sd-jwt/core";
import { document, verifyChain } from "./verify.mjs";
const bytes = (value) => Buffer.from(JSON.stringify(value));
const fixed = async (name) =>
  readFile(new URL(`../examples/interop/${name}.slines`, import.meta.url));
const initial = await fixed("01-inicial"),
  request = await fixed("02-pedir-contexto"),
  grant = await fixed("03-ampliacion");
async function fresh() {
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
  const full = await issuer.issue(
    {
      v: 1,
      iss: `urn:uuid:${randomUUID()}`,
      n: 3,
      m001: { m001: { alias: "A", text: "PRIVADO_NUEVO_01" } },
      m002: { m002: { alias: "A", text: "Contexto nuevo" } },
      m003: { m003: { alias: "B", text: "Mensaje nuevo" } },
    },
    {
      m001: { _sd: ["m001"] },
      m002: { _sd: ["m002"] },
      m003: { _sd: ["m003"] },
    },
    { header: { typ: "sealedlines+sd-jwt" } },
  );
  const receiptId = createHash("sha256")
    .update(full.split("~")[0])
    .digest("base64url");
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
  const first = await make("initial", 3),
    second = await make("grant", 2);
  const { kty, crv, x, y } = publicKey.export({ format: "jwk" }),
    key = { kty, crv, x, y };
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
const newCase = await fresh();
test("cinco contratos fijos y lectura del recibo conservado", async () => {
  for (const name of [
    "01-inicial",
    "02-pedir-contexto",
    "03-ampliacion",
    "04-pedir-privado",
    "05-otro-recibo",
  ])
    document("envelope", await fixed(name));
  const first = await verifyChain(initial),
    expanded = await verifyChain(initial, request, grant);
  assert.equal(first.receipt_id, expanded.receipt_id);
  assert.deepEqual(
    first.lines.map((l) => l.kind),
    ["private", "private", "revealed"],
  );
  assert.deepEqual(
    expanded.lines.map((l) => l.kind),
    ["private", "revealed", "revealed"],
  );
  assert.equal(expanded.lines[1].text, "Voy a denunciar el vertido.");
  assert.equal(
    (await verifyChain(initial, null, null, first.receipt_id)).comparison,
    "identificador coincidente",
  );
  await assert.rejects(verifyChain(initial, null, null, "otro identificador"));
  assert.notEqual(
    (await verifyChain(await fixed("05-otro-recibo"))).receipt_id,
    first.receipt_id,
  );
});
test("caso nuevo con claves efímeras y ambas firmas", async () => {
  const result = await verifyChain(
    newCase.initial,
    newCase.request,
    newCase.grant,
  );
  assert.equal(result.lines[1].text, "Contexto nuevo");
  assert.equal(result.lines[2].text, "Mensaje nuevo");
  assert.ok(!JSON.stringify(result).includes("PRIVADO_NUEVO_01"));
});
test("sobres y contexto incompatibles no producen una nueva lectura", async () => {
  const before = await verifyChain(initial);
  const req = JSON.parse(request);
  for (const patch of [
    { requestId: randomUUID() },
    { slot: 1 },
    { receiptId: "a".repeat(43) },
    { contacto: "NO_DEBE_MOSTRARSE" },
  ])
    await assert.rejects(
      verifyChain(initial, bytes({ ...req, ...patch }), grant),
    );
  await assert.rejects(verifyChain(initial, request, newCase.grant));
  await assert.rejects(verifyChain(initial, request, null));
  await assert.rejects(verifyChain(grant));
  assert.deepEqual(await verifyChain(initial), before);
});
test("perfil incorrecto con firma exterior válida se rechaza", async () => {
  for (const patch of [
    { slots: [1] },
    { slots: [3, 2] },
    { receiptId: "a".repeat(43) },
    { contacto: "extra" },
    {
      presentation:
        newCase.first.presentation +
        newCase.first.presentation.split("~")[1] +
        "~",
    },
  ]) {
    const envelope = {
      v: 1,
      kind: "initial",
      key: newCase.key,
      delivery: await newCase.signJws({ ...newCase.first, ...patch }),
    };
    await assert.rejects(verifyChain(bytes(envelope)));
  }
  for (const typ of ["sealedlines+sd-jwt", "otro"])
    await assert.rejects(
      verifyChain(
        bytes({
          v: 1,
          kind: "initial",
          key: newCase.key,
          delivery: await newCase.signJws(newCase.first, typ),
        }),
      ),
    );
});
test("firma interior inválida aunque la exterior sea válida", async () => {
  const parts = newCase.first.presentation.split("~");
  const compact = parts[0].split(".");
  const signature = Buffer.from(compact[2], "base64url");
  signature[0] ^= 1;
  compact[2] = signature.toString("base64url");
  parts[0] = compact.join(".");
  const receiptId = createHash("sha256").update(parts[0]).digest("base64url");
  await assert.rejects(
    verifyChain(
      bytes({
        v: 1,
        kind: "initial",
        key: newCase.key,
        delivery: await newCase.signJws({
          ...newCase.first,
          receiptId,
          presentation: parts.join("~"),
        }),
      }),
    ),
  );
});
test("perfil del recibo y revelación comprobados con firmas nuevas válidas", async () => {
  const parts = newCase.first.presentation.split("~"),
    claims = JSON.parse(Buffer.from(parts[0].split(".")[1], "base64url"));
  for (const patch of [
    { n: 4 },
    { m004: claims.m003 },
    { m001: claims.m003 },
    { _sd_alg: "sha-512" },
    { exp: 1 },
  ]) {
    const receipt = await newCase.signJws(
      { ...claims, ...patch },
      "sealedlines+sd-jwt",
    );
    const receiptId = createHash("sha256").update(receipt).digest("base64url");
    await assert.rejects(
      verifyChain(
        bytes({
          v: 1,
          kind: "initial",
          key: newCase.key,
          delivery: await newCase.signJws({
            ...newCase.first,
            receiptId,
            presentation: [receipt, ...parts.slice(1)].join("~"),
          }),
        }),
      ),
    );
  }
  const disclosure = JSON.parse(Buffer.from(parts[1], "base64url"));
  disclosure[2].text = "Texto cambiado";
  parts[1] = bytes(disclosure).toString("base64url");
  await assert.rejects(
    verifyChain(
      bytes({
        v: 1,
        kind: "initial",
        key: newCase.key,
        delivery: await newCase.signJws({
          ...newCase.first,
          presentation: parts.join("~"),
        }),
      }),
    ),
  );
});
test("JSON estricto: duplicados, enteros, Unicode, profundidad, BOM y límites", () => {
  const req = JSON.parse(request);
  for (const bad of [
    Buffer.from("\ufeff" + request),
    Buffer.from('{"v":1,"v":1}'),
    Buffer.from('{"v":1e0}'),
    Buffer.from('{"v":1.0}'),
    Buffer.from('{"v":1,}'),
    Buffer.from("/*x*/{}"),
    Buffer.from('{"x":"\\ud800"}'),
    Buffer.from("[".repeat(13) + "0" + "]".repeat(13)),
    Buffer.from([0xff]),
  ])
    assert.throws(() => document("envelope", bad));
  assert.throws(() =>
    document("envelope", Buffer.concat([request, Buffer.alloc(4096, 32)])),
  );
  assert.throws(() =>
    document("envelope", Buffer.alloc(12 * 1024 * 1024 + 1, 32)),
  );
  assert.throws(() => document("envelope", bytes({ ...req, slot: 1.5 })));
});
test("CLI: resumen sin cuerpos por defecto, texto explícito, errores sin contenido", async () => {
  const dir = await mkdtemp(join(tmpdir(), "sealedlines-verify-test-"));
  try {
    const input = join(dir, "initial.slines");
    await writeFile(input, newCase.initial);
    const cli = new URL("./cli.mjs", import.meta.url);
    const run = (args) =>
      spawnSync(process.execPath, [fileURLToPath(cli), ...args], {
        encoding: "utf8",
      });
    const summary = run([input]);
    assert.equal(summary.status, 0);
    assert.ok(!summary.stdout.includes("Mensaje nuevo"));
    const shown = run([input, "--show-text"]);
    assert.equal(shown.status, 0);
    assert.ok(shown.stdout.includes("Mensaje nuevo"));
    assert.ok(!shown.stdout.includes("PRIVADO_NUEVO_01"));
    await writeFile(
      input,
      bytes({ v: 1, kind: "initial", secret: "NO_IMPRIMIR" }),
    );
    const invalid = run([input, "--show-text"]);
    assert.equal(invalid.status, 1);
    assert.equal(invalid.stdout, "");
    assert.ok(!invalid.stderr.includes("NO_IMPRIMIR"));
    assert.equal(run([]).status, 2);
  } finally {
    await rm(dir, { recursive: true });
  }
});
