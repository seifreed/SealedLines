// Orden de las comprobaciones. Se comunica el primer fallo encontrado, así que el orden es parte
// de lo que se observa: cada caso incumple dos reglas a la vez y afirma cuál de las dos se
// comunica, con su código y su archivo. Con una sola regla incumplida el orden no se ve.
import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import { test } from "node:test";
import { readDocument, verifyChain } from "../verify.mjs";
import {
  bytes,
  DELIVERY_TYP,
  digestOf,
  disclosureOf,
  fails,
  fresh,
  initialWith,
  newCase,
  parsed,
  RECEIPT_TYP,
  sealed,
  withFlippedSignature,
} from "./support.mjs";
import { freshV2 } from "./support-v2.mjs";

const MAX_FILE = 12 * 1024 * 1024;
const REQUEST_LIMIT = 4096;
const NOT_JSON = Buffer.from("hola");
const NOT_UTF8 = 0xff;
const FOREIGN_REFERENCE = "REFERENCIA_AJENA";

/**
 * Un documento JSON rellenado con blancos finales, que JSON admite, hasta un tamaño en bytes.
 * @param {unknown} value
 * @param {number} size
 */
const padded = (value, size) => Buffer.from(JSON.stringify(value).padEnd(size));

test("orden de lectura: tamaño, codificación, JSON estricto, contrato y, al final, el tope de la petición", () => {
  // Mayor que un archivo y además sin ser UTF-8, o con marca BOM: se comunica el tamaño.
  const tooLarge = Buffer.alloc(MAX_FILE + 1, NOT_UTF8);
  assert.throws(() => readDocument("envelope", tooLarge), fails("E_SIZE"));
  tooLarge.set([0xef, 0xbb, 0xbf]);
  assert.throws(() => readDocument("envelope", tooLarge), fails("E_SIZE"));
  // En el límite, lo que falla es ya la codificación, y con ella corregida, la sintaxis.
  assert.throws(
    () => readDocument("envelope", Buffer.alloc(MAX_FILE, NOT_UTF8)),
    fails("E_ENCODING"),
  );
  // Ni UTF-8 ni JSON: la codificación. Marca BOM delante de algo que no es JSON: la marca.
  assert.throws(
    () =>
      readDocument("envelope", Buffer.from([0x7b, 0x7b, NOT_UTF8, 0x7d, 0x7d])),
    fails("E_ENCODING"),
  );
  assert.throws(
    () => readDocument("envelope", Buffer.from("\ufeffhola")),
    fails("E_ENCODING"),
  );
  // JSON que no es estricto y que tampoco cumpliría el contrato: la sintaxis.
  assert.throws(
    () => readDocument("envelope", Buffer.from('{"kind":"request","kind":1}')),
    fails("E_JSON"),
  );
  // Demasiados niveles y además mal cerrado: el anidamiento se mira antes de analizar, y los
  // dos son el mismo código; con trece niveles bien cerrados también.
  assert.throws(
    () => readDocument("envelope", Buffer.from("[".repeat(13))),
    fails("E_JSON"),
  );
  // Una petición que no cumple su contrato y además pasa de su tope: el contrato. Hasta que
  // él no dice que es una petición no se sabe qué tope le corresponde.
  const loose = padded({ v: 1, kind: "request" }, REQUEST_LIMIT + 1);
  assert.throws(() => readDocument("envelope", loose), fails("E_SCHEMA"));
  // Con el contrato cumplido y el mismo tamaño, el tope.
  const whole = padded(parsed(newCase.request), REQUEST_LIMIT + 1);
  assert.throws(() => readDocument("envelope", whole), fails("E_SIZE"));
});

