// Lectura estricta y correspondencia entre cada clase de fallo, su código y su archivo.
import assert from "node:assert/strict";
import { test } from "node:test";
import { readDocument, verifyChain, VerifyError } from "../verify.mjs";
import {
  bytes,
  fails,
  fresh,
  newCase,
  parsed,
  request,
  withFlippedSignature,
} from "./support.mjs";

/** @import { ErrorCode } from "../errors.mjs" */

test("JSON estricto: duplicados, enteros, Unicode, profundidad, BOM y límites", () => {
  const req = parsed(request);
  /** @type {[bad: Buffer, code: ErrorCode][]} */
  const malformed = [
    [Buffer.from("\ufeff" + request), "E_ENCODING"],
    [Buffer.from('{"v":1,"v":1}'), "E_JSON"],
    [Buffer.from('{"v":1e0}'), "E_JSON"],
    [Buffer.from('{"v":1.0}'), "E_JSON"],
    [Buffer.from('{"v":1,}'), "E_JSON"],
    [Buffer.from("/*x*/{}"), "E_JSON"],
    [Buffer.from('{"x":"\\ud800"}'), "E_JSON"],
    [Buffer.from("[".repeat(13) + "0" + "]".repeat(13)), "E_JSON"],
    [Buffer.from([0xff]), "E_ENCODING"],
    [Buffer.alloc(0), "E_SIZE"],
    [Buffer.from("{}"), "E_SCHEMA"],
  ];
  for (const [bad, code] of malformed)
    assert.throws(() => readDocument("envelope", bad), fails(code));
  assert.throws(
    () =>
      readDocument(
        "envelope",
        Buffer.concat([request, Buffer.alloc(4096, 32)]),
      ),
    fails("E_SIZE"),
  );
  assert.throws(
    () => readDocument("envelope", Buffer.alloc(12 * 1024 * 1024 + 1, 32)),
    fails("E_SIZE"),
  );
  assert.throws(
    () => readDocument("envelope", bytes({ ...req, slot: 1.5 })),
    fails("E_JSON"),
  );
});
test("JSON estricto: el anidamiento se limita antes de analizar, a 12 niveles de listas y objetos", () => {
  /** @param {number} levels */
  const nested = (levels) =>
    Buffer.from("[".repeat(levels) + "0" + "]".repeat(levels));
  // Doce niveles se leen como JSON, igual que en el núcleo: lo que falla es el contrato.
  assert.throws(() => readDocument("envelope", nested(12)), fails("E_SCHEMA"));
  for (const levels of [13, 10_000, 1_000_000])
    assert.throws(
      () => readDocument("envelope", nested(levels)),
      fails("E_JSON"),
    );
  // Sin cerrar, con objetos y con corchetes que solo son texto de un mensaje.
  const hostile = [
    "[".repeat(100_000),
    '{"a":'.repeat(100_000),
    // Lo que un analizador tolerante leería como comentario o como texto sin cerrar no esconde
    // niveles: fuera de un texto no caben barras, y dentro no caben saltos de línea.
    '[/*"*/' + "[".repeat(100_000) + '"]',
    '["\n' + "[".repeat(100_000) + '"]',
    '["\\\n' + "[".repeat(100_000) + '"]',
  ];
  for (const text of hostile)
    assert.throws(
      () => readDocument("envelope", Buffer.from(text)),
      fails("E_JSON"),
    );
  assert.throws(
    () =>
      readDocument(
        "envelope",
        Buffer.from(JSON.stringify({ x: "[{".repeat(100) + '\"[[' })),
      ),
    fails("E_SCHEMA"),
  );
});
// Cada clase de fallo conserva su código y el archivo al que corresponde.
/** @param {Buffer} envelopeBytes */
const flip = (envelopeBytes) => {
  const envelope = parsed(envelopeBytes);
  return bytes({
    ...envelope,
    delivery: withFlippedSignature(envelope.delivery),
  });
};
test("fallos de firma exterior y de clave: código y archivo", async () => {
  const { initial, request, grant, key } = newCase;
  await assert.rejects(
    verifyChain(flip(initial)),
    fails("E_OUTER_SIGNATURE", 1),
  );
  await assert.rejects(
    verifyChain(initial, request, flip(grant)),
    fails("E_OUTER_SIGNATURE", 3),
  );
  // Firma exterior hecha con otra clave: la clave aportada es válida, pero no la verifica.
  const other = await fresh();
  await assert.rejects(
    verifyChain(bytes({ ...parsed(initial), key: other.key })),
    fails("E_OUTER_SIGNATURE", 1),
  );
  // Cabecera sustituida por otra con un algoritmo no admitido.
  const swapped = parsed(initial).delivery.split(".");
  swapped[0] = bytes({
    alg: "HS256",
    typ: "sealedlines-delivery+jwt",
  }).toString("base64url");
  await assert.rejects(
    verifyChain(bytes({ ...parsed(initial), delivery: swapped.join(".") })),
    fails("E_OUTER_SIGNATURE", 1),
  );
  // Coordenada con codificación no canónica y punto fuera de la curva.
  for (const x of ["A".repeat(42) + "B", "A".repeat(43)])
    await assert.rejects(
      verifyChain(bytes({ ...parsed(initial), key: { ...key, x } })),
      fails("E_KEY", 1),
    );
});
test("fallos de tipo de sobre, lectura estricta y esquema: código y archivo", async () => {
  const { initial, request, grant } = newCase;
  // Tipo de sobre inesperado en cada posición.
  await assert.rejects(verifyChain(request), fails("E_KIND", 1));
  await assert.rejects(
    verifyChain(initial, grant, request),
    fails("E_KIND", 2),
  );
  await assert.rejects(
    verifyChain(initial, request, initial),
    fails("E_KIND", 3),
  );
  // Sobre firmado como inicial y presentado como ampliación.
  await assert.rejects(
    verifyChain(
      initial,
      request,
      bytes({ v: 1, kind: "grant", delivery: parsed(initial).delivery }),
    ),
    fails("E_KIND", 3),
  );
  // Lectura estricta y esquema, con el índice del archivo afectado.
  await assert.rejects(
    verifyChain(bytes({ v: 1, kind: "initial", secret: "NO_IMPRIMIR" })),
    fails("E_SCHEMA", 1),
  );
  await assert.rejects(
    verifyChain(bytes({ ...parsed(initial), v: 2 })),
    fails("E_SCHEMA", 1),
  );
  await assert.rejects(
    verifyChain(initial, Buffer.from('{"v":1,"v":1}'), grant),
    fails("E_JSON", 2),
  );
  await assert.rejects(
    verifyChain(initial, request, Buffer.from([0xff])),
    fails("E_ENCODING", 3),
  );
  await assert.rejects(
    verifyChain(Buffer.alloc(12 * 1024 * 1024 + 1, 32)),
    fails("E_SIZE", 1),
  );
  await assert.rejects(
    verifyChain(
      initial,
      Buffer.concat([request, Buffer.alloc(4096, 32)]),
      grant,
    ),
    fails("E_SIZE", 2),
  );
});
test("fallos de cadena, de posición e inesperados: código y archivo", async () => {
  const { initial, request, grant } = newCase;
  const other = await fresh();
  // Par petición/ampliación de otro recibo, con firmas válidas de la misma clave.
  await assert.rejects(
    verifyChain(initial, other.request, grant),
    fails("E_CHAIN", 2),
  );
  // Petición sobre una posición que la entrega inicial ya revelaba.
  const revealed = {
    ...newCase.second,
    slots: [3],
    presentation: newCase.first.presentation,
  };
  await assert.rejects(
    verifyChain(
      initial,
      bytes({ ...parsed(request), slot: 3 }),
      bytes({ v: 1, kind: "grant", delivery: await newCase.signJws(revealed) }),
    ),
    fails("E_POSITION", 2),
  );
  // Un fallo inesperado (aquí, un argumento que no son bytes) no escapa sin código.
  await assert.rejects(
    Reflect.apply(verifyChain, undefined, [null]),
    fails("E_INTERNAL", 1),
  );
});
test("el error no transporta contenido y la causa de biblioteca queda aparte", async () => {
  const error = await verifyChain(
    bytes({ v: 1, kind: "initial", secret: "NO_IMPRIMIR" }),
  ).catch((e) => e);
  assert.ok(!String(error).includes("NO_IMPRIMIR"));
  assert.equal(String(error), "VerifyError: Formato o contexto no válido");
  const decoding = await verifyChain(Buffer.from([0xff])).catch((e) => e);
  assert.equal(decoding.code, "E_ENCODING");
  assert.ok(decoding.cause instanceof TypeError);
  assert.equal(String(decoding), "VerifyError: Formato o contexto no válido");
  assert.throws(
    () => Reflect.construct(VerifyError, ["E_INVENTADO"]),
    TypeError,
  );
});
