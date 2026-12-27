// Interfaz de línea de órdenes: salida, códigos de salida y escape para terminal.
import { fileURLToPath } from "node:url";
import assert from "node:assert/strict";
import { test } from "node:test";
import {
  readdir,
  mkdtemp,
  writeFile,
  rm,
  mkdir,
  copyFile,
  symlink,
} from "node:fs/promises";
import { existsSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { spawnSync } from "node:child_process";
import {
  bytes,
  fresh,
  newCase,
  parsed,
  VERIFY_DIR,
  withFlippedSignature,
} from "./support.mjs";
import { isMarked, written } from "./shown-text.mjs";

/**
 * @import { SpawnSyncReturns } from "node:child_process"
 * @import { ErrorCode } from "../errors.mjs"
 */

/**
 * Rutas de los tres archivos del caso nuevo.
 * @typedef {Record<(typeof FILES)[number], string>} Paths
 */

const FILES = /** @type {const} */ (["initial", "request", "grant"]);
const cliPath = fileURLToPath(new URL("cli.mjs", VERIFY_DIR));
/** Plazo de una ejecución: una orden colgada es un fallo de la prueba, no una espera sin fin. */
const CLI_TIMEOUT_MS = 60_000;
/**
 * @param {string[]} args
 * @param {string} [script]
 */
const runCli = (args, script = cliPath) =>
  spawnSync(process.execPath, [script, ...args], {
    encoding: "utf8",
    timeout: CLI_TIMEOUT_MS,
  });
/**
 * @param {ErrorCode} code
 * @param {number} [file]
 */
const line = (code, file) =>
  `No se pudo verificar (${code}${file ? `, archivo ${file}` : ""}). No se muestra contenido.\n`;
const USAGE =
  "Uso: node verify/cli.mjs inicial.slines [peticion.slines ampliacion.slines] [--receipt-id IDENTIFICADOR] [--show-text] [--help]\n";
// La igualdad exacta de stderr demuestra que no hay contenido, rutas ni argumentos en el mensaje.
/**
 * @param {SpawnSyncReturns<string>} result
 * @param {ErrorCode} code
 * @param {number} [file]
 */
const rejected = (result, code, file) => {
  assert.equal(result.status, 1);
  assert.equal(result.stdout, "");
  assert.equal(result.stderr, line(code, file));
};
/** @param {SpawnSyncReturns<string>} result */
const usage = (result) => {
  assert.equal(result.status, 2);
  assert.equal(result.stdout, "");
  assert.equal(result.stderr, USAGE);
};
/** @param {(paths: Paths, dir: string) => Promise<void>} action */
async function withFiles(action) {
  const dir = await mkdtemp(join(tmpdir(), "sealedlines-verify-test-"));
  try {
    /** @type {Paths} */
    const paths = {
      initial: join(dir, "initial.slines"),
      request: join(dir, "request.slines"),
      grant: join(dir, "grant.slines"),
    };
    for (const name of FILES) await writeFile(paths[name], newCase[name]);
    await action(paths, dir);
  } finally {
    await rm(dir, { recursive: true });
  }
}
test("CLI: resumen sin cuerpos ni alias por defecto, texto explícito, stderr vacío", () =>
  withFiles(async ({ initial, request, grant }, dir) => {
    const summary = runCli([initial]);
    assert.equal(summary.status, 0);
    assert.equal(summary.stderr, "");
    assert.ok(!summary.stdout.includes("Mensaje nuevo"));
    assert.ok(!summary.stdout.includes("alias"));
    const parsed = JSON.parse(summary.stdout);
    assert.deepEqual(parsed.lines, [
      { kind: "private", position: 1 },
      { kind: "private", position: 2 },
      { kind: "revealed", position: 3 },
    ]);
    assert.equal(parsed.comparison, "pendiente");
    const shown = runCli([initial, "--show-text"]);
    assert.equal(shown.status, 0);
    assert.equal(shown.stderr, "");
    assert.deepEqual(JSON.parse(shown.stdout).lines[2], {
      kind: "revealed",
      position: 3,
      alias: "B",
      text: "Mensaje nuevo",
    });
    assert.ok(!shown.stdout.includes("PRIVADO_NUEVO_01"));
    const chain = runCli([initial, request, grant]);
    assert.equal(chain.status, 0);
    assert.equal(chain.stderr, "");
    assert.ok(!chain.stdout.includes("Contexto nuevo"));
    assert.ok(!chain.stdout.includes("alias"));
    assert.deepEqual(
      JSON.parse(chain.stdout).lines.map(
        (/** @type {{ kind: string }} */ l) => l.kind,
      ),
      ["private", "revealed", "revealed"],
    );
    const matched = runCli([initial, "--receipt-id", parsed.receipt_id]);
    assert.equal(matched.status, 0);
    assert.equal(
      JSON.parse(matched.stdout).comparison,
      "identificador coincidente",
    );
    // La referencia se coteja sin los blancos que la rodean, como en la página.
    const pasted = runCli([initial, "--receipt-id", ` ${parsed.receipt_id}\n`]);
    assert.equal(pasted.status, 0);
    assert.equal(
      JSON.parse(pasted.stdout).comparison,
      "identificador coincidente",
    );
    // Un archivo que no cabe en una sola lectura llega entero: los blancos iniciales son JSON
    // válido, y el recibo queda detrás de ellos.
    const padded = join(dir, "con-blancos.slines");
    await writeFile(
      padded,
      Buffer.concat([Buffer.alloc(200_000, 32), newCase.initial]),
    );
    const read = runCli([padded]);
    assert.equal(read.status, 0);
    assert.deepEqual(JSON.parse(read.stdout), parsed);
    const help = runCli(["--help"]);
    assert.equal(help.status, 0);
    assert.equal(help.stdout, USAGE);
    assert.equal(help.stderr, "");
  }));
test("CLI: cada fallo sale con código, índice de archivo y nada más", () =>
  withFiles(async ({ initial, request, grant }, dir) => {
    const secret = join(dir, "NOMBRE_PRIVADO.slines");
    await writeFile(
      secret,
      bytes({ v: 1, kind: "initial", secret: "NO_IMPRIMIR" }),
    );
    const invalid = runCli([secret, "--show-text"]);
    rejected(invalid, "E_SCHEMA", 1);
    rejected(runCli([join(dir, "no-existe.slines")]), "E_READ", 1);
    rejected(runCli([dir]), "E_READ", 1);
    rejected(
      runCli([initial, request, join(dir, "no-existe.slines")]),
      "E_READ",
      3,
    );
    const big = join(dir, "grande.slines");
    await writeFile(big, Buffer.alloc(12 * 1024 * 1024 + 1, 32));
    rejected(runCli([big]), "E_SIZE", 1);
    // Justo en el límite se lee entero: lo que falla ya no es el tamaño.
    await writeFile(big, Buffer.alloc(12 * 1024 * 1024, 32));
    rejected(runCli([big]), "E_JSON", 1);
    await writeFile(big, "");
    rejected(runCli([big]), "E_SIZE", 1);
    // Solo blancos alrededor de la referencia no son una referencia: no coincide con ninguna.
    rejected(runCli([initial, "--receipt-id", " "]), "E_RECEIPT_MISMATCH", 1);
    // Un anidamiento que desbordaría la pila es un archivo no válido, no un fallo interno.
    const deep = join(dir, "anidado.slines");
    await writeFile(deep, "[".repeat(100_000));
    rejected(runCli([deep]), "E_JSON", 1);
    rejected(runCli([initial, deep, grant]), "E_JSON", 2);
    rejected(
      runCli([initial, "--receipt-id", "REFERENCIA_AJENA"]),
      "E_RECEIPT_MISMATCH",
      1,
    );
    // Una referencia es base64url y puede empezar por «--»: se coteja, no se toma por opción.
    rejected(
      runCli([initial, "--receipt-id", "--REFERENCIA_AJENA"]),
      "E_RECEIPT_MISMATCH",
      1,
    );
    // Fallo en un conjunto de tres archivos: el índice señala el archivo responsable.
    rejected(runCli([initial, secret, grant]), "E_SCHEMA", 2);
    rejected(runCli([initial, grant, request]), "E_KIND", 2);
    rejected(runCli([initial, request, request]), "E_KIND", 3);
    const envelope = parsed(newCase.grant);
    const tampered = join(dir, "alterada.slines");
    await writeFile(
      tampered,
      bytes({
        ...envelope,
        delivery: withFlippedSignature(envelope.delivery, 5),
      }),
    );
    rejected(runCli([initial, request, tampered]), "E_OUTER_SIGNATURE", 3);
    rejected(runCli([tampered]), "E_KIND", 1);
  }));
test("CLI: un enlace simbólico no se sigue, apunte a lo que apunte y en cualquier posición", (t) =>
  withFiles(async ({ initial, request, grant }, dir) => {
    const link = join(dir, "enlace.slines");
    try {
      await symlink(grant, link, "file");
    } catch (error) {
      // Windows solo deja crear enlaces con privilegio o en modo de desarrollador.
      assert.ok(error instanceof Error && "code" in error);
      assert.equal(error.code, "EPERM");
      t.skip("este sistema no permite crear enlaces simbólicos");
      return;
    }
    // Sin el enlace la cadena es válida: lo único que cambia es cómo se llega al archivo.
    assert.equal(runCli([initial, request, grant]).status, 0);
    rejected(runCli([initial, request, link]), "E_READ", 3);
    const first = join(dir, "inicial-enlazada.slines");
    await symlink(initial, first, "file");
    rejected(runCli([first]), "E_READ", 1);
    const dangling = join(dir, "enlace-roto.slines");
    await symlink(join(dir, "no-existe.slines"), dangling, "file");
    rejected(runCli([dangling]), "E_READ", 1);
  }));
test(
  "CLI: un dispositivo no es un archivo regular: no se abre ni se lee, esté donde esté",
  {
    skip:
      process.platform === "win32" &&
      "en Windows `/dev/null` no es una ruta: el dispositivo se llama de otro modo",
  },
  () =>
    withFiles(async ({ initial, request }) => {
      // Leído, un dispositivo vacío sería un archivo de cero bytes y un veredicto (`E_SIZE`):
      // se rechaza antes, porque no se ha podido comprobar nada.
      rejected(runCli(["/dev/null"]), "E_READ", 1);
      rejected(runCli([initial, request, "/dev/null"]), "E_READ", 3);
    }),
);
test("CLI: los errores de uso muestran la línea de uso y salen con 2", () =>
  withFiles(async ({ initial, request }, dir) => {
    usage(runCli([]));
    usage(runCli([initial, request]));
    usage(runCli([initial, request, request, request]));
    usage(runCli([initial, "--opcion-desconocida"]));
    usage(runCli([initial, "--receipt-id"]));
    usage(runCli([initial, "--receipt-id", "a", "--receipt-id", "b"]));
    // Una opción de la orden no es el valor de `--receipt-id`: ahí falta la referencia.
    usage(runCli([initial, "--receipt-id", "--show-text"]));
    usage(runCli([initial, "--receipt-id", "--help"]));
    usage(runCli([initial, "--receipt-id", "--receipt-id"]));
    usage(runCli(["--receipt-id", "--show-text", initial]));
    // Una opción desconocida no se toma por un archivo, tampoco si con ella salen tres.
    usage(runCli([initial, request, "--opcion-desconocida"]));
    usage(runCli(["--opcion-desconocida"]));
    // Un uso incorrecto no llega a abrir archivos ni menciona el argumento.
    usage(runCli([join(dir, "no-existe.slines"), "--SECRETO_EN_ARGV"]));
  }));
// Lo que alteraría un terminal es lo que señalan los cuatro verificadores: la lista cerrada de
// `contracts/shown-text.json`, que `test/display.mjs` compara punto a punto con el producto. El
// tabulador no está en ella porque compone el texto, pero en la salida va como escape de JSON:
// suelto tampoco debe aparecer.
const TAB = 0x09;
/**
 * Caracteres de una salida que alterarían un terminal, escritos como `U+XXXX`.
 * @param {string} output
 * @returns {string[]}
 */
const terminalUnsafe = (output) =>
  [...output]
    .map((character) => character.codePointAt(0) ?? 0)
    .filter((point) => point === TAB || isMarked(point))
    .map(written);
test("CLI: --show-text nombra lo que alteraría un terminal y conserva el resto del texto", async () => {
  const text =
    "a\u001b[31mb\u009b2Jc\u202ed\u2028e\u007ff\u2029g\u0085h\u2066i\u2069j\ufeffk\u200fl\u200bm\u2060n\to\np";
  const named =
    "aU+001B[31mbU+009B2JcU+202EdU+2028eU+007FfU+2029gU+0085hU+2066iU+2069jU+FEFFkU+200FlU+200BmU+2060n\to\np";
  const hostile = await fresh(text);
  const dir = await mkdtemp(join(tmpdir(), "sealedlines-verify-test-"));
  try {
    const input = join(dir, "initial.slines");
    await writeFile(input, hostile.initial);
    const shown = runCli([input, "--show-text"]);
    assert.equal(shown.status, 0);
    assert.equal(shown.stderr, "");
    // Ningún carácter señalado ni tabulador suelto llega al terminal.
    assert.deepEqual(terminalUnsafe(shown.stdout), []);
    // El salto de línea y el tabulador del texto van como escapes de JSON, no como códigos.
    assert.ok(shown.stdout.includes(String.raw`U+2060n\to\np`));
    // Lo que se analiza lleva el nombre de cada carácter señalado, no el carácter.
    assert.equal(JSON.parse(shown.stdout).lines[2].text, named);
    const summary = runCli([input]);
    assert.equal(summary.status, 0);
    assert.ok(!summary.stdout.includes("31m"));
  } finally {
    await rm(dir, { recursive: true });
  }
});
/**
 * Copia temporal de los módulos del verificador, sin `schemas/` al lado; el repositorio no se toca.
 * @param {string} target Carpeta de la copia.
 * @param {boolean} dependencies Enlazar las bibliotecas instaladas.
 */
async function copyOfVerifier(target, dependencies) {
  const productionModules = (await readdir(VERIFY_DIR)).filter(
    (name) => name.endsWith(".mjs") && !name.endsWith(".test.mjs"),
  );
  await mkdir(target, { recursive: true });
  for (const name of productionModules)
    await copyFile(new URL(name, VERIFY_DIR), join(target, name));
  if (!dependencies) return;
  const local = fileURLToPath(new URL("node_modules", VERIFY_DIR));
  await symlink(
    existsSync(join(local, "ajv"))
      ? local
      : fileURLToPath(new URL("../node_modules", VERIFY_DIR)),
    join(target, "node_modules"),
    "junction",
  );
}

test("CLI: sin schemas/ o sin dependencias informa con código, sin traza ni rutas", async () => {
  const dir = await mkdtemp(join(tmpdir(), "sealedlines-verify-test-"));
  try {
    const copy = join(dir, "sin-esquemas", "verify");
    const bare = join(dir, "sin-dependencias", "verify");
    await copyOfVerifier(copy, true);
    await copyOfVerifier(bare, false);
    const input = join(dir, "initial.slines");
    await writeFile(input, newCase.initial);
    /** @type {[target: string, code: ErrorCode][]} */
    const copies = [
      [copy, "E_SCHEMAS_UNAVAILABLE"],
      [bare, "E_DEPENDENCIES"],
    ];
    for (const [target, code] of copies) {
      const result = runCli([input, "--show-text"], join(target, "cli.mjs"));
      rejected(result, code);
      // Los errores de uso y la ayuda no dependen de esquemas ni de bibliotecas.
      usage(runCli([], join(target, "cli.mjs")));
      assert.equal(runCli(["--help"], join(target, "cli.mjs")).status, 0);
    }
  } finally {
    await rm(dir, { recursive: true });
  }
});
test("CLI: un verificador que no carga por otro motivo es un fallo interno, no dependencias que falten", async () => {
  const dir = await mkdtemp(join(tmpdir(), "sealedlines-verify-test-"));
  try {
    const input = join(dir, "initial.slines");
    await writeFile(input, newCase.initial);
    // Lo que puede fallar al cargar un módulo: un error con otro código, uno sin código y un
    // texto que no es JavaScript.
    const broken = [
      'throw Object.assign(new Error("RUTA_PRIVADA"), { code: "ERR_OTRO" });',
      'throw new Error("RUTA_PRIVADA");',
      "esto no es JavaScript",
    ];
    for (const [i, source] of broken.entries()) {
      const target = join(dir, `roto-${i}`, "verify");
      await copyOfVerifier(target, true);
      await writeFile(join(target, "verify.mjs"), source);
      rejected(runCli([input], join(target, "cli.mjs")), "E_INTERNAL");
    }
  } finally {
    await rm(dir, { recursive: true });
  }
});
