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
import { bytes, fresh, newCase, VERIFY_DIR } from "./support.mjs";

const cliPath = fileURLToPath(new URL("cli.mjs", VERIFY_DIR));
const runCli = (args, script = cliPath) =>
  spawnSync(process.execPath, [script, ...args], { encoding: "utf8" });
const line = (code, file) =>
  `No se pudo verificar (${code}${file ? `, archivo ${file}` : ""}). No se muestra contenido.\n`;
const USAGE =
  "Uso: node verify/cli.mjs inicial.slines [peticion.slines ampliacion.slines] [--receipt-id IDENTIFICADOR] [--show-text] [--help]\n";
// La igualdad exacta de stderr demuestra que no hay contenido, rutas ni argumentos en el mensaje.
const rejected = (result, code, file) => {
  assert.equal(result.status, 1);
  assert.equal(result.stdout, "");
  assert.equal(result.stderr, line(code, file));
};
const usage = (result) => {
  assert.equal(result.status, 2);
  assert.equal(result.stdout, "");
  assert.equal(result.stderr, USAGE);
};
async function withFiles(action) {
  const dir = await mkdtemp(join(tmpdir(), "sealedlines-verify-test-"));
  try {
    const paths = {};
    for (const name of ["initial", "request", "grant"]) {
      paths[name] = join(dir, `${name}.slines`);
      await writeFile(paths[name], newCase[name]);
    }
    await action(dir, paths);
  } finally {
    await rm(dir, { recursive: true });
  }
}
test("CLI: resumen sin cuerpos ni alias por defecto, texto explícito, stderr vacío", () =>
  withFiles(async (dir, { initial, request, grant }) => {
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
      JSON.parse(chain.stdout).lines.map((l) => l.kind),
      ["private", "revealed", "revealed"],
    );
    const matched = runCli([initial, "--receipt-id", parsed.receipt_id]);
    assert.equal(matched.status, 0);
    assert.equal(
      JSON.parse(matched.stdout).comparison,
      "identificador coincidente",
    );
    const help = runCli(["--help"]);
    assert.equal(help.status, 0);
    assert.equal(help.stdout, USAGE);
    assert.equal(help.stderr, "");
  }));
test("CLI: cada fallo sale con código, índice de archivo y nada más", () =>
  withFiles(async (dir, { initial, request, grant }) => {
    const secret = join(dir, "NOMBRE_PRIVADO.slines");
    await writeFile(
      secret,
      bytes({ v: 1, kind: "initial", secret: "NO_IMPRIMIR" }),
    );
    const invalid = runCli([secret, "--show-text"]);
    rejected(invalid, "E_SCHEMA", 1);
    assert.ok(!invalid.stderr.includes("NO_IMPRIMIR"));
    assert.ok(!invalid.stderr.includes("NOMBRE_PRIVADO"));
    assert.ok(!invalid.stderr.includes(dir));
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
    await writeFile(big, "");
    rejected(runCli([big]), "E_SIZE", 1);
    rejected(
      runCli([initial, "--receipt-id", "REFERENCIA_AJENA"]),
      "E_RECEIPT_MISMATCH",
      1,
    );
    // Fallo en un conjunto de tres archivos: el índice señala el archivo responsable.
    rejected(runCli([initial, secret, grant]), "E_SCHEMA", 2);
    rejected(runCli([initial, grant, request]), "E_KIND", 2);
    rejected(runCli([initial, request, request]), "E_KIND", 3);
    const envelope = JSON.parse(newCase.grant);
    const parts = envelope.delivery.split(".");
    const signature = Buffer.from(parts[2], "base64url");
    signature[5] ^= 1;
    parts[2] = signature.toString("base64url");
    const tampered = join(dir, "alterada.slines");
    await writeFile(
      tampered,
      bytes({ ...envelope, delivery: parts.join(".") }),
    );
    rejected(runCli([initial, request, tampered]), "E_OUTER_SIGNATURE", 3);
    rejected(runCli([tampered]), "E_KIND", 1);
  }));
test("CLI: los errores de uso muestran la línea de uso y salen con 2", () =>
  withFiles(async (dir, { initial, request }) => {
    usage(runCli([]));
    usage(runCli([initial, request]));
    usage(runCli([initial, request, request, request]));
    usage(runCli([initial, "--opcion-desconocida"]));
    usage(runCli([initial, "--receipt-id"]));
    usage(runCli([initial, "--receipt-id", "a", "--receipt-id", "b"]));
    // Un uso incorrecto no llega a abrir archivos ni menciona el argumento.
    usage(runCli([join(dir, "no-existe.slines"), "--SECRETO_EN_ARGV"]));
  }));
