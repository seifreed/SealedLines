// La tabla de dependencias del proyecto, entera y escrita otra vez: las demás pruebas parten de
// ella, así que sin esta un permiso de más o de menos en la tabla no haría fallar nada. Cambiar
// lo que una capa puede declarar exige cambiar la tabla y esta prueba, a la vista de quien revise.
import assert from "node:assert/strict";
import { test } from "node:test";
import { RULES } from "./dependencies.mjs";

/** @type {[string, { project: string[], external: string[] | null }][]} */
const TABLE = [
  [
    "sealedlines-protocol",
    {
      project: [],
      external: [
        "affinidi-sd-jwt",
        "base64",
        "jsonschema",
        "jsonwebtoken",
        "p256",
        "rand",
        "regex",
        "serde",
        "serde_json",
        "tracing",
        "unicode-normalization",
        "uuid",
        "zeroize",
      ],
    },
  ],
  [
    "sealedlines-app",
    { project: ["sealedlines-protocol"], external: ["tracing", "zeroize"] },
  ],
  [
    "sealedlines-store",
    {
      project: ["sealedlines-app", "sealedlines-protocol"],
      external: [
        "getrandom",
        "libc",
        "rusqlite",
        "tempfile",
        "tracing",
        "windows-sys",
        "zeroize",
      ],
    },
  ],
  [
    "sealedlines-desktop",
    {
      project: ["sealedlines-app", "sealedlines-protocol"],
      external: ["base64", "serde", "tracing", "uuid", "zeroize"],
    },
  ],
  [
    "sealedlines-qr",
    {
      project: ["sealedlines-app", "sealedlines-protocol"],
      external: ["qrcode", "rqrr"],
    },
  ],
  [
    "sealedlines-verifier",
    {
      project: ["sealedlines-protocol", "sealedlines-app", "sealedlines-qr"],
      external: ["serde", "serde_json"],
    },
  ],
  [
    "sealedlines-mobile",
    { project: ["sealedlines-verifier"], external: ["jni"] },
  ],
  ["sealedlines-ios", { project: ["sealedlines-verifier"], external: [] }],
  ["sealedlines-diagnostics", { project: [], external: null }],
  [
    "sealedlines",
    {
      project: [
        "sealedlines-desktop",
        "sealedlines-store",
        "sealedlines-qr",
        "sealedlines-diagnostics",
      ],
      external: null,
    },
  ],
];

test("la tabla de dependencias dice, crate a crate, con quién puede hablar cada capa", () => {
  assert.deepEqual([...RULES], TABLE);
});
