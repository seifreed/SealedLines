// Frontera del núcleo: los módulos que comprueban la cadena no dependen de Node ni del navegador,
// y los contratos les llegan inyectados por el adaptador de cada entorno.
import assert from "node:assert/strict";
import { readFile, readdir } from "node:fs/promises";
import { test } from "node:test";
import { createVerifier } from "../chain.mjs";
import { SCHEMAS } from "../contracts.mjs";
import { VerifyError, diagnosis, inFile } from "../errors.mjs";
import { isRecord } from "../guards.mjs";
import { loadValidators } from "../schemas.mjs";
import { VERIFY_DIR, fails, fixed } from "./support.mjs";

/** Adaptadores de Node: disco, terminal, compilación de `schemas/` y entrada como biblioteca. */
const NODE_ADAPTERS = ["cli.mjs", "input.mjs", "schemas.mjs", "verify.mjs"];
/** Bibliotecas que el núcleo puede usar: funcionan igual en Node y en un navegador. */
const LIBRARIES = ["@sd-jwt/core", "jose", "jsonc-parser"];
const COMMENTS = /\/\*[\s\S]*?\*\/|^\s*\/\/.*$/gm;
const IMPORTED =
  /^\s*(?:import|export)\b[^;'"]*?\bfrom\s*["']([^"']+)["']|^\s*import\s*["']([^"']+)["']|\bimport\(\s*["']([^"']+)["']\s*\)/gm;
/** Globales que solo existen en Node o solo en una página. */
const PLATFORM_GLOBALS =
  /\b(?:process|Buffer|require|__dirname|__filename|document|window|navigator|location|localStorage|sessionStorage|HTMLElement|FileReader|fetch|XMLHttpRequest)\b/;

/**
 * Código de un módulo, sin comentarios.
 * @param {string} name
 * @param {URL} [directory]
 */
const code = async (name, directory = VERIFY_DIR) =>
  (await readFile(new URL(name, directory), "utf8")).replace(COMMENTS, "");

/**
 * Módulos que importa un código.
 * @param {string} source
 * @returns {string[]}
 */
const imports = (source) =>
  [...source.matchAll(IMPORTED)].map(
    ([, from, bare, dynamic]) => from ?? bare ?? dynamic ?? "",
  );

/** @param {URL} directory */
const modules = async (directory) =>
  (await readdir(directory)).filter(
    (name) => name.endsWith(".mjs") && !name.endsWith(".test.mjs"),
  );

test("núcleo: ningún módulo importa Node, un adaptador ni usa globales de Node o del DOM", async () => {
  const all = await modules(VERIFY_DIR);
  const core = all.filter((name) => !NODE_ADAPTERS.includes(name));
  assert.deepEqual(
    NODE_ADAPTERS.filter((name) => !all.includes(name)),
    [],
  );
  assert.ok(core.includes("chain.mjs") && core.includes("document.mjs"));
  const allowed = [...LIBRARIES, ...core.map((name) => `./${name}`)];
  for (const name of core) {
    const source = await code(name);
    assert.deepEqual(
      imports(source).filter((imported) => !allowed.includes(imported)),
      [],
      `${name} importa algo que no es del núcleo`,
    );
    // Los nombres de los módulos importados no son usos: `./document.mjs` no es el DOM.
    assert.doesNotMatch(source.replace(IMPORTED, ""), PLATFORM_GLOBALS, name);
  }
});

test("núcleo: los adaptadores de Node sí se detectan, y la página no importa Node", async () => {
  // La misma medida, aplicada a lo que sí depende de Node, lo señala: la prueba anterior no pasa en vacío.
  assert.ok(imports(await code("schemas.mjs")).includes("node:fs"));
  assert.match(await code("cli.mjs"), PLATFORM_GLOBALS);
  const web = new URL("web/", VERIFY_DIR);
  const pages = await modules(web);
  assert.ok(pages.includes("app.mjs") && pages.includes("view.mjs"));
  for (const name of pages) {
    const imported = imports(await code(name, web));
    assert.deepEqual(
      imported.filter(
        (source) =>
          source.startsWith("node:") ||
          NODE_ADAPTERS.some((adapter) => source.endsWith(`/${adapter}`)),
      ),
      [],
      `web/${name} importa un adaptador de Node`,
    );
  }
});

test("núcleo: el verificador usa los contratos que se le inyectan", async () => {
  const initial = await fixed("01-inicial");
  // Los contratos se compilan una vez: cada llamada recibe los mismos.
  assert.equal(loadValidators(), loadValidators());
  const real = createVerifier(loadValidators());
  assert.equal((await real.verifyChain(initial)).format, 1);
  assert.equal(real.readDocument("envelope", initial).kind, "initial");

  /** @type {string[]} */
  const asked = [];
  const refusing = { ...loadValidators() };
  for (const name of SCHEMAS) refusing[name] = () => asked.push(name) === 0;
  const strict = createVerifier(refusing);
  assert.throws(
    () => strict.readDocument("envelope", initial),
    fails("E_SCHEMA"),
  );
  await assert.rejects(strict.verifyChain(initial), fails("E_SCHEMA", 1));
  assert.deepEqual(asked, ["envelope", "envelope"]);
});

test("núcleo: un fallo se atribuye al archivo del paso más interno que lo anotó", () => {
  const failing = () => {
    throw new VerifyError("E_JSON");
  };
  assert.throws(
    () => inFile(3, () => inFile(1, failing)),
    (error) => {
      assert.deepEqual(diagnosis(error), { code: "E_JSON", file: 1 });
      return true;
    },
  );
  assert.equal(
    inFile(2, () => "sin fallo"),
    "sin fallo",
  );
});

test("núcleo: un objeto JSON no es `null`, ni una lista, ni un valor suelto", () => {
  assert.equal(isRecord({}), true);
  assert.equal(isRecord({ v: 1 }), true);
  for (const other of [null, undefined, [], [{}], "texto", 0, true])
    assert.equal(isRecord(other), false, JSON.stringify(other));
});

test("núcleo: un solo diagnóstico para la línea de órdenes y la página", () => {
  const rejected = new VerifyError("E_CHAIN");
  rejected.file = 2;
  assert.deepEqual(diagnosis(rejected), { code: "E_CHAIN", file: 2 });
  assert.deepEqual(diagnosis(new VerifyError("E_READ")), {
    code: "E_READ",
    file: null,
  });
  for (const other of [new Error("x"), "texto", null, { code: "E_CHAIN" }])
    assert.deepEqual(diagnosis(other), { code: "E_INTERNAL", file: null });
  // Un código que alguien haya escrito después en el error no llega a la salida.
  const forged = Object.assign(new VerifyError("E_CHAIN"), {
    code: "TEXTO_AJENO",
    file: 3,
  });
  assert.deepEqual(diagnosis(forged), { code: "E_INTERNAL", file: null });
});