test("orden de la cadena: el archivo inicial y su cotejo, antes que el par; la petición se lee antes que la ampliación", async () => {
  const { initial, request, grant } = newCase;
  // Referencia que no coincide y, además, el par cambiado de sitio: se comunica el cotejo.
  await assert.rejects(
    verifyChain(initial, grant, request, FOREIGN_REFERENCE),
    fails("E_RECEIPT_MISMATCH", 1),
  );
  // Lo mismo con medio par: el cotejo va antes que el error de uso.
  await assert.rejects(
    verifyChain(initial, request, null, FOREIGN_REFERENCE),
    fails("E_RECEIPT_MISMATCH", 1),
  );
  // Archivo inicial ilegible y medio par: el archivo inicial.
  await assert.rejects(
    verifyChain(NOT_JSON, request, null),
    fails("E_JSON", 1),
  );
  // Archivo inicial ilegible y una referencia cualquiera: no hay nada que cotejar todavía.
  await assert.rejects(
    verifyChain(NOT_JSON, null, null, FOREIGN_REFERENCE),
    fails("E_JSON", 1),
  );
  // Ni la petición ni la ampliación son JSON: la petición, que se lee primero.
  await assert.rejects(
    verifyChain(initial, NOT_JSON, NOT_JSON),
    fails("E_JSON", 2),
  );
  // Una ampliación en el lugar de la petición y un tercer archivo ilegible: los dos archivos
  // se leen antes de mirar el tipo de ninguno, y se comunica la lectura del tercero.
  await assert.rejects(
    verifyChain(initial, grant, NOT_JSON),
    fails("E_JSON", 3),
  );
  // Una ampliación en el lugar de la petición y, en el de la ampliación, un archivo inicial de
  // otra clave: el tipo de la petición, antes de comprobar nada de la ampliación.
  const other = await fresh();
  await assert.rejects(
    verifyChain(initial, grant, other.initial),
    fails("E_KIND", 2),
  );
});

test("orden de la ampliación: su tipo, sus firmas, el mismo recibo, la petición del mismo recibo, la respuesta a la petición y la posición", async () => {
  const { initial, request, grant } = newCase;
  const other = await fresh();
  // En el lugar de la ampliación, un archivo inicial de otra clave: el tipo, antes que la firma.
  await assert.rejects(
    verifyChain(initial, request, other.initial),
    fails("E_KIND", 3),
  );
  // Ampliación de otra clave y petición de otro recibo: la firma de la ampliación (archivo 3)
  // antes que la pertenencia de la petición (archivo 2).
  await assert.rejects(
    verifyChain(initial, other.request, other.grant),
    fails("E_OUTER_SIGNATURE", 3),
  );
  // Petición de otro recibo, con otro identificador y otra posición: la cadena (archivo 2)
  // antes que la respuesta a la petición (archivo 3).
  await assert.rejects(
    verifyChain(initial, bytes({ ...parsed(other.request), slot: 1 }), grant),
    fails("E_CHAIN", 2),
  );
  // La petición pide una posición que el archivo inicial ya revelaba y la ampliación revela
  // otra: la ampliación no responde a esa petición (archivo 3), antes que la posición (archivo 2).
  await assert.rejects(
    verifyChain(initial, bytes({ ...parsed(request), slot: 3 }), grant),
    fails("E_REQUEST_MISMATCH", 3),
  );
});

/**
 * Recibo de dos posiciones con firma válida, hecho a mano.
 * @param {object} first Declaración de la primera posición.
 * @param {object} second Declaración de la segunda.
 */
const signedReceiptOf = (first, second) =>
  newCase.signJws(
    {
      v: 1,
      iss: `urn:uuid:${randomUUID()}`,
      n: 2,
      _sd_alg: "sha-256",
      m001: first,
      m002: second,
    },
    RECEIPT_TYP,
  );

/**
 * Archivo inicial que entrega ese recibo con una revelación de su primera posición.
 * @param {string} receipt
 * @param {string} disclosure
 * @param {string} [receiptId] Referencia que declara la entrega; por defecto, la del recibo.
 */
const delivering = (receipt, disclosure, receiptId = digestOf(receipt)) =>
  initialWith(newCase, {
    v: 1,
    kind: "initial",
    receiptId,
    slots: [1],
    presentation: `${receipt}~${disclosure}~`,
  });