// Lo que alteraría un terminal: controles C0 (salvo el salto de línea del propio JSON), DEL,
// C1, marcas y controles bidireccionales, separadores de línea Unicode y U+FEFF.
const TERMINAL_UNSAFE =
  /(?!\n)\p{Cc}|[\u061c\u200e\u200f\u2028-\u202e\u2066-\u2069\ufeff]/u;
const UNSAFE_RANGES = [
  [0x00, 0x09],
  [0x0b, 0x1f],
  [0x7f, 0x9f],
  [0x061c, 0x061c],
  [0x200e, 0x200f],
  [0x2028, 0x202e],
  [0x2066, 0x2069],
  [0xfeff, 0xfeff],
];
const isUnsafe = (point) =>
  UNSAFE_RANGES.some(([from, to]) => point >= from && point <= to);
test("la expresión de caracteres peligrosos coincide con sus rangos, punto a punto", () => {
  const differing = [];
  for (let point = 0; point <= 0x10ffff; point++)
    if (TERMINAL_UNSAFE.test(String.fromCodePoint(point)) !== isUnsafe(point))
      differing.push(point);
  assert.deepEqual(differing, []);
  assert.ok(!TERMINAL_UNSAFE.test("\n"));
  assert.ok(TERMINAL_UNSAFE.test("\t"));
});
test("CLI: --show-text escapa lo que alteraría un terminal y conserva el texto", async () => {
  const text =
    "a\u001b[31mb\u009b2Jc\u202ed\u2028e\u007ff\u2029g\u0085h\u2066i\u2069j\ufeffk\u200fl";
  const hostile = await fresh(text);
  const dir = await mkdtemp(join(tmpdir(), "sealedlines-verify-test-"));
  try {
    const input = join(dir, "initial.slines");
    await writeFile(input, hostile.initial);
    const shown = runCli([input, "--show-text"]);
    assert.equal(shown.status, 0);
    assert.equal(shown.stderr, "");
    // Solo ASCII imprimible, saltos de línea del propio JSON y letras del texto fijo.
    assert.doesNotMatch(shown.stdout, TERMINAL_UNSAFE);
    assert.ok(shown.stdout.includes("\\u001b[31m"));
    assert.ok(shown.stdout.includes("\\u009b2J"));
    assert.ok(shown.stdout.includes("\\u202e"));
    assert.ok(shown.stdout.includes("\\u2028"));
    assert.ok(shown.stdout.includes("\\u007f"));
    assert.equal(JSON.parse(shown.stdout).lines[2].text, text);
    const summary = runCli([input]);
    assert.equal(summary.status, 0);
    assert.ok(!summary.stdout.includes("31m"));
  } finally {
    await rm(dir, { recursive: true });
  }
});
test("CLI: sin schemas/ o sin dependencias informa con código, sin traza ni rutas", async () => {
  const dir = await mkdtemp(join(tmpdir(), "sealedlines-verify-test-"));
  try {
    // Copia temporal del verificador sin `schemas/` al lado; el repositorio no se toca.
    const productionModules = (await readdir(VERIFY_DIR)).filter(
      (name) => name.endsWith(".mjs") && !name.endsWith(".test.mjs"),
    );
    const copy = join(dir, "sin-esquemas", "verify");
    const bare = join(dir, "sin-dependencias", "verify");
    for (const target of [copy, bare]) {
      await mkdir(target, { recursive: true });
      for (const name of productionModules)
        await copyFile(new URL(name, VERIFY_DIR), join(target, name));
    }
    const local = fileURLToPath(new URL("node_modules", VERIFY_DIR));
    await symlink(
      existsSync(join(local, "ajv"))
        ? local
        : fileURLToPath(new URL("../node_modules", VERIFY_DIR)),
      join(copy, "node_modules"),
      "junction",
    );
    const input = join(dir, "initial.slines");
    await writeFile(input, newCase.initial);
    for (const [target, code] of [
      [copy, "E_SCHEMAS_UNAVAILABLE"],
      [bare, "E_DEPENDENCIES"],
    ]) {
      const result = runCli([input, "--show-text"], join(target, "cli.mjs"));
      rejected(result, code);
      assert.ok(!result.stderr.includes(dir));
      assert.doesNotMatch(result.stderr, /\bat \S+|file:|node:|\//);
      // Los errores de uso y la ayuda no dependen de esquemas ni de bibliotecas.
      usage(runCli([], join(target, "cli.mjs")));
      assert.equal(runCli(["--help"], join(target, "cli.mjs")).status, 0);
    }
  } finally {
    await rm(dir, { recursive: true });
  }
});
