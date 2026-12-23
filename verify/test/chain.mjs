// Lectura de los contratos fijos y de emisiones nuevas con el formato 1.
import assert from "node:assert/strict";
import { test } from "node:test";
import { randomUUID, createHash } from "node:crypto";
import { document, verifyChain } from "../verify.mjs";
import {
  bytes,
  fails,
  fixed,
  grant,
  initial,
  newCase,
  request,
} from "./support.mjs";

test("cinco contratos fijos y lectura del recibo conservado", async () => {
  for (const name of [
    "01-inicial",
    "02-pedir-contexto",
    "03-ampliacion",
    "04-pedir-privado",
    "05-otro-recibo",
  ])
    document("envelope", await fixed(name));
  const first = await verifyChain(initial);
  const expanded = await verifyChain(initial, request, grant);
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
  await assert.rejects(
    verifyChain(initial, null, null, "otro identificador"),
    fails("E_RECEIPT_MISMATCH", 1),
  );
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
  for (const [patch, code, file] of [
    [{ requestId: randomUUID() }, "E_REQUEST_MISMATCH", 3],
    [{ slot: 1 }, "E_REQUEST_MISMATCH", 3],
    [{ receiptId: "a".repeat(43) }, "E_CHAIN", 2],
    [{ contacto: "NO_DEBE_MOSTRARSE" }, "E_SCHEMA", 2],
  ])
    await assert.rejects(
      verifyChain(initial, bytes({ ...req, ...patch }), grant),
      fails(code, file),
    );
  await assert.rejects(
    verifyChain(initial, request, newCase.grant),
    fails("E_OUTER_SIGNATURE", 3),
  );
  await assert.rejects(verifyChain(initial, request, null), fails("E_USAGE"));
  await assert.rejects(verifyChain(grant), fails("E_KIND", 1));
  assert.deepEqual(await verifyChain(initial), before);
});
test("perfil incorrecto con firma exterior válida se rechaza", async () => {
  for (const [patch, code] of [
    [{ slots: [1] }, "E_POSITION"],
    [{ slots: [3, 2] }, "E_POSITION"],
    [{ receiptId: "a".repeat(43) }, "E_RECEIPT_ID"],
    [{ contacto: "extra" }, "E_PROFILE"],
    [
      {
        presentation:
          newCase.first.presentation +
          newCase.first.presentation.split("~")[1] +
          "~",
      },
      "E_DISCLOSURE",
    ],
  ]) {
    const envelope = {
      v: 1,
      kind: "initial",
      key: newCase.key,
      delivery: await newCase.signJws({ ...newCase.first, ...patch }),
    };
    await assert.rejects(verifyChain(bytes(envelope)), fails(code, 1));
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
      fails("E_OUTER_SIGNATURE", 1),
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
    fails("E_RECEIPT_SIGNATURE", 1),
  );
});
test("perfil del recibo y revelación comprobados con firmas nuevas válidas", async () => {
  const parts = newCase.first.presentation.split("~");
  const claims = JSON.parse(Buffer.from(parts[0].split(".")[1], "base64url"));
  // Recibos con firma válida cuyo contenido no cumple el perfil v1.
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
      fails("E_PROFILE", 1),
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
    // El texto ya no corresponde a ningún resumen firmado: lo rechaza la biblioteca SD-JWT.
    fails("E_SD_JWT", 1),
  );
});