const MESSAGE = { alias: "A", text: "Mensaje" };
const FOREIGN_RECEIPT_ID = digestOf("otro recibo");

test("orden de la entrega: la firma interior se comprueba antes que la referencia del recibo", async () => {
  const good = disclosureOf("m001", MESSAGE);
  // El caso correcto se lee: los rechazos de abajo solo se deben a lo que cambian.
  const sound = await signedReceiptOf(sealed(good), sealed());
  assert.deepEqual((await verifyChain(await delivering(sound, good))).lines, [
    { kind: "revealed", position: 1, ...MESSAGE },
    { kind: "private", position: 2 },
  ]);
  // Firma interior que la clave no verifica y referencia que tampoco es la de ese recibo: la
  // firma. Con la referencia de ese texto sigue siendo la firma, y con la firma buena y la
  // referencia ajena, la referencia.
  const unsigned = withFlippedSignature(sound);
  await assert.rejects(
    verifyChain(await delivering(unsigned, good, FOREIGN_RECEIPT_ID)),
    fails("E_RECEIPT_SIGNATURE", 1),
  );
  await assert.rejects(
    verifyChain(await delivering(unsigned, good)),
    fails("E_RECEIPT_SIGNATURE", 1),
  );
  await assert.rejects(
    verifyChain(await delivering(sound, good, FOREIGN_RECEIPT_ID)),
    fails("E_RECEIPT_ID", 1),
  );
});

test("orden de la entrega: referencia del recibo, perfil y revelaciones", async () => {
  const good = disclosureOf("m001", MESSAGE);
  // Un texto con retorno de carro no se admite en una revelación.
  const bad = disclosureOf("m001", { alias: "A", text: "a\rb" });
  // Dos posiciones con el mismo resumen, que el perfil no admite, y una referencia ajena: la
  // referencia. Con la suya, el perfil.
  const repeated = await signedReceiptOf(sealed(good), sealed(good));
  await assert.rejects(
    verifyChain(await delivering(repeated, good, FOREIGN_RECEIPT_ID)),
    fails("E_RECEIPT_ID", 1),
  );
  await assert.rejects(
    verifyChain(await delivering(repeated, good)),
    fails("E_PROFILE", 1),
  );
  // El mismo perfil incumplido y, además, una revelación con un texto que no se admite: el
  // perfil. Con el perfil cumplido, la revelación.
  const repeatedBad = await signedReceiptOf(sealed(bad), sealed(bad));
  await assert.rejects(
    verifyChain(await delivering(repeatedBad, bad)),
    fails("E_PROFILE", 1),
  );
  const onlyBad = await signedReceiptOf(sealed(bad), sealed());
  await assert.rejects(
    verifyChain(await delivering(onlyBad, bad)),
    fails("E_DISCLOSURE", 1),
  );
});

test("orden del formato 2: la versión que declara la entrega se lee con el tope de un archivo, no con el de una petición", async () => {
  const made = await freshV2();
  const header = bytes({ alg: "ES256", typ: DELIVERY_TYP }).toString(
    "base64url",
  );
  /** @param {string} payload Contenido de la entrega, como texto. */
  const enveloped = (payload) =>
    bytes({
      v: 2,
      kind: "initial",
      key: made.key,
      delivery: made.signEncoded(
        header,
        Buffer.from(payload).toString("base64url"),
      ),
    });
  // Una entrega que declara otra versión y ocupa más que una petición sigue declarándola: el
  // sobre no cumple su contrato. Leída con el tope de una petición no declararía nada, y la
  // rechazaría el paso de la firma con otro código.
  const large = '{"v":1}'.padEnd(REQUEST_LIMIT + 1);
  await assert.rejects(verifyChain(enveloped(large)), fails("E_SCHEMA", 1));
  // Del mismo tamaño y con la versión del sobre, llega a la firma y falla su perfil.
  await assert.rejects(
    verifyChain(enveloped('{"v":2}'.padEnd(REQUEST_LIMIT + 1))),
    fails("E_PROFILE", 1),
  );
});
