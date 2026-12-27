// La página construida da el mismo veredicto que la línea de órdenes y no puede usar la red.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { fileURLToPath } from "node:url";
import { buildPage } from "../../../scripts/verify-html.mjs";
import "./browser.mjs";
import "./direction.mjs";
import "./drops.mjs";
import "./language.mjs";
import "./leaving.mjs";
import "./session.mjs";
import "./shown.mjs";
import "./state.mjs";
import "./texts.mjs";
import "./view.mjs";
import "./view-rules.mjs";
import { inlineContent } from "../../../scripts/verify-html/page.mjs";
import { MAX_FILE } from "../../limits.mjs";
import { TEXTS } from "../texts.mjs";
import { EXAMPLES, example, html } from "./built.mjs";
import { check, openPage, showMessages, shown } from "./page.mjs";

const CLI = fileURLToPath(new URL("../../cli.mjs", import.meta.url));
/** Plazo de una ejecución de la línea de órdenes: colgada es un fallo, no una espera. */
const CLI_TIMEOUT_MS = 60_000;
const REJECTION = /^No se pudo verificar \((E_[A-Z_]+)(?:, archivo (\d))?\)\./;
/** Interfaces y funciones con las que una página se conecta, guarda datos o ejecuta texto. */
const FORBIDDEN =
  /\b(fetch|XMLHttpRequest|WebSocket|EventSource|sendBeacon|importScripts|serviceWorker|RTCPeerConnection|localStorage|sessionStorage|indexedDB|innerHTML|outerHTML|insertAdjacentHTML|eval)\b|\bimport\(|document\.write|document\.cookie/;
const LOADS_RESOURCES =
  /<(link|img|iframe|object|embed|audio|video|source|form|base|a)\b|\s(src|href|srcset|action)=|url\(|@import/i;
const ADDRESS = /\b(?:https?|wss?|ftp):\/\/[^\s"'`)]*/g;
/**
 * Direcciones que quedan en el guion. Son constantes de `zod`, que llega con la biblioteca
 * SD-JWT: tres nombres de dialecto de JSON Schema y el prefijo con el que valida una IPv6.
 * Nada las solicita, y la política de contenido impide cualquier conexión.
 */
const INERT_ADDRESSES = [
  "http://[${e}]",
  "http://json-schema.org/draft-04/schema#",
  "http://json-schema.org/draft-07/schema#",
  "https://json-schema.org/draft/2020-12/schema",
];

/** Cómo escribe cada adaptador el cotejo que el núcleo da como código. */
const COMPARISONS = new Map([
  ["pending", { cli: "pendiente", page: TEXTS.es.comparisonPending }],
  [
    "matched",
    { cli: "identificador coincidente", page: TEXTS.es.comparisonMatch },
  ],
]);

/** @type {string} */
let directory;
before(async () => {
  directory = await mkdtemp(join(tmpdir(), "sealedlines-verify-html-"));
});
after(() => rm(directory, { recursive: true }));

/**
 * Copia con un carácter cambiado en la posición indicada desde el final.
 * @param {Uint8Array<ArrayBuffer>} bytes
 * @param {number} fromEnd
 */
function altered(bytes, fromEnd) {
  const copy = Uint8Array.from(bytes);
  const at = copy.length - fromEnd;
  copy[at] = copy[at] === 0x41 ? 0x42 : 0x41;
  return copy;
}

/**
 * Veredicto de la línea de órdenes para los mismos bytes.
 * @param {Uint8Array[]} files
 * @param {string | null} expected
 */
async function cli(files, expected) {
  const paths = files.map((_, i) => join(directory, `archivo-${i + 1}.slines`));
  await Promise.all(files.map((bytes, i) => writeFile(paths[i] ?? "", bytes)));
  const reference = expected === null ? [] : ["--receipt-id", expected];
  const result = spawnSync(
    process.execPath,
    [CLI, ...paths, "--show-text", ...reference],
    { encoding: "utf8", timeout: CLI_TIMEOUT_MS },
  );
  if (result.status === 0) return { report: JSON.parse(result.stdout) };
  const [, code, file] = REJECTION.exec(result.stderr) ?? [];
  assert.ok(code, "la línea de órdenes debe rechazar con un código");
  return { code, file: file === undefined ? null : Number(file) };
}

/**
 * La página y la línea de órdenes coinciden para una misma entrada.
 * @param {Uint8Array<ArrayBuffer>[]} files
 * @param {string | null} [expected]
 * @returns {Promise<string>} `valid`, o el código del rechazo y su archivo: `E_KIND, 2`.
 */
async function sameVerdict(files, expected = null) {
  const window = openPage(html);
  try {
    const reference = await cli(files, expected);
    const hidden = await check(window, files, expected);
    if (!reference.report) {
      assert.equal(hidden.verdict, "invalid");
      assert.equal(hidden.code, reference.code);
      assert.equal(hidden.file, reference.file);
      assert.deepEqual(hidden.lines, []);
      return [hidden.code, hidden.file]
        .filter((part) => part !== null)
        .join(", ");
    }
    const { report } = reference;
    assert.equal(hidden.verdict, "valid");
    assert.deepEqual(hidden.details.slice(0, 2), [
      String(report.format),
      report.receipt_id,
    ]);
    // El núcleo da el cotejo como código; cada adaptador lo escribe a su manera.
    const compared = COMPARISONS.get(hidden.comparison ?? "");
    assert.ok(compared, "la página marca el cotejo con su código");
    assert.equal(report.comparison, compared.cli);
    assert.equal(hidden.details[2], compared.page);
    assert.match(
      hidden.text,
      /No es un certificado de autenticidad de WhatsApp/,
    );
    assert.equal(hidden.text.includes("Formato 2:"), "relleno" in report);
    // Sin pedirlo no hay alias ni texto en la página; al pedirlo, los mismos que da el CLI.
    assert.ok(
      hidden.lines.every(
        (line) => line.kind === "private" || line.alias + line.text === "",
      ),
    );
    showMessages(window);
    assert.deepEqual(shown(window).lines, report.lines);
    return hidden.verdict;
  } finally {
    window.close();
  }
}

test("página: construcción reproducible, byte a byte", async () => {
  assert.equal(await buildPage(), html);
});

/**
 * Resumen de un elemento en línea como lo escribe una política de contenido: SHA-256 de su
 * contenido exacto, en base64. Se calcula aquí, sin el código que construye la página.
 * @param {string} content
 */
const sourceHash = (content) =>
  `'sha256-${createHash("sha256").update(content, "utf8").digest("base64")}'`;

test("página: política de contenido estricta y ligada al guion y al estilo", () => {
  const policy = /http-equiv="Content-Security-Policy" content="([^"]+)"/.exec(
    html,
  )?.[1];
  // Lo que un navegador resume es lo que hay entre las etiquetas, tal cual: se lee de la página
  // con expresiones de esta prueba y no con las de la construcción.
  const style = /<style>([\s\S]*?)<\/style>/.exec(html)?.[1];
  const script = /<script>([\s\S]*?)<\/script>/.exec(html)?.[1];
  assert.ok(style && script, "la página lleva un estilo y un guion en línea");
  // Las siete directivas, escritas: un resumen mal calculado, en otra codificación o sobre otro
  // texto, o una directiva de menos, dejan una página que no arranca o que admite más.
  assert.equal(
    policy,
    [
      "default-src 'none'",
      `script-src ${sourceHash(script)}`,
      `style-src ${sourceHash(style)}`,
      "connect-src 'none'",
      "img-src 'none'",
      "form-action 'none'",
      "base-uri 'none'",
    ].join("; "),
  );
  assert.deepEqual(inlineContent(html), { style, script });
  assert.doesNotMatch(policy, /unsafe|\*|https?:|data:|blob:/);
  assert.equal(html.match(/<script/g)?.length, 1);
  assert.equal(html.match(/<style/g)?.length, 1);
  assert.equal(html.match(/http-equiv/g)?.length, 1);
  assert.doesNotMatch(html, /\son[a-z]+=|\sstyle=/i);
});

