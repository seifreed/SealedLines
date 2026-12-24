// Las superficies del producto cuyo contraste se mide, y lo que la hoja de estilos no dice de
// ellas: sobre qué fondos puede caer un texto que no pinta el suyo.

/** @import { Pair, Surface } from "./pairs.mjs" */

/**
 * Todos los pares de unos textos con unos fondos. No se supone en qué contenedor acaba cada
 * texto: se mide sobre todos.
 * @param {string[]} texts
 * @param {string[]} backgrounds
 * @returns {Pair[]}
 */
export const across = (texts, backgrounds) =>
  texts.flatMap((text) =>
    backgrounds.map((background) => /** @type {Pair} */ ([text, background])),
  );

/** @type {Surface} */
const DESKTOP = {
  name: "Aplicación de escritorio",
  stylesheet: "ui/src/styles/index.css",
  themes: [{ name: "claro", conditions: [] }],
  contexts: [
    ...across(
      // Texto que hereda el fondo de su contenedor.
      [
        ":root",
        "a",
        "small",
        ".eyebrow",
        ".position",
        ".alias",
        ".notice",
        ".muted",
      ],
      [
        ":root",
        "header",
        ".preview-panel",
        ".import-help",
        ".date-order",
        ".import-records li",
        ".messages li",
        ".messages .private",
        ".warning",
        ".error",
        "dialog",
      ],
    ),
    // Variantes y estados de los botones.
    ...across(["button", ".danger"], ["button", "button:hover"]),
    [".primary", ".primary:hover"],
  ],
  bare: [
    [".qr-code", "imagen del código QR; no lleva texto"],
    [".camera", "vídeo de la cámara; no lleva texto"],
    ["dialog::backdrop", "velo translúcido; el texto va en dialog"],
  ],
  unmeasured: [],
};

/** @type {Surface} */
const VERIFY_PAGE = {
  name: "Verify en una página",
  stylesheet: "verify/web/style.css",
  themes: [
    { name: "claro", conditions: [] },
    { name: "oscuro", conditions: ["@media (prefers-color-scheme: dark)"] },
  ],
  contexts: across(
    ["body", ".offline", ".hint", ".code", ".gap"],
    ["body", ".valid", ".invalid", ".notices"],
  ),
  bare: [],
  unmeasured: [],
};

/** @type {Surface[]} */
export const SURFACES = [DESKTOP, VERIFY_PAGE];
