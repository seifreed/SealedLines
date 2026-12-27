// La forma de cada documento que el ensayo lee: lo que falta o sobra en un campo se rechaza
// nombrando el documento, antes de usarlo.
import assert from "node:assert/strict";
import { test } from "node:test";
import {
  isSignedDelivery,
  issuerKey,
  objectAt,
  parseDelivery,
  parseExpectation,
  parseRequest,
} from "./interop/documents.mjs";

/** @param {unknown} value */
const bytes = (value) => Buffer.from(JSON.stringify(value));

/**
 * Variantes de un documento correcto, cada una con un solo campo cambiado.
 * @param {Record<string, unknown>} valid
 * @param {[field: string, value: unknown][]} changes
 */
const variants = (valid, changes) =>
  changes.map(([field, value]) => ({ ...valid, [field]: value }));

test("una reclamación anidada tiene que ser un objeto", () => {
  const inner = { texto: "ficticio" };
  assert.equal(objectAt({ m001: inner }, "m001"), inner);
  for (const claims of [{}, { m001: null }, { m001: [inner] }, { m001: "x" }])
    assert.throws(() => objectAt(claims, "m001"), {
      name: "AssertionError",
      message: "La reclamación m001 debe ser un objeto",
    });
});

test("una entrega firmada lleva versión, recibo, posiciones y presentación con su tipo", () => {
  const valid = { v: 1, receiptId: "r", slots: [3], presentation: "a~b~" };
  assert.equal(isSignedDelivery(valid), true);
  assert.equal(isSignedDelivery({ ...valid, slots: [] }), true);
  assert.equal(isSignedDelivery({ ...valid, requestId: "p" }), true);
  const broken = variants(valid, [
    ["v", "1"],
    ["v", undefined],
    ["receiptId", 1],
    ["receiptId", undefined],
    ["presentation", 1],
    ["presentation", undefined],
    ["slots", undefined],
    ["slots", "3"],
    ["slots", { length: 1 }],
    ["slots", [3, "2"]],
    ["requestId", 1],
    ["requestId", null],
  ]);
  for (const value of [null, [], "x", 1, ...broken])
    assert.equal(isSignedDelivery(value), false, JSON.stringify(value));
});

test("el sobre de una entrega lleva la entrega y, si acaso, una clave con su tipo", () => {
  const key = { kty: "EC" };
  const valid = { delivery: "a.b.c", key };
  assert.deepEqual(parseDelivery(bytes(valid)), valid);
  assert.deepEqual(parseDelivery(bytes({ delivery: "x" })), { delivery: "x" });
  assert.deepEqual(issuerKey(parseDelivery(bytes(valid))), key);
  assert.throws(() => issuerKey(parseDelivery(bytes({ delivery: "x" }))), {
    name: "AssertionError",
    message: "La entrega inicial debe llevar la clave del emisor",
  });
  const broken = variants(valid, [
    ["delivery", 1],
    ["delivery", undefined],
    ["key", null],
    ["key", "k"],
    ["key", []],
    ["key", {}],
    ["key", { kty: 1 }],
  ]);
  for (const value of [null, [], "x", ...broken])
    assert.throws(() => parseDelivery(bytes(value)), {
      name: "AssertionError",
      message: "El sobre de la entrega no tiene la forma esperada",
    });
  assert.throws(() => parseDelivery(Buffer.from("{")), SyntaxError);
});

test("el sobre de una petición lleva el recibo y la petición", () => {
  const valid = { receiptId: "r", requestId: "p" };
  assert.deepEqual(parseRequest(bytes(valid)), valid);
  const broken = variants(valid, [
    ["receiptId", 1],
    ["receiptId", undefined],
    ["requestId", 2],
    ["requestId", undefined],
  ]);
  for (const value of [null, [], ...broken])
    assert.throws(() => parseRequest(bytes(value)), {
      name: "AssertionError",
      message: "El sobre de la petición no tiene la forma esperada",
    });
});

test("lo esperado lleva el recibo, sus posiciones y las dos listas de líneas visibles", () => {
  const valid = {
    receiptId: "r",
    positions: 16,
    firstVisible: [11],
    afterGrantVisible: [10, 11],
  };
  assert.deepEqual(parseExpectation(bytes(valid)), valid);
  assert.deepEqual(
    parseExpectation(bytes({ ...valid, firstVisible: [] })).firstVisible,
    [],
  );
  const broken = variants(valid, [
    ["receiptId", 1],
    ["receiptId", undefined],
    ["positions", "16"],
    ["positions", undefined],
    ["firstVisible", ["11"]],
    ["firstVisible", 11],
    ["firstVisible", { length: 0 }],
    ["firstVisible", undefined],
    ["afterGrantVisible", [10, "11"]],
    ["afterGrantVisible", undefined],
  ]);
  for (const value of [null, [], ...broken])
    assert.throws(() => parseExpectation(bytes(value)), {
      name: "AssertionError",
      message: "El archivo de lo esperado no tiene la forma esperada",
    });
});
