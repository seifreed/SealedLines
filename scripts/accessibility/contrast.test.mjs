import assert from "node:assert/strict";
import { test } from "node:test";
import { MINIMUM_RATIO, luminance, ratio } from "./contrast.mjs";

test("la luminancia sigue la fórmula WCAG", () => {
  assert.equal(luminance("#000000"), 0);
  assert.equal(luminance("#ffffff"), 1);
  // Los canales oscuros van por el tramo lineal de la fórmula (hasta 0,04045) y los demás por
  // la potencia: 0x0a queda a un lado y 0x0b al otro.
  assert.equal(luminance("#0a0a0a"), 0.003035269835488375);
  assert.equal(luminance("#0b0b0b"), 0.0033465357638991604);
  assert.equal(luminance("#0a0b0c"), 0.003304184574161733);
  // Cada canal pesa lo suyo.
  assert.equal(luminance("#ff0000"), 0.2126);
  assert.equal(luminance("#00ff00"), 0.7152);
  assert.equal(luminance("#0000ff"), 0.0722);
  assert.throws(() => luminance("#"), /Color sin canales/);
  assert.throws(() => luminance("#ffff"), /Color sin sus tres canales/);
});

test("la razón de contraste no depende del orden y va de 1 a 21", () => {
  assert.equal(ratio("#000000", "#ffffff"), 21);
  assert.equal(ratio("#ffffff", "#000000"), 21);
  assert.equal(ratio("#336699", "#336699"), 1);
});

test("el umbral AA separa #767676 de #777 sobre blanco", () => {
  assert.equal(MINIMUM_RATIO, 4.5);
  assert.ok(ratio("#767676", "#ffffff") >= MINIMUM_RATIO);
  assert.ok(ratio("#777777", "#ffffff") < MINIMUM_RATIO);
});
