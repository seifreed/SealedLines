// Formato 2: ejemplos fijos, emisiones nuevas y mezclas fuera del contrato.
import { fileURLToPath } from "node:url";
import assert from "node:assert/strict";
import { test } from "node:test";
import { spawnSync } from "node:child_process";
import { readDocument, verifyChain } from "../verify.mjs";
import {
  bytes,
  DELIVERY_TYP,
  EXAMPLES_DIR,
  fails,
  grant,
  initial,
  parsed,
  receiptClaims,
  request,
  textAt,
  VERIFY_DIR,
  withSpareBit,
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
test("formato 2: la versión que declara la entrega se lee, antes de la firma, con las reglas de cualquier documento", async () => {
  const made = await freshV2();
  const header = bytes({ alg: "ES256", typ: DELIVERY_TYP }).toString(
    "base64url",
  );
  /**
   * Sobre v2 cuya entrega tiene ese contenido, tal cual, con una firma exterior válida para él.
   * @param {string} encoded Contenido ya codificado en base64url.
   */
  const carrying = (encoded) =>
    bytes({
      v: 2,
      kind: "initial",
      key: made.key,
      delivery: made.signEncoded(header, encoded),
    });
  /** @param {string} payload Contenido de la entrega, como texto. */
  const enveloped = (payload) =>
    carrying(Buffer.from(payload).toString("base64url"));
  const delivery = JSON.stringify(made.first);
  // Hecho a mano con el contenido correcto es una entrega válida: lo demás cambia solo eso.
  assert.equal((await verifyChain(enveloped(delivery))).format, 2);
  // Un contenido legible que declara otra versión: el sobre no cumple su contrato.
  const otherVersions = [
    delivery.replace('"v":2', '"v":1'),
    '{"v":1}',
    '{"v":"2"}',
    '{"v":3}',
    '{"v":null}',
  ];
  for (const payload of otherVersions)
    await assert.rejects(
      verifyChain(enveloped(payload)),
      fails("E_SCHEMA", 1),
      payload,
    );
  // Lo que no es un documento estricto, o no es un objeto con versión, no declara nada: no se
  // toma por otra versión, y lo rechaza el paso de la firma con su propio código.
  const undeclared = [
    '{"v":1,"v":2}',
    '\ufeff{"v":1}',
    '{"v":1,}',
    "[1]",
    "1",
    "{}",
  ];
  for (const payload of undeclared)
    await assert.rejects(
      verifyChain(enveloped(payload)),
      fails("E_PROFILE", 1),
      payload,
    );
  // Tampoco declara nada un contenido en base64url no canónico, aunque descodificado diga «1».
  const loose = withSpareBit(Buffer.from('{"v":1} ').toString("base64url"));
  await assert.rejects(
    verifyChain(carrying(loose)),
    fails("E_OUTER_SIGNATURE", 1),
  );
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
      { encoding: "utf8", timeout: 60_000 },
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
