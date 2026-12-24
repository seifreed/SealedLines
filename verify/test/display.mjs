// Texto de un recibo tal como se enseña: los casos de `contracts/shown-text.json` son los mismos
// que comprueban el núcleo Rust, la página (`web/test/shown.mjs`), el escritorio y Android.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { escapeUnsafe } from "../display.mjs";

/** @typedef {{ text: string } | { code: string }} Segment */
/** @typedef {{ name: string, text: string, segments: Segment[] }} Case */

/** @type {{ cases: Case[] }} */
const shared = JSON.parse(
  readFileSync(
    new URL("../../contracts/shown-text.json", import.meta.url),
    "utf8",
  ),
);
const HEXADECIMAL = 16;

test("display: la salida de la línea de órdenes no deja pasar ningún carácter señalado", () => {
  for (const { name, text, segments } of shared.cases) {
    // `cli.mjs` escapa el JSON ya escrito, donde los controles C0 van escapados por JSON.
    const shown = escapeUnsafe(JSON.stringify(text));
    for (const segment of segments)
      if ("code" in segment)
        assert.ok(
          !shown.includes(
            String.fromCodePoint(
              Number.parseInt(segment.code.slice("U+".length), HEXADECIMAL),
            ),
          ),
          name,
        );
  }
});
