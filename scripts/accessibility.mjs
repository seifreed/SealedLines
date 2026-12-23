import assert from "node:assert/strict";
import { readFile, mkdir, writeFile } from "node:fs/promises";

const css = await readFile("ui/src/style.css", "utf8");
const rules = new Map();
for (const [, selectors, body] of css.matchAll(/([^{}]+)\{([^{}]*)\}/g))
  for (const selector of selectors.split(",")) {
    const name = selector.trim();
    rules.set(name, (rules.get(name) ?? "") + body);
  }
function color(selector, property) {
  const body = rules.get(selector);
  assert.ok(body, `Falta la regla ${selector}`);
  const value = body.match(
    new RegExp(
      `(?:^|;)\\s*${property}:\\s*(#[0-9a-f]{3}(?:[0-9a-f]{3})?|white)\\s*;`,
      "i",
    ),
  )?.[1];
  assert.ok(value, `Revisa el color ${selector} ${property}`);
  return value === "white"
    ? "#ffffff"
    : value.length === 4
      ? "#" + [...value.slice(1)].map((c) => c + c).join("")
      : value;
}
function luminance(hex) {
  const channels = hex
    .slice(1)
    .match(/../g)
    .map((part) => parseInt(part, 16) / 255)
    .map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return channels[0] * 0.2126 + channels[1] * 0.7152 + channels[2] * 0.0722;
}
assert.equal(luminance("#000000"), 0);
assert.equal(luminance("#ffffff"), 1);
const pairs = [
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
const results = pairs.map(([foreground, background]) => {
  const a = luminance(color(foreground, "color")),
    b = luminance(color(background, "background"));
  const ratio = (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
  assert.ok(
    ratio >= 4.5,
    `${foreground} sobre ${background}: contraste ${ratio.toFixed(2)}`,
  );
  return { foreground, background, ratio: Number(ratio.toFixed(2)) };
});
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
