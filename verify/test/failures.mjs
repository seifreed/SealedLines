// Lectura estricta y correspondencia entre cada clase de fallo, su código y su archivo.
import assert from "node:assert/strict";
import { test } from "node:test";
import { readDocument, verifyChain, VerifyError } from "../verify.mjs";
import {
  bytes,
  DELIVERY_TYP,
  ephemeralIssuer,
  fails,
  fresh,
  grantWith,
  initialWith,
  newCase,
  parsed,
  request,
  textAt,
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
    // Un entero que no se representa sin pérdida no es un número del formato; el mayor que sí
    // se representa se lee, y lo que falla entonces es el contrato.
    [Buffer.from('{"v":9007199254740992}'), "E_JSON"],
    [Buffer.from('{"v":9007199254740993}'), "E_JSON"],
    [Buffer.from('{"v":9007199254740991}'), "E_SCHEMA"],
    [Buffer.from("/*x*/{}"), "E_JSON"],
    [Buffer.from('{"x":"\\ud800"}'), "E_JSON"],
    [Buffer.from("[".repeat(13) + "0" + "]".repeat(13)), "E_JSON"],
    [Buffer.from([0xff]), "E_ENCODING"],
    // Los dos primeros bytes de la marca BOM seguidos de otro son otro carácter: se lee como
    // texto, y lo que falla es que no es JSON.
    [Buffer.from([0xef, 0xbb, 0xbe, 0x7b, 0x7d]), "E_JSON"],
    [Buffer.alloc(0), "E_SIZE"],
    [Buffer.from("{}"), "E_SCHEMA"],
    // Lo que no es un objeto es JSON, pero no un sobre.
    [Buffer.from("null"), "E_SCHEMA"],
    [Buffer.from("[]"), "E_SCHEMA"],
    [Buffer.from('"texto"'), "E_SCHEMA"],
    [Buffer.from("0"), "E_SCHEMA"],
    // Números: solo enteros sin signo y sin ceros a la izquierda.
    [Buffer.from('{"v":-1}'), "E_JSON"],
    [Buffer.from('{"v":-0}'), "E_JSON"],
    [Buffer.from('{"v":01}'), "E_JSON"],
    [Buffer.from('{"v":0}'), "E_SCHEMA"],
    // Claves repetidas o mal formadas, a cualquier profundidad y también dentro de una lista.
    [Buffer.from('{"a":{"b":1,"b":2}}'), "E_JSON"],
    [Buffer.from('{"a":[{"b":1,"b":2}]}'), "E_JSON"],
    [Buffer.from('{"a":1,"\\u0061":2}'), "E_JSON"],
    [Buffer.from('{"\\ud800":1}'), "E_JSON"],
    [Buffer.from('{"a":["\\ud800"]}'), "E_JSON"],
    [Buffer.from('{"a":[1.5]}'), "E_JSON"],
    // Un blanco que JSON no admite, aunque otros analizadores lo toleren.
    [Buffer.from('{"v":1}\u00a0'), "E_JSON"],
    // Justo en el límite de tamaño se lee: lo que falla ya no es el tamaño.
    [Buffer.alloc(12 * 1024 * 1024, 32), "E_JSON"],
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
        Buffer.from(JSON.stringify({ x: "[{".repeat(100) + '"[[' })),
      ),
    fails("E_SCHEMA"),
  );
  // Una comilla escapada no cierra el texto: los corchetes que la siguen son texto.
  assert.throws(
    () => readDocument("envelope", Buffer.from(`{"x":"\\"${"[".repeat(13)}"}`)),
    fails("E_SCHEMA"),
  );
  // Una barra inversa escapada sí deja cerrarlo: los corchetes que siguen son niveles.
  assert.throws(
    () =>
      readDocument(
        "envelope",
        Buffer.from(`{"x":"\\\\","y":${nested(12).toString()}}`),
      ),
    fails("E_JSON"),
  );
  assert.throws(
    () =>
      readDocument(
        "envelope",
        Buffer.from(`{"x":"\\\\","y":${nested(11).toString()}}`),
      ),
    fails("E_SCHEMA"),
  );
});
test("JSON estricto: un anidamiento excesivo se rechaza sin llegar a analizarlo", () => {
  /** @param {Buffer} document */
  const rejection = (document) => {
    try {
      readDocument("envelope", document);
    } catch (error) {
      assert.ok(fails("E_JSON")(error) && error instanceof VerifyError);
      return error;
    }
    return assert.fail("el documento debía rechazarse");
  };
  // Bien formado y con un nivel de más: un analizador lo leería. El rechazo no trae la causa
  // de ninguno, porque no se ha llegado a llamar a ninguno.
  for (const levels of [13, 10_000, 1_000_000]) {
    const nested = Buffer.from("[".repeat(levels) + "]".repeat(levels));
    assert.equal(rejection(nested).cause, undefined, String(levels));
  }
  // Con los niveles justos, lo que no es JSON lo dice el analizador, y esa es la causa.
  assert.ok(
    rejection(Buffer.from("[".repeat(12))).cause instanceof SyntaxError,
  );
});
test("lectura: los blancos que JSON admite alrededor no cambian el documento, y cabecera y revelación son comunes a las dos versiones", () => {
  const read = readDocument("envelope", request);
  assert.deepEqual(
    readDocument(
      "envelope",
      Buffer.concat([Buffer.from(" \n\t"), request, Buffer.from("\r\n")]),
    ),
    read,
  );
  const header = Buffer.from('{"alg":"ES256","typ":"sealedlines+sd-jwt"}');
  const disclosure = bytes(["A".repeat(22), "m001", { alias: "A", text: "x" }]);
  for (const version of /** @type {const} */ ([1, 2])) {
    assert.equal(readDocument("header", header, { version }).alg, "ES256");
    assert.equal(
      readDocument("disclosure", disclosure, { version })[1],
      "m001",
    );
  }
  // Sin decir la versión, el contenido firmado se lee con el contrato de la primera.
  const second = { ...newCase.first, v: 2 };
  assert.equal(readDocument("delivery", bytes(newCase.first)).v, 1);
  assert.throws(
    () => readDocument("delivery", bytes(second)),
    fails("E_SCHEMA"),
  );
  assert.equal(readDocument("delivery", bytes(second), { version: 2 }).v, 2);
  assert.throws(
    () => readDocument("delivery", bytes(newCase.first), { version: 2 }),
    fails("E_SCHEMA"),
  );
  // El tope de tamaño que se pide es el que se aplica.
  assert.throws(
    () => readDocument("header", header, { limit: header.length - 1 }),
    fails("E_SIZE"),
  );
  assert.equal(
    readDocument("header", header, { limit: header.length }).typ,
    "sealedlines+sd-jwt",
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
  // Coordenada canónica de un punto que no está en la curva: la rechaza la biblioteca al
  // importar la clave. La forma no canónica de un punto válido se prueba en `disclosures.mjs`.
  await assert.rejects(
    verifyChain(
      bytes({ ...parsed(initial), key: { ...key, x: "A".repeat(43) } }),
    ),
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
  // Petición de otro recibo junto a la ampliación propia: la petición no va firmada, y es ella
  // la que no pertenece al recibo del archivo inicial.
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
test("la ampliación transporta el mismo recibo que la entrega inicial", async () => {
  // Dos recibos del mismo emisor: la clave del archivo inicial verifica las firmas de los dos.
  const emitter = ephemeralIssuer();
  const sealed = await fresh("Mensaje sellado", emitter);
  const other = await fresh("Mensaje de otro recibo", emitter);
  // Ampliación del otro recibo que responde a la petición del primero: mismo identificador de
  // petición y misma posición. Solo el recibo que transporta la separa de la ampliación legítima.
  const foreign = await grantWith(emitter, {
    ...other.second,
    requestId: sealed.requestId,
  });
  await assert.rejects(
    verifyChain(sealed.initial, sealed.request, foreign),
    fails("E_CHAIN", 3),
  );
  // La misma ampliación es válida sobre su propio recibo: no se rechazaba por otro motivo.
  const own = await verifyChain(
    other.initial,
    bytes({ ...parsed(other.request), requestId: sealed.requestId }),
    foreign,
  );
  assert.equal(own.receipt_id, other.receiptId);
  assert.equal(textAt(own, 2), "Contexto nuevo");
  // Y la cadena del primer recibo con su propia ampliación sigue leyéndose.
  const chain = await verifyChain(sealed.initial, sealed.request, sealed.grant);
  assert.equal(chain.receipt_id, sealed.receiptId);
  assert.notEqual(sealed.receiptId, other.receiptId);
});
/**
 * Código y causa de un rechazo.
 * @param {Promise<unknown>} rejected
 */
const causeOf = async (rejected) => {
  const error = await rejected.catch((e) => e);
  assert.ok(error instanceof VerifyError);
  return { code: error.code, cause: error.cause };
};

test("la causa de cada rechazo de una biblioteca queda en `cause`", async () => {
  const { initial, key, first } = newCase;
  const envelope = parsed(initial);
  // Biblioteca JOSE: clave que no es un punto de la curva y firma que la clave no verifica.
  const offCurve = await causeOf(
    verifyChain(bytes({ ...envelope, key: { ...key, x: "A".repeat(43) } })),
  );
  assert.equal(offCurve.code, "E_KEY");
  assert.ok(offCurve.cause instanceof Error);
  assert.ok(!(offCurve.cause instanceof VerifyError));
  const unsigned = await causeOf(verifyChain(flip(initial)));
  assert.equal(unsigned.code, "E_OUTER_SIGNATURE");
  assert.ok(unsigned.cause instanceof Error);
  assert.ok(!(unsigned.cause instanceof VerifyError));
  // Analizador de JSON.
  const json = await causeOf(verifyChain(Buffer.from('{"v":1}\u00a0')));
  assert.equal(json.code, "E_JSON");
  assert.ok(json.cause instanceof SyntaxError);
  // Biblioteca SD-JWT: una revelación que el recibo no selló.
  const [receipt, , ...rest] = first.presentation.split("~");
  const stray = bytes(["A".repeat(22), "m003", { alias: "B", text: "x" }]);
  const sdJwt = await causeOf(
    verifyChain(
      await initialWith(newCase, {
        ...first,
        presentation: [receipt, stray.toString("base64url"), ...rest].join("~"),
      }),
    ),
  );
  assert.equal(sdJwt.code, "E_SD_JWT");
  assert.ok(sdJwt.cause instanceof Error);
  assert.ok(!(sdJwt.cause instanceof VerifyError));
});
test("la causa de cada rechazo de un documento anidado queda en `cause`, y dice cuál fue", async () => {
  const { initial, first } = newCase;
  const envelope = parsed(initial);
  // Documento anidado: el contenido firmado no cumple su contrato, y la causa dice cuál fue.
  const profile = await causeOf(
    verifyChain(await initialWith(newCase, { ...first, contacto: "extra" })),
  );
  assert.equal(profile.code, "E_PROFILE");
  assert.ok(fails("E_SCHEMA")(profile.cause));
  // Documento anidado: una revelación que no cumple su contrato, con su causa.
  const [signed] = first.presentation.split("~");
  const shapeless = bytes(["A".repeat(22)]).toString("base64url");
  const disclosure = await causeOf(
    verifyChain(
      await initialWith(newCase, {
        ...first,
        presentation: `${signed}~${shapeless}~`,
      }),
    ),
  );
  assert.equal(disclosure.code, "E_DISCLOSURE");
  assert.ok(fails("E_SCHEMA")(disclosure.cause));
  // Documento anidado: una cabecera protegida que no cumple su contrato, con su causa.
  const [, payload] = envelope.delivery.split(".");
  const header = bytes({ alg: "ES256", typ: DELIVERY_TYP, extra: 1 });
  const headed = await causeOf(
    verifyChain(
      bytes({
        ...envelope,
        delivery: newCase.signEncoded(header.toString("base64url"), payload),
      }),
    ),
  );
  assert.equal(headed.code, "E_OUTER_SIGNATURE");
  assert.ok(fails("E_SCHEMA")(headed.cause));
});
test("el error no transporta contenido y la causa de biblioteca queda aparte", async () => {
  const error = await verifyChain(
    bytes({ v: 1, kind: "initial", secret: "NO_IMPRIMIR" }),
  ).catch((e) => e);
  assert.equal(String(error), "VerifyError: Formato o contexto no válido");
  const decoding = await verifyChain(Buffer.from([0xff])).catch((e) => e);
  assert.equal(decoding.code, "E_ENCODING");
  assert.ok(decoding.cause instanceof TypeError);
  assert.equal(String(decoding), "VerifyError: Formato o contexto no válido");
  assert.throws(() => Reflect.construct(VerifyError, ["E_INVENTADO"]), {
    name: "TypeError",
    message: "Código desconocido",
  });
  // Un fallo inesperado conserva su causa, también fuera de la vista.
  const unexpected = await Reflect.apply(verifyChain, undefined, [null]).catch(
    (/** @type {unknown} */ e) => e,
  );
  assert.ok(unexpected instanceof VerifyError);
  assert.ok(unexpected.cause instanceof TypeError);
  assert.equal(String(unexpected), "VerifyError: Formato o contexto no válido");
});
