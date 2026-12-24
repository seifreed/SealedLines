// Formato 2: ejemplos fijos, emisiones nuevas y mezclas fuera del contrato.
import { fileURLToPath } from "node:url";
import assert from "node:assert/strict";
import { test } from "node:test";
import { spawnSync } from "node:child_process";
import { declaredVersion } from "../jws.mjs";
import { readDocument, verifyChain } from "../verify.mjs";
import {
  bytes,
  EXAMPLES_DIR,
  fails,
  grant,
  initial,
  parsed,
  receiptClaims,
  request,
  textAt,
  VERIFY_DIR,
} from "./support.mjs";
import {
  fixedV2,
  freshChainV2,
  freshV2,
  position,
  revealedPositions,
} from "./support-v2.mjs";

test("formato 2: ejemplos fijos, cubo completo y petición sobre relleno", async () => {
  const expected = parsed(await fixedV2("esperado.json"));
  const first = await fixedV2("01-inicial.slines");
  const ask = await fixedV2("02-pedir-contexto.slines");
  const more = await fixedV2("03-ampliacion.slines");
  const filler = await fixedV2("04-pedir-relleno.slines");
  const opened = await verifyChain(first);
  const expanded = await verifyChain(first, ask, more);
  assert.equal(opened.format, 2);
  assert.equal(opened.receipt_id, expected.receiptId);
  assert.equal(opened.lines.length, expected.positions);
  assert.deepEqual(revealedPositions(opened), expected.firstVisible);
  assert.deepEqual(revealedPositions(expanded), expected.afterGrantVisible);
  assert.equal(
    textAt(expanded, expected.afterGrantVisible[0]),
    "Voy a denunciar el vertido.",
  );
  // El mensaje real nunca entregado y el relleno se ven igual: privados.
  for (const slot of [...expected.neverDisclosed, expected.fillerRequested])
    assert.deepEqual(expanded.lines[slot - 1], {
      kind: "private",
      position: slot,
    });
  assert.ok(!JSON.stringify(expanded).includes("PRIVADO_INTEROP_01"));
  // La petición sobre relleno es un documento v1 válido, pero esa ampliación no la responde.
  const fillerRequest = readDocument("envelope", filler);
  assert.equal(
    fillerRequest.kind === "request" && fillerRequest.slot,
    expected.fillerRequested,
  );
  await assert.rejects(
    verifyChain(first, filler, more),
    fails("E_REQUEST_MISMATCH", 3),
  );
  // Los ejemplos v1 siguen siendo formato 1 y no se encadenan con los v2.
  assert.equal((await verifyChain(initial)).format, 1);
  await assert.rejects(
    verifyChain(initial, request, more),
    fails("E_OUTER_SIGNATURE", 3),
  );
  await assert.rejects(
    verifyChain(first, request, grant),
    fails("E_OUTER_SIGNATURE", 3),
  );
  await assert.rejects(verifyChain(first, request, more), fails("E_CHAIN", 2));
});
test("formato 2: emisión nueva de Node con señuelos de la biblioteca", async () => {
  const fresh2 = await freshChainV2();
  const result = await verifyChain(
    fresh2.initial,
    fresh2.request,
    fresh2.grant,
  );
  assert.equal(result.format, 2);
  assert.equal(result.lines.length, 16);
  assert.deepEqual(revealedPositions(result), [7, 8]);
  assert.equal(textAt(result, 8), "Mensaje v2");
  assert.ok(!JSON.stringify(result).includes("PRIVADO_V2_6"));
});
test("formato 2: el archivo no depende del tamaño real dentro del cubo", async () => {
  // Mismo mensaje revelado en la posición 16 para tramos de 1 a 16 mensajes.
  const lengths = new Set();
  const shapes = new Set();
  for (let size = 1; size <= 16; size++) {
    const made = await freshV2({ size, start: 17 - size });
    const result = await verifyChain(made.initial);
    assert.equal(result.lines.length, 16);
    assert.deepEqual(revealedPositions(result), [16]);
    lengths.add(made.initial.length);
    const receipt = receiptClaims(made.first.presentation);
    receipt.iss = "EMISOR";
    for (let slot = 1; slot <= 16; slot++) {
      assert.equal(receipt[position(slot)]._sd.length, 1);
      receipt[position(slot)]._sd[0] = "RESUMEN";
    }
    shapes.add(JSON.stringify(receipt));
  }
  assert.equal(lengths.size, 1);
  assert.equal(shapes.size, 1);
});
test("formato 2: mezcla de versiones, cubos y tipos fuera del contrato", async () => {
  const made = await freshChainV2();
  /**
   * @param {object} value
   * @param {number} [v]
   * @param {string} [kind]
   */
  const envelope = (value, v = 2, kind = "initial") =>
    made.signJws(value).then((delivery) =>
      bytes({
        v,
        kind,
        ...(kind === "initial" ? { key: made.key } : {}),
        delivery,
      }),
    );
  // Sobre v2 con entrega v1 firmada, y al revés.
  await assert.rejects(
    verifyChain(await envelope({ ...made.first, v: 1 })),
    fails("E_SCHEMA", 1),
  );
  await assert.rejects(
    verifyChain(await envelope(made.first, 1)),
    fails("E_PROFILE", 1),
  );
  // Ampliación en un sobre de otra versión que la entrega inicial.
  await assert.rejects(
    verifyChain(
      made.initial,
      made.request,
      await envelope(made.second, 1, "grant"),
    ),
    fails("E_PROFILE", 3),
  );
  // Entrega v2 con un recibo que declara la versión 1, y recibo v2 que no es un cubo.
  const mixed = await freshV2({ receiptV: 1 });
  await assert.rejects(verifyChain(mixed.initial), fails("E_PROFILE", 1));
  const small = await freshV2({ size: 3, start: 1, bucket: 3 });
  await assert.rejects(verifyChain(small.initial), fails("E_PROFILE", 1));
  // La petición no tiene versión 2 y las versiones desconocidas no se leen.
  await assert.rejects(
    verifyChain(
      made.initial,
      bytes({ ...parsed(made.request), v: 2 }),
      made.grant,
    ),
    fails("E_SCHEMA", 2),
  );
  await assert.rejects(
    verifyChain(bytes({ ...parsed(made.initial), v: 3 })),
    fails("E_SCHEMA", 1),
  );
  // Selección firmada que señala una posición de relleno: no hay revelación que la respalde.
  await assert.rejects(
    verifyChain(await envelope({ ...made.first, slots: [1] })),
    fails("E_POSITION", 1),
  );
  // Nada de lo anterior impide leer el caso correcto.
  assert.equal((await verifyChain(made.initial)).format, 2);
});
test("formato 2: la versión que declara una entrega se lee con las reglas de cualquier documento", () => {
  /** @param {string} payload Contenido de la JWS, tal cual. */
  const compact = (payload) =>
    `cabecera.${Buffer.from(payload).toString("base64url")}.firma`;
  assert.equal(declaredVersion(compact('{"v":2}')), 2);
  assert.equal(declaredVersion(compact('{"v":1,"kind":"initial"}')), 1);
  assert.equal(declaredVersion(compact('{"v":"2"}')), "2");
  // Lo que no es un documento estricto no declara nada: lo rechaza después el paso de la firma.
  const unreadable = [
    compact('{"v":1,"v":2}'),
    compact('\ufeff{"v":1}'),
    compact('{"v":1,}'),
    compact("[1]"),
    compact("1"),
    compact('{"v":1}').replace(".firma", "A.firma"),
    `cabecera.${Buffer.from('{"v":1}').toString("base64")}=.firma`,
    "cabecera..firma",
    "sin-partes",
  ];
  for (const jws of unreadable)
    assert.equal(declaredVersion(jws), undefined, jws);
});
test("formato 2: el CLI avisa del relleno y solo en ese formato", () => {
  /** @param {string[]} files */
  const run = (...files) =>
    spawnSync(
      process.execPath,
      [
        fileURLToPath(new URL("cli.mjs", VERIFY_DIR)),
        ...files.map((name) => fileURLToPath(new URL(name, EXAMPLES_DIR))),
      ],
      { encoding: "utf8" },
    );
  const second = run("interop-v2/01-inicial.slines");
  assert.equal(second.status, 0);
  assert.equal(second.stderr, "");
  const parsed = JSON.parse(second.stdout);
  assert.equal(parsed.format, 2);
  assert.equal(parsed.lines.length, 16);
  assert.match(parsed.relleno, /relleno/);
  assert.ok(!second.stdout.includes("Si haces eso"));
  const first = run("interop/01-inicial.slines");
  assert.equal(first.status, 0);
  const plain = JSON.parse(first.stdout);
  assert.equal(plain.format, 1);
  assert.ok(!("relleno" in plain));
});
