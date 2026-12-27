import assert from "node:assert/strict";
import { mkdir, mkdtemp, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { digest, sha256 } from "./lib/hash.mjs";
import {
  field,
  formatJson,
  isRecord,
  parseJson,
  requireLists,
  requireRecord,
} from "./lib/json.mjs";
import { rejects } from "./lib/options.mjs";
import { platformTag } from "./lib/platform.mjs";
import { capture, excerpt, npmCommand, outcome, run } from "./lib/process.mjs";
import { byCodeUnit, byLocale, relativePosix, walkFiles } from "./lib/walk.mjs";

const ABC = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
/**
 * @param {string} source
 * @param {import("./lib/process.mjs").RunOptions} [options]
 */
const node = (source, options) =>
  run(process.execPath, ["-e", source], options);

/** @param {(directory: string) => Promise<void>} check */
async function withTree(check) {
  const directory = await mkdtemp(join(tmpdir(), "sealedlines-lib-test-"));
  try {
    await mkdir(join(directory, "b/c/d"), { recursive: true });
    for (const file of [
      "Z.txt",
      "a.txt",
      "b/uno.txt",
      "b/c/dos.txt",
      "b/c/d/tres.txt",
    ])
      await writeFile(join(directory, file), "ficticio");
    await check(directory);
  } finally {
    await rm(directory, { recursive: true });
  }
}
/**
 * @param {string} directory
 * @param {Parameters<typeof walkFiles>[1]} [options]
 */
const list = async (directory, options) => {
  const files = [];
  for await (const file of walkFiles(directory, options))
    files.push(relativePosix(directory, file));
  return files;
};

test("sha256 y digest dan el resumen conocido en la codificación pedida", () => {
  assert.equal(sha256("abc"), ABC);
  assert.equal(sha256(Buffer.from("abc")), ABC);
  assert.equal(digest("sha256", "abc"), ABC);
  assert.equal(
    sha256("abc", "base64url"),
    Buffer.from(ABC, "hex").toString("base64url"),
  );
  assert.equal(
    digest("sha1", "abc"),
    "a9993e364706816aba3e25717850c26c9cd0d89d",
  );
});

test("el motivo distingue arranque fallido, señal y estado de salida", () => {
  assert.equal(outcome({ status: 3, signal: null }), "estado 3");
  assert.equal(outcome({ status: null, signal: "SIGKILL" }), "señal SIGKILL");
  assert.equal(outcome({ error: { code: "ENOENT" }, status: null }), "ENOENT");
  assert.equal(outcome(run("orden-sintetica-inexistente", [])), "ENOENT");
  // Solo vale como código del sistema un texto: cualquier otra cosa deja el estado o la señal.
  assert.equal(outcome({ error: { code: 5 }, status: 2 }), "estado 2");
  assert.equal(
    outcome({ error: {}, status: null, signal: "SIGTERM" }),
    "señal SIGTERM",
  );
  assert.equal(
    outcome({ error: { code: "EACCES" }, status: 2, signal: "SIGTERM" }),
    "EACCES",
  );
  assert.equal(outcome({ status: null }), "estado null");
});

test("el extracto conserva la primera línea útil, sin rutas y acotada", () => {
  assert.equal(excerpt(undefined), "");
  assert.equal(excerpt("\n  \n"), "");
  assert.equal(
    excerpt(
      "\n  fatal: no existe /home/ficticio/repo ni C:\\Ficticio\\repo\notra",
    ),
    "fatal: no existe <ruta> ni <ruta>",
  );
  assert.equal(excerpt("x".repeat(500)).length, 200);
});

test("capture devuelve la salida recortada o falla con motivo y extracto", () => {
  assert.equal(
    capture(process.execPath, ["-e", "console.log(' hola ')"]),
    "hola",
  );
  assert.throws(
    () =>
      capture(process.execPath, [
        "-e",
        "console.error('fallo en /tmp/ficticio'); process.exit(4)",
      ]),
    {
      message: "Falló " + process.execPath + " -e (estado 4): fallo en <ruta>",
    },
  );
  assert.throws(() => capture("orden-sintetica-inexistente", []), {
    message: "Falló orden-sintetica-inexistente  (ENOENT)",
  });
});

test("npm se lanza directo salvo en Windows, donde la orden va entera al intérprete", () => {
  assert.deepEqual(npmCommand(["outdated", "--json"], "linux"), {
    name: "npm",
    args: ["outdated", "--json"],
    shell: false,
  });
  assert.deepEqual(npmCommand(["outdated", "--json"], "win32"), {
    name: "npm outdated --json",
    args: [],
    shell: true,
  });
});

test("npm no admite argumentos que el intérprete podría reinterpretar", () => {
  for (const arg of ["a b", "x&y", '"z"', "$(id)", "", "%PATH%", "a;b", "a|b"])
    for (const platform of ["linux", "win32"])
      assert.throws(() => npmCommand(["view", arg], platform), {
        message: "Argumento de npm que no puede ir en una orden sin comillas",
      });
});

test("una orden entera para el intérprete no hace avisar a Node de argumentos sin proteger", () => {
  // Con argumentos aparte y `shell: true`, Node escribe DEP0190 en el stderr de quien lo lanza.
  const source =
    'const { spawnSync } = require("node:child_process");' +
    'const r = spawnSync("echo sintetico", [], { shell: true, encoding: "utf8" });' +
    "process.stdout.write(r.stdout.trim());";
  const result = node(source);
  assert.equal(result.stdout, "sintetico");
  assert.equal(result.stderr, "");
});

test("run entrega la salida como texto y respeta las opciones", () => {
  const result = node("console.log(process.env.SL_LIB_TEST)", {
    env: { ...process.env, SL_LIB_TEST: "sintético" },
  });
  assert.equal(result.status, 0);
  assert.equal(result.stdout, "sintético\n");
});

test("los órdenes de recorrido son los dos que usan los informes", () => {
  const names = ["b", "Z", "a"].map((name) => ({ name }));
  assert.deepEqual(
    [...names].sort(byCodeUnit).map((entry) => entry.name),
    ["Z", "a", "b"],
  );
  assert.deepEqual(
    [...names].sort(byLocale).map((entry) => entry.name),
    ["a", "b", "Z"],
  );
});

test("byLocale compara los dos nombres y relativePosix no deja barras invertidas", () => {
  /** @param {string} name */
  const named = (name) => ({ name });
  assert.ok(byLocale(named("a"), named("b")) < 0);
  assert.ok(byLocale(named("z"), named("a")) > 0);
  assert.ok(byLocale(named("v"), named("w")) < 0);
  assert.equal(byLocale(named("a"), named("a")), 0);
  // En POSIX la barra invertida es un carácter del nombre; en Windows, el separador.
  assert.equal(
    relativePosix("base", "base/sub\\archivo.txt"),
    "sub/archivo.txt",
  );
  assert.equal(relativePosix("base", "base/a/b"), "a/b");
});

test("byCodeUnit es un comparador coherente: 0 para iguales y signos opuestos al invertir", () => {
  const a = { name: "a" };
  const b = { name: "b" };
  assert.equal(byCodeUnit(a, { name: "a" }), 0);
  assert.equal(byCodeUnit(a, b), -1);
  assert.equal(byCodeUnit(b, a), 1);
  // Unidades de código, no alfabeto: las mayúsculas van antes y «ñ» después de «z».
  assert.ok(byCodeUnit({ name: "Z" }, a) < 0);
  assert.ok(byCodeUnit({ name: "ñ" }, { name: "z" }) > 0);
  // Los nombres repetidos conservan su orden de llegada.
  const repeated = [
    { name: "b", order: 1 },
    { name: "a", order: 2 },
    { name: "b", order: 3 },
  ];
  assert.deepEqual(
    repeated.sort(byCodeUnit).map((entry) => entry.order),
    [2, 1, 3],
  );
});

test("formatJson sangra con dos espacios y termina en salto de línea", () => {
  assert.equal(
    formatJson({ a: [1, "ñ"] }),
    '{\n  "a": [\n    1,\n    "ñ"\n  ]\n}\n',
  );
  assert.equal(formatJson([]), "[]\n");
  assert.deepEqual(JSON.parse(formatJson({ a: null })), { a: null });
});

test("platformTag une plataforma y arquitectura, por omisión las del proceso", () => {
  assert.equal(platformTag("linux", "x64"), "linux-x64");
  assert.equal(platformTag(), `${process.platform}-${process.arch}`);
});

test("walkFiles recorre en profundidad con orden, exclusiones y límite", () =>
  withTree(async (directory) => {
    assert.deepEqual(await list(directory, { compare: byCodeUnit }), [
      "Z.txt",
      "a.txt",
      "b/c/d/tres.txt",
      "b/c/dos.txt",
      "b/uno.txt",
    ]);
    assert.deepEqual(
      await list(directory, {
        compare: byCodeUnit,
        skip: (name) => name === "c",
      }),
      ["Z.txt", "a.txt", "b/uno.txt"],
    );
    assert.deepEqual(
      await list(directory, {
        compare: byCodeUnit,
        skip: (name) => name === "a.txt",
      }),
      ["Z.txt", "b/c/d/tres.txt", "b/c/dos.txt", "b/uno.txt"],
    );
    assert.deepEqual(
      await list(directory, { compare: byCodeUnit, descend: () => false }),
      ["Z.txt", "a.txt"],
    );
    assert.deepEqual(
      await list(directory, {
        compare: byCodeUnit,
        descend: (depth) => depth < 1,
      }),
      ["Z.txt", "a.txt", "b/uno.txt"],
    );
    assert.deepEqual(
      await list(directory, {
        compare: byCodeUnit,
        descend: (depth) => depth < 2,
      }),
      ["Z.txt", "a.txt", "b/c/dos.txt", "b/uno.txt"],
    );
    assert.equal((await list(directory)).length, 5);
    // El orden es el del comparador recibido, no el del sistema de archivos.
    assert.deepEqual(
      await list(directory, { compare: (a, b) => byCodeUnit(b, a) }),
      ["b/uno.txt", "b/c/dos.txt", "b/c/d/tres.txt", "a.txt", "Z.txt"],
    );
  }));

test(
  "walkFiles no sigue enlaces: solo archivos regulares y carpetas de verdad",
  { skip: process.platform === "win32" },
  () =>
    withTree(async (directory) => {
      await symlink(join(directory, "b"), join(directory, "enlace"));
      await symlink(join(directory, "a.txt"), join(directory, "enlace.txt"));
      assert.deepEqual(await list(directory, { compare: byCodeUnit }), [
        "Z.txt",
        "a.txt",
        "b/c/d/tres.txt",
        "b/c/dos.txt",
        "b/uno.txt",
      ]);
    }),
);

test("walkFiles solo tolera la carpeta ausente si se le pide", () =>
  withTree(async (directory) => {
    const absent = join(directory, "ausente");
    assert.deepEqual(await list(absent, { tolerateMissing: true }), []);
    await assert.rejects(list(absent), { code: "ENOENT" });
    await assert.rejects(
      list(join(directory, "a.txt"), { tolerateMissing: true }),
      { code: "ENOTDIR" },
    );
  }));

test("parseJson nombra el documento y no vuelca su contenido", () => {
  assert.deepEqual(parseJson('{"a":[1]}', "informe"), { a: [1] });
  assert.throws(() => parseJson("<html>secreto</html>", "informe"), {
    message: "informe: JSON no válido",
  });
});

test("field sigue claves sin dar la forma por supuesta", () => {
  const value = { a: { b: [1, 2] }, nulo: null };
  assert.deepEqual(field(value, "a", "b"), [1, 2]);
  assert.equal(field(value), value);
  assert.equal(field(value, "a", "x", "y"), undefined);
  assert.equal(field(value, "nulo", "x"), undefined);
  assert.equal(field([1], "length"), undefined);
  assert.equal(field("texto", "length"), undefined);
  assert.deepEqual([{}, [], null, "a", 1].map(isRecord), [
    true,
    false,
    false,
    false,
    false,
  ]);
});

test("requireRecord y requireLists rechazan un documento con otra forma", () => {
  const document = { packages: [], resolve: { nodes: [] } };
  assert.equal(requireRecord(document, "cargo metadata"), document);
  assert.equal(
    requireLists(document, "cargo metadata", [
      ["packages"],
      ["resolve", "nodes"],
    ]),
    document,
  );
  for (const value of [null, [], "x"])
    assert.throws(() => requireRecord(value, "informe"), {
      message: "informe: no es un objeto",
    });
  assert.throws(
    () =>
      requireLists({ packages: [] }, "cargo metadata", [["resolve", "nodes"]]),
    { message: "cargo metadata: falta la lista «resolve.nodes»" },
  );
  assert.throws(
    () => requireLists({ packages: {} }, "informe", [["packages"]]),
    {
      message: "informe: falta la lista «packages»",
    },
  );
});

test("una orden rechaza los argumentos que no conoce y dice cómo se usa", () => {
  const { error } = console;
  /** @type {string[]} */
  const lines = [];
  console.error = (/** @type {unknown} */ line) =>
    void lines.push(String(line));
  try {
    assert.equal(rejects([], ["--add"], "orden.mjs [--add]"), false);
    assert.equal(rejects(["--add"], ["--add"], "orden.mjs [--add]"), false);
    assert.equal(lines.length, 0);
    assert.equal(rejects(["--add", "-x", "y"], ["--add"], "orden.mjs"), true);
  } finally {
    Object.assign(console, { error });
  }
  assert.deepEqual(lines, ["Opción desconocida: -x y. Uso: orden.mjs"]);
});
