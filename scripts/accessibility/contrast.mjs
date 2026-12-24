// Contraste de texto según WCAG 2.2 (criterio 1.4.3, nivel AA).
import assert from "node:assert/strict";

export const MINIMUM_RATIO = 4.5;

/**
 * Luminancia relativa WCAG de un color.
 * @param {string} hex Color `#rrggbb`.
 * @returns {number} Valor entre 0 (negro) y 1 (blanco).
 */
export function luminance(hex) {
  const parts = hex.slice(1).match(/../g);
  assert.ok(parts, "Color sin canales");
  const [red, green, blue] = parts
    .map((part) => parseInt(part, 16) / 255)
    .map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  assert.ok(
    red !== undefined && green !== undefined && blue !== undefined,
    "Color sin sus tres canales",
  );
  return red * 0.2126 + green * 0.7152 + blue * 0.0722;
}

/**
 * Razón de contraste WCAG entre dos colores, sin redondear.
 * @param {string} one Color `#rrggbb`.
 * @param {string} other Color `#rrggbb`.
 * @returns {number} Entre 1 (iguales) y 21 (negro sobre blanco).
 */
export function ratio(one, other) {
  const a = luminance(one);
  const b = luminance(other);
  return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
}
