// La medida de contraste, entera y como proceso, sobre las hojas de estilos reales del producto
// copiadas a una carpeta temporal: lo que deja escrito, lo que dice y que la descripción de cada
// superficie (`accessibility/surfaces.mjs`) corresponde a su hoja. Quitar de esa descripción un
// texto, un fondo o una exención deja un color sin medir, y la medida falla.
import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { cp, mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { run } from "./lib/process.mjs";

const ROOT = fileURLToPath(new URL("..", import.meta.url));
const SCRIPT = join(ROOT, "scripts/accessibility.mjs");

/**
 * Lanza la medida en una carpeta con las hojas del producto y nada más.
 * @param {string[]} args
 * @param {(directory: string, result: ReturnType<typeof run>) => Promise<void>} check
 */
async function measured(args, check) {
  const directory = await mkdtemp(join(tmpdir(), "sealedlines-contrast-"));
  try {
    await cp(join(ROOT, "ui/src/styles"), join(directory, "ui/src/styles"), {
      recursive: true,
    });
    await cp(
      join(ROOT, "verify/web/style.css"),
      join(directory, "verify/web/style.css"),
    );
    // La carpeta del informe puede existir ya, de una medida anterior.
    if (args.length === 0) await mkdir(join(directory, "artifacts"));
    await check(
      directory,
      run(process.execPath, [SCRIPT, ...args], { cwd: directory }),
    );
  } finally {
    await rm(directory, { recursive: true });
  }
}

test("las hojas del producto cumplen: cada superficie y tema dice cuántos pares mide y deja el informe", async () => {
  await measured([], async (directory, result) => {
    assert.equal(result.status, 0, result.stderr);
    const report = JSON.parse(
      await readFile(join(directory, "artifacts/accessibility.json"), "utf8"),
    );
    assert.deepEqual(Object.keys(report), ["scope", "minimum", "results"]);
    assert.equal(
      report.scope,
      "Contraste de texto de cada par «texto, fondo» de las hojas de estilos, en cada tema; no sustituye renderizado, lector de pantalla ni zoom nativo.",
    );
    assert.equal(report.minimum, 4.5);
    /** @type {Map<string, number>} */
    const counts = new Map();
    for (const entry of report.results) {
      assert.deepEqual(Object.keys(entry), [
        "surface",
        "theme",
        "foreground",
        "background",
        "ratio",
      ]);
      assert.ok(entry.ratio >= 4.5, JSON.stringify(entry));
      const key = `${entry.surface} (${entry.theme})`;
      counts.set(key, (counts.get(key) ?? 0) + 1);
    }
    // Las tres medidas del producto, en su orden, y lo que dice de cada una.
    assert.deepEqual(
      [...counts.keys()],
      [
        "Aplicación de escritorio (claro)",
        "Verify en una página (claro)",
        "Verify en una página (oscuro)",
      ],
    );
    assert.equal(
      result.stdout,
      [...counts]
        .map(([key, count]) => `${key}: ${count} pares con razón ≥ 4,5:1.\n`)
        .join(""),
    );
  });
});

test("los pares que la hoja no dice por sí sola se miden uno a uno, y los dos temas de la página, igual", async () => {
  await measured([], async (directory, result) => {
    assert.equal(result.status, 0, result.stderr);
    const report = JSON.parse(
      await readFile(join(directory, "artifacts/accessibility.json"), "utf8"),
    );
    // Texto heredado sobre cada fondo en el escritorio, y los estados de los botones.
    /** @param {string} surface @param {string} theme */
    const pairs = (surface, theme) =>
      report.results
        .filter(
          (/** @type {{ surface: string, theme: string }} */ entry) =>
            entry.surface === surface && entry.theme === theme,
        )
        .map(
          (/** @type {{ foreground: string, background: string }} */ entry) =>
            `${entry.foreground} / ${entry.background}`,
        );
    const desktop = pairs("Aplicación de escritorio", "claro");
    // Escritos aquí otra vez a propósito: cada texto que hereda su fondo, sobre cada fondo.
    for (const text of [
      ":root",
      "a",
      "small",
      ".eyebrow",
      ".position",
      ".alias",
      ".notice",
      ".muted",
    ])
      for (const background of [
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
      ])
        assert.ok(
          desktop.includes(`${text} / ${background}`),
          `${text} / ${background}`,
        );
    for (const pair of [
      "button / button",
      "button / button:hover",
      ".danger / button",
      ".danger / button:hover",
      ".primary / .primary:hover",
    ])
      assert.ok(desktop.includes(pair), pair);
    const light = pairs("Verify en una página", "claro");
    assert.deepEqual(pairs("Verify en una página", "oscuro"), light);
    for (const text of ["body", ".offline", ".hint", ".code", ".gap"])
      for (const background of ["body", ".valid", ".invalid", ".notices"])
        assert.ok(light.includes(`${text} / ${background}`), text);
  });
});

test("un argumento se rechaza con 2 sin medir ni escribir nada", async () => {
  await measured(["--fix"], async (directory, result) => {
    assert.equal(result.status, 2);
    assert.equal(result.stdout, "");
    assert.equal(
      result.stderr,
      "Opción desconocida: --fix. Uso: accessibility.mjs\n",
    );
    assert.equal(existsSync(join(directory, "artifacts")), false);
  });
});

test("una hoja que deja de cumplir detiene la medida con su motivo y sin informe", async () => {
  const directory = await mkdtemp(join(tmpdir(), "sealedlines-contrast-"));
  try {
    await cp(join(ROOT, "ui/src/styles"), join(directory, "ui/src/styles"), {
      recursive: true,
    });
    await mkdir(join(directory, "verify/web"), { recursive: true });
    const page = await readFile(join(ROOT, "verify/web/style.css"), "utf8");
    // Un color nuevo que nadie mide.
    await writeFile(
      join(directory, "verify/web/style.css"),
      `${page}\n.nuevo { color: #123456; }\n`,
    );
    const result = run(process.execPath, [SCRIPT], { cwd: directory });
    assert.equal(result.status, 1);
    assert.match(
      result.stderr,
      /Verify en una página \(claro\): colores sin medir/,
    );
    assert.match(result.stderr, /\.nuevo \(texto\)/);
    assert.equal(result.stdout, "");
    assert.equal(existsSync(join(directory, "artifacts")), false);
  } finally {
    await rm(directory, { recursive: true });
  }
});
