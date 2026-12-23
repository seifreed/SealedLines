// Los textos del núcleo se reconocen por su entrada en `es`. Esta prueba lee
// las fuentes Rust: un texto nuevo o cambiado en el núcleo que no tenga
// entrada en el catálogo se enseñaría sin traducir, y aquí falla.
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { CATALOGS, LOCALES } from "./catalog";
import { coreKey, coreTextFor } from "./core";
import { es } from "./es";

const repo = join(import.meta.dirname, "../../..");
const desktop = "crates/desktop/src";

/** Fuentes donde el núcleo y su adaptador redactan lo que ve la persona. */
const sources = [
  ...readdirSync(join(repo, desktop), { recursive: true, encoding: "utf8" })
    .map((name) => name.replaceAll("\\", "/"))
    .filter((name) => name.endsWith(".rs") && !name.startsWith("tests"))
    .map((name) => `${desktop}/${name}`),
  "crates/protocol/src/error.rs",
  "crates/protocol/src/transcript/error.rs",
  "crates/protocol/src/codes/mod.rs",
  "crates/app/src/error.rs",
  "crates/app/src/phrase.rs",
  "src-tauri/src/ipc.rs",
];

/** Nombres del filtro del diálogo nativo de archivos: no pasan por la interfaz. */
const NATIVE = ["Conversación exportada", "Archivo SealedLines", "SealedLines"];

/**
 * Frases de un archivo Rust: cadenas que empiezan en mayúscula y llevan
 * minúsculas. Quedan fuera los comentarios, el registro de diagnóstico y los
 * códigos. Un dato intercalado (`{:02}`, `{short}`) se cambia por un valor.
 */
function phrases(file: string): string[] {
  const code = readFileSync(join(repo, file), "utf8")
    .replace(/^\s*\/\/.*$/gm, "")
    .replace(/tracing::\w+!\([\s\S]*?\);/g, "");
  return [...code.matchAll(/"((?:[^"\\]|\\.)*)"/g)]
    .map(([, text = ""]) => text)
    .filter((text) => /^\p{Lu}/u.test(text) && /\p{Ll}/u.test(text))
    .filter((text) => !NATIVE.includes(text))
    .map((text) => text.replace(/\{[^}]*\}/g, "7"));
}

const written = sources.flatMap(phrases);

it("núcleo: cada texto que redacta el núcleo tiene su entrada en el catálogo", () => {
  expect(written.length).toBeGreaterThan(100);
  expect(written.filter((text) => coreKey(text) === undefined)).toEqual([]);
});

it("núcleo: el catálogo no conserva entradas de textos que el núcleo ya no redacta", () => {
  const used = new Set(written.map(coreKey));
  const declared = Object.entries(es.core).flatMap(([group, texts]) =>
    Object.keys(texts).map((key) => `${group}.${key}`),
  );
  expect(declared.filter((key) => !used.has(key))).toEqual([]);
});

it("núcleo: un texto se da en el idioma activo y los datos intercalados se conservan", () => {
  const english = coreTextFor(CATALOGS.en);
  expect(english("Elige un modo")).toBe("Choose a mode");
  expect(english("El mensaje 07 coincide con el recibo inicial")).toBe(
    "Message 07 matches the initial receipt",
  );
  expect(
    english("Revisa la frase y su confirmación (15 caracteres a 512 bytes)"),
  ).toBe(
    "Check the passphrase and its confirmation (15 characters to 512 bytes)",
  );
  expect(english("El archivo tiene más de 50 000 registros")).toBe(
    "The file has more than 50 000 records",
  );
  // También los fallos que la interfaz guarda ya escritos.
  expect(english(es.errors.locked)).toBe(CATALOGS.en.errors.locked);
});

it("núcleo: un texto que no es del núcleo, o de otro grupo, se enseña como llega", () => {
  const english = coreTextFor(CATALOGS.en);
  expect(english("Texto ficticio de una persona")).toBe(
    "Texto ficticio de una persona",
  );
  expect(english("")).toBe("");
  expect(english("Recibo abc123…", "labels")).toBe("Receipt abc123…");
  // Una etiqueta escrita por la persona no se confunde con un fallo.
  expect(english("Elige un modo", "labels")).toBe("Elige un modo");
  expect(english("Recibo abc123…", "warnings")).toBe("Recibo abc123…");
});

it.each(LOCALES)(
  "núcleo: en «%s» el castellano del núcleo nunca se pierde ni se inventa",
  (locale) => {
    const translate = coreTextFor(CATALOGS[locale]);
    for (const text of written) {
      const shown = translate(text);
      expect(shown).not.toBe("");
      // Los datos intercalados llegan tal cual al texto traducido.
      if (text.includes("7") && !/\d/.test(text.replaceAll("7", "")))
        expect(shown).toContain("7");
      if (locale === "es") expect(shown).toBe(text);
    }
  },
);