/**
 * Nombres que el guion deja en la página. Los pone `zod`, que llega con la biblioteca SD-JWT,
 * para compartir su configuración entre copias de sí misma; el verificador no deja ninguno.
 */
const GLOBAL_NAMES = ["__zod_globalConfig", "__zod_globalRegistry"];

test("página: el guion se ejecuta dentro de una función y no deja en la página más nombres que los dos de `zod`", () => {
  /** @param {string} page */
  const names = (page) => {
    const window = openPage(page);
    try {
      return Object.getOwnPropertyNames(window);
    } finally {
      window.close();
    }
  };
  // Lo que hay de más respecto a la misma página sin guion: ni funciones ni variables suyas.
  const { script } = inlineContent(html);
  const without = new Set(names(html.replace(script, () => "")));
  const added = names(html).filter((name) => !without.has(name));
  assert.deepEqual(added.sort(), GLOBAL_NAMES);
});

test("página: sin red, sin recursos externos, sin almacenamiento y sin HTML interpretado", () => {
  assert.doesNotMatch(html, FORBIDDEN);
  const { script, style } = inlineContent(html);
  const markup = html.replace(script, "").replace(style, "");
  assert.doesNotMatch(markup, LOADS_RESOURCES);
  assert.doesNotMatch(style, /url\(|@import/i);
  assert.deepEqual(html.replace(script, "").match(ADDRESS), null);
  assert.deepEqual([...new Set(script.match(ADDRESS))].sort(), INERT_ADDRESSES);
  assert.ok(Buffer.byteLength(html) < 512 * 1024);
});

test("página: los ejemplos válidos dan el mismo resultado que la línea de órdenes", async () => {
  for (const set of ["interop", "interop-v2"]) {
    const initial = await example(`${set}/01-inicial`);
    const request = await example(`${set}/02-pedir-contexto`);
    const grant = await example(`${set}/03-ampliacion`);
    const expected = JSON.parse(
      await readFile(new URL(`${set}/esperado.json`, EXAMPLES), "utf8"),
    );
    assert.equal(await sameVerdict([initial]), "valid");
    assert.equal(await sameVerdict([initial, request, grant]), "valid");
    assert.equal(await sameVerdict([initial], expected.receiptId), "valid");
    // Copiada con blancos alrededor, los dos entornos la cotejan igual: es regla del núcleo.
    assert.equal(
      await sameVerdict([initial], `  ${expected.receiptId} `),
      "valid",
    );
  }
  assert.equal(
    await sameVerdict([await example("interop/05-otro-recibo")]),
    "valid",
  );
});

test("página: los ejemplos manipulados o mal combinados se rechazan con el mismo código y archivo", async () => {
  const initial = await example("interop/01-inicial");
  const request = await example("interop/02-pedir-contexto");
  const grant = await example("interop/03-ampliacion");
  const other = await example("interop/05-otro-recibo");
  const { otherReceiptId } = JSON.parse(
    await readFile(new URL("interop/esperado.json", EXAMPLES), "utf8"),
  );
  const v2 = await example("interop-v2/01-inicial");
  const text = (/** @type {string} */ value) => new TextEncoder().encode(value);
  /**
   * Cada caso con el rechazo que le corresponde: que la página y la línea de órdenes coincidan
   * no basta, porque comparten núcleo y un fallo suyo pasaría en las dos.
   * @type {[verdict: string, files: Uint8Array<ArrayBuffer>[], expected?: string][]}
   */
  const rejected = [
    // Un carácter cambiado en una coordenada de la clave, y otro en la entrega firmada.
    ["E_KEY, 1", [altered(initial, 20)]],
    ["E_OUTER_SIGNATURE, 1", [altered(initial, 400)]],
    ["E_JSON, 1", [initial.slice(0, initial.length / 2)]],
    ["E_SIZE, 1", [new Uint8Array()]],
    ["E_JSON, 1", [text("hola")]],
    ["E_ENCODING, 1", [Uint8Array.of(0xef, 0xbb, 0xbf, ...initial)]],
    ["E_ENCODING, 1", [Uint8Array.of(0xff, 0xfe)]],
    ["E_SIZE, 1", [new Uint8Array(MAX_FILE + 1)]],
    ["E_KIND, 1", [request]],
    ["E_KIND, 1", [grant]],
    ["E_KIND, 2", [initial, grant, request]],
    [
      "E_REQUEST_MISMATCH, 3",
      [initial, await example("interop/04-pedir-privado"), grant],
    ],
    // Otro recibo, de otra clave: la ampliación no lleva una firma suya.
    ["E_OUTER_SIGNATURE, 3", [other, request, grant]],
    ["E_OUTER_SIGNATURE, 3", [initial, request, altered(grant, 20)]],
    [
      "E_OUTER_SIGNATURE, 3",
      [initial, request, await example("interop-v2/03-ampliacion")],
    ],
    [
      "E_OUTER_SIGNATURE, 3",
      [v2, await example("interop-v2/04-pedir-relleno"), grant],
    ],
    // En el ejemplo v2, un carácter cambiado en el tipo del sobre y otro en la firma.
    ["E_SCHEMA, 1", [altered(v2, 20)]],
    ["E_OUTER_SIGNATURE, 1", [altered(v2, 190)]],
    ["E_RECEIPT_MISMATCH, 1", [initial], otherReceiptId],
  ];
  for (const [verdict, files, expected] of rejected)
    assert.equal(await sameVerdict(files, expected), verdict);
});

test("página: un anidamiento que desbordaría la pila es «No válido», no un fallo inesperado", async () => {
  const deep = new TextEncoder().encode("[".repeat(100_000));
  assert.equal(await sameVerdict([deep]), "E_JSON, 1");
  const window = openPage(html);
  try {
    const seen = await check(window, [deep]);
    assert.equal(seen.file, 1);
    assert.match(seen.text, new RegExp(TEXTS.es.invalidTitle));
    assert.doesNotMatch(seen.text, new RegExp(TEXTS.es.failedTitle));
  } finally {
    window.close();
  }
});
