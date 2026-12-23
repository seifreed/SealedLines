import assert from "node:assert/strict";
import { readFile, mkdir, writeFile } from "node:fs/promises";

const LITERAL = "#[0-9a-f]{3}(?:[0-9a-f]{3})?|white";
const REFERENCE = "var\\(\\s*--[\\w-]+\\s*\\)";
const MINIMUM_RATIO = 4.5;
// Pares «texto, fondo» que la interfaz muestra juntos.
const PAIRS = [
  [":root", ":root"],
  ["button", "button"],
  ["button", "button:hover"],
  [".primary", ".primary"],
  [".primary", ".primary:hover"],
  [".danger", "button"],
  ["input", "input"],
  [".warning", ".warning"],
  [".error", ".error"],
  [".messages .private", ".messages .private"],
  ["small", ":root"],
  ["small", ".preview-panel"],
  [".alias", ".messages li"],
  [".position", ".messages li"],
  [".eyebrow", ":root"],
  [".notice", ":root"],
  [".muted", ":root"],
  ["a", ":root"],
  ["dialog", "dialog"],
];

/**
 * Agrupa las declaraciones de una hoja de estilos por selector.
 * @param {string} css Texto de la hoja, sin reglas anidadas.
 * @returns {Map<string, string>} Declaraciones concatenadas de cada selector.
 */
export function parseRules(css) {
  const rules = new Map();
  for (const [, selectors, body] of css.matchAll(/([^{}]+)\{([^{}]*)\}/g))
    for (const selector of selectors.split(",")) {
      const name = selector.trim();
      rules.set(name, (rules.get(name) ?? "") + body);
    }
  return rules;
}

/**
 * @param {string} body
 * @param {string} property
 */
const declared = (body, property) =>
  body.match(
    new RegExp(
      `(?:^|;)\\s*${property}:\\s*(${LITERAL}|${REFERENCE})\\s*;`,
      "i",
    ),
  )?.[1];

/** @param {string} literal */
function normalize(literal) {
  if (literal === "white") return "#ffffff";
  if (literal.length === 4)
    return "#" + [...literal.slice(1)].map((c) => c + c).join("");
  return literal;
}

// Sigue una cadena de `var(--x)` por las variables de `:root` hasta un color literal.
/**
 * @param {Map<string, string>} rules
 * @param {string} value
 * @param {string[]} [seen]
 * @returns {string}
 */
function resolve(rules, value, seen = []) {
  const name = /^var\(\s*(--[\w-]+)\s*\)$/i.exec(value)?.[1];
  if (!name) return value;
  assert.ok(!seen.includes(name), `Variable circular ${name}`);
  const next = declared(rules.get(":root") ?? "", name);
  assert.ok(next, `Revisa la variable ${name} de :root`);
  return resolve(rules, next, [...seen, name]);
}

/**
 * Color de una propiedad de un selector, como `#rrggbb`. Admite colores hexadecimales,
 * `white` y `var(--x)` cuando la variable está definida en `:root`.
 * @param {Map<string, string>} rules Reglas de {@link parseRules}.
 * @param {string} selector Selector exacto de la regla.
 * @param {string} property Propiedad CSS (`color`, `background`…).
 * @returns {string} Color en hexadecimal de seis dígitos.
 */
export function color(rules, selector, property) {
  const body = rules.get(selector);
  assert.ok(body, `Falta la regla ${selector}`);
  const value = declared(body, property);
  assert.ok(value, `Revisa el color ${selector} ${property}`);
  return normalize(resolve(rules, value));
}

/**
 * Luminancia relativa WCAG de un color.
 * @param {string} hex Color `#rrggbb`.
 * @returns {number} Valor entre 0 (negro) y 1 (blanco).
 */
export function luminance(hex) {
  const parts = hex.slice(1).match(/../g);
  assert.ok(parts, "Color sin canales");
  const channels = parts
    .map((part) => parseInt(part, 16) / 255)
    .map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return channels[0] * 0.2126 + channels[1] * 0.7152 + channels[2] * 0.0722;
}

/**
 * Razón de contraste WCAG de cada par «texto, fondo»; falla si alguna no llega a 4,5:1.
 * @param {Map<string, string>} rules Reglas de {@link parseRules}.
 * @param {string[][]} [pairs] Pares de selectores `[texto, fondo]`.
 * @returns {{ foreground: string, background: string, ratio: number }[]} Razón de cada par.
 */
export function contrasts(rules, pairs = PAIRS) {
  return pairs.map(([foreground, background]) => {
    const a = luminance(color(rules, foreground, "color"));
    const b = luminance(color(rules, background, "background"));
    const ratio = (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
    assert.ok(
      ratio >= MINIMUM_RATIO,
      `${foreground} sobre ${background}: contraste ${ratio.toFixed(2)}`,
    );
    return { foreground, background, ratio: Number(ratio.toFixed(2)) };
  });
}

/**
 * Comprueba el contraste de la paleta de `ui/src/style.css` y lo deja en
 * `artifacts/accessibility.json`.
 * @returns {Promise<number>} Código de salida.
 */
export async function main() {
  assert.equal(luminance("#000000"), 0);
  assert.equal(luminance("#ffffff"), 1);
  const results = contrasts(
    parseRules(await readFile("ui/src/style.css", "utf8")),
  );
  await mkdir("artifacts", { recursive: true });
  await writeFile(
    "artifacts/accessibility.json",
    JSON.stringify(
      {
        scope:
          "Contraste de pares explícitos de la paleta CSS; no sustituye renderizado, lector de pantalla ni zoom nativo.",
        results,
      },
      null,
      2,
    ) + "\n",
  );
  console.log(
    `Contraste de texto AA: ${results.length} pares CSS con razón ≥ 4,5:1.`,
  );
  return 0;
}

if (import.meta.main) process.exitCode = await main();
