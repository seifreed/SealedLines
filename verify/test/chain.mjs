// Lectura de los contratos fijos y de emisiones nuevas con el formato 1.
import assert from "node:assert/strict";
import { test } from "node:test";
import { randomUUID, createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { readDocument, verifyChain } from "../verify.mjs";
import {
  bytes,
  EXAMPLES_DIR,
  fails,
  fixed,
  grant,
  initial,
  newCase,
  parsed,
  receiptClaims,
  request,
  signedReceipt,
  textAt,
  withFlippedSignature,
} from "./support.mjs";

/** @import { ErrorCode } from "../errors.mjs" */

const INTEROP = new URL("interop/", EXAMPLES_DIR);

test("cinco contratos fijos: cada uno se lee como el sobre que es", async () => {
  const expected = parsed(await readFile(new URL("esperado.json", INTEROP)));
  /** @type {[name: string, kind: string][]} */
  const kinds = [
    ["01-inicial", "initial"],
    ["02-pedir-contexto", "request"],
    ["03-ampliacion", "grant"],
    ["04-pedir-privado", "request"],
    ["05-otro-recibo", "initial"],
  ];
  for (const [name, kind] of kinds) {
    const envelope = readDocument("envelope", await fixed(name));
    assert.equal(envelope.v, 1, name);
    assert.equal(envelope.kind, kind, name);
  }
  // Las dos peticiones son del mismo recibo y piden posiciones distintas.
  const context = readDocument("envelope", await fixed("02-pedir-contexto"));
  const hidden = readDocument("envelope", await fixed("04-pedir-privado"));
  assert.ok(context.kind === "request" && hidden.kind === "request");
  assert.equal(context.receiptId, expected.receiptId);
  assert.equal(hidden.receiptId, expected.receiptId);
  assert.deepEqual([context.slot, hidden.slot], [2, 1]);
  assert.notEqual(context.requestId, hidden.requestId);
});
test("lectura del recibo conservado y cotejo de su referencia", async () => {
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
  assert.equal(textAt(expanded, 2), "Voy a denunciar el vertido.");
  assert.equal(first.comparison, "pending");
  assert.equal(
    (await verifyChain(initial, null, null, first.receipt_id)).comparison,
    "matched",
  );
  // La referencia se coteja sin los blancos que la rodean al copiarla, y solo esos.
  assert.equal(
    (await verifyChain(initial, null, null, ` ${first.receipt_id}\n`))
      .comparison,
    "matched",
  );
  const [head, tail] = [
    first.receipt_id.slice(0, 5),
    first.receipt_id.slice(5),
  ];
  for (const other of ["otro identificador", "", " ", `${head} ${tail}`])
    await assert.rejects(
      verifyChain(initial, null, null, other),
      fails("E_RECEIPT_MISMATCH", 1),
      JSON.stringify(other),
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
  assert.equal(textAt(result, 2), "Contexto nuevo");
  assert.equal(textAt(result, 3), "Mensaje nuevo");
  assert.ok(!JSON.stringify(result).includes("PRIVADO_NUEVO_01"));
});
test("sobres y contexto incompatibles no producen una nueva lectura", async () => {
  const before = await verifyChain(initial);
  const req = parsed(request);
  /** @type {[patch: object, code: ErrorCode, file: number][]} */
  const mismatches = [
    [{ requestId: randomUUID() }, "E_REQUEST_MISMATCH", 3],
    [{ slot: 1 }, "E_REQUEST_MISMATCH", 3],
    [{ receiptId: "a".repeat(43) }, "E_CHAIN", 2],
    [{ contacto: "NO_DEBE_MOSTRARSE" }, "E_SCHEMA", 2],
  ];
  for (const [patch, code, file] of mismatches)
    await assert.rejects(
      verifyChain(initial, bytes({ ...req, ...patch }), grant),
      fails(code, file),
    );
  await assert.rejects(
    verifyChain(initial, request, newCase.grant),
    fails("E_OUTER_SIGNATURE", 3),
  );
  // La petición y la ampliación van juntas: una sola de las dos no se comprueba ni se ignora.
  for (const pair of [
    [request, null],
    [null, grant],
  ]) {
    const error = await verifyChain(initial, ...pair).catch((e) => e);
    assert.ok(fails("E_USAGE")(error));
    assert.equal(error.file, null);
  }
  await assert.rejects(verifyChain(grant), fails("E_KIND", 1));
  assert.deepEqual(await verifyChain(initial), before);
});
test("perfil incorrecto con firma exterior válida se rechaza", async () => {
  const [, disclosure] = newCase.first.presentation.split("~");
  /** @type {[patch: object, code: ErrorCode][]} */
  const profiles = [
    [{ slots: [1] }, "E_POSITION"],
    [{ slots: [3, 2] }, "E_POSITION"],
    [{ receiptId: "a".repeat(43) }, "E_RECEIPT_ID"],
    [{ contacto: "extra" }, "E_PROFILE"],
    [
      { presentation: newCase.first.presentation + disclosure + "~" },
      "E_DISCLOSURE",
    ],
  ];
  for (const [patch, code] of profiles) {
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
  const [, ...disclosures] = newCase.first.presentation.split("~");
  const receipt = withFlippedSignature(
    signedReceipt(newCase.first.presentation),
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
          presentation: [receipt, ...disclosures].join("~"),
        }),
      }),
    ),
    fails("E_RECEIPT_SIGNATURE", 1),
  );
});
test("perfil del recibo y revelación comprobados con firmas nuevas válidas", async () => {
  const parts = newCase.first.presentation.split("~");
  const claims = receiptClaims(newCase.first.presentation);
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
  const [receipt, encoded = "", ...rest] = parts;
  const disclosure = parsed(Buffer.from(encoded, "base64url"));
  disclosure[2].text = "Texto cambiado";
  const changed = bytes(disclosure).toString("base64url");
  await assert.rejects(
    verifyChain(
      bytes({
        v: 1,
        kind: "initial",
        key: newCase.key,
        delivery: await newCase.signJws({
          ...newCase.first,
          presentation: [receipt, changed, ...rest].join("~"),
        }),
      }),
    ),
    // El texto ya no corresponde a ningún resumen firmado: lo rechaza la biblioteca SD-JWT.
    fails("E_SD_JWT", 1),
  );
});
