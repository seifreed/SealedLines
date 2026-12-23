import { fileURLToPath } from "node:url";
import assert from "node:assert/strict";
import { test } from "node:test";
import {
  readFile,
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
  generateKeyPairSync,
  sign,
  randomBytes,
  randomUUID,
  createHash,
} from "node:crypto";
import { CompactSign } from "jose";
import { SdJwtInstance } from "@sd-jwt/core";
import { document, verifyChain, VerifyError, CODES } from "./verify.mjs";
// Exige el código concreto (y el archivo, si se indica): un rechazo por otro motivo no vale.
const fails = (code, file) => (error) => {
  assert.ok(error instanceof VerifyError, "debe ser VerifyError");
  assert.ok(CODES.includes(error.code));
  assert.equal(error.code, code);
  if (file !== undefined) assert.equal(error.file, file);
  assert.equal(error.message, "Formato o contexto no válido");
  return true;
};
const bytes = (value) => Buffer.from(JSON.stringify(value));
const fixed = async (name) =>
  readFile(new URL(`../examples/interop/${name}.slines`, import.meta.url));
const initial = await fixed("01-inicial");
const request = await fixed("02-pedir-contexto");
const grant = await fixed("03-ampliacion");
async function fresh(text = "Mensaje nuevo") {
  const { privateKey, publicKey } = generateKeyPairSync("ec", {
    namedCurve: "P-256",
  });
  const signJws = (value, typ = "sealedlines-delivery+jwt") =>
    new CompactSign(bytes(value))
      .setProtectedHeader({ alg: "ES256", typ })
      .sign(privateKey);
  const issuer = new SdJwtInstance({
    signAlg: "ES256",
    hashAlg: "sha-256",
    saltGenerator: async () => randomBytes(32).toString("base64url"),
    hasher: async (data) =>
      new Uint8Array(createHash("sha256").update(data).digest()),
    signer: async (data) =>
      sign("sha256", Buffer.from(data), {
        key: privateKey,
        dsaEncoding: "ieee-p1363",
      }).toString("base64url"),
  });
  const full = await issuer.issue(
    {
      v: 1,
      iss: `urn:uuid:${randomUUID()}`,
      n: 3,
      m001: { m001: { alias: "A", text: "PRIVADO_NUEVO_01" } },
      m002: { m002: { alias: "A", text: "Contexto nuevo" } },
      m003: { m003: { alias: "B", text } },
    },
    {
      m001: { _sd: ["m001"] },
      m002: { _sd: ["m002"] },
      m003: { _sd: ["m003"] },
    },
    { header: { typ: "sealedlines+sd-jwt" } },
  );
  const receiptId = createHash("sha256")
    .update(full.split("~")[0])
    .digest("base64url");
  const requestId = randomUUID();
  const make = async (kind, slot) => ({
    v: 1,
    kind,
    receiptId,
    slots: [slot],
    presentation: await issuer.present(full, {
      [`m00${slot}`]: { [`m00${slot}`]: true },
    }),
    ...(kind === "grant" ? { requestId } : {}),
  });
  const first = await make("initial", 3);
  const second = await make("grant", 2);
  const { kty, crv, x, y } = publicKey.export({ format: "jwk" });
  const key = { kty, crv, x, y };
  return {
    key,
    privateKey,
    signJws,
    first,
    second,
    initial: bytes({
      v: 1,
      kind: "initial",
      key,
      delivery: await signJws(first),
    }),
    request: bytes({ v: 1, kind: "request", receiptId, requestId, slot: 2 }),
    grant: bytes({ v: 1, kind: "grant", delivery: await signJws(second) }),
  };
}
const newCase = await fresh();
test("cinco contratos fijos y lectura del recibo conservado", async () => {
  for (const name of [
    "01-inicial",
    "02-pedir-contexto",
    "03-ampliacion",
    "04-pedir-privado",
    "05-otro-recibo",
  ])
    document("envelope", await fixed(name));
  const first = await verifyChain(initial);
  const expanded = await verifyChain(initial, request, grant);
  assert.equal(first.receipt_id, expanded.receipt_id);
  assert.deepEqual(
    first.lines.map((l) => l.kind),
    ["private", "private", "revealed"],
  );
  assert.deepEqual(
    expanded.lines.map((l) => l.kind),
    ["private", "revealed", "revealed"],
  );
  assert.equal(expanded.lines[1].text, "Voy a denunciar el vertido.");
  assert.equal(
    (await verifyChain(initial, null, null, first.receipt_id)).comparison,
    "identificador coincidente",
  );
  await assert.rejects(
    verifyChain(initial, null, null, "otro identificador"),
    fails("E_RECEIPT_MISMATCH", 1),
  );
  assert.notEqual(
    (await verifyChain(await fixed("05-otro-recibo"))).receipt_id,
    first.receipt_id,
  );
});
test("caso nuevo con claves efímeras y ambas firmas", async () => {
  const result = await verifyChain(
    newCase.initial,
    newCase.request,
    newCase.grant,
  );
  assert.equal(result.lines[1].text, "Contexto nuevo");
  assert.equal(result.lines[2].text, "Mensaje nuevo");
  assert.ok(!JSON.stringify(result).includes("PRIVADO_NUEVO_01"));
});
test("sobres y contexto incompatibles no producen una nueva lectura", async () => {
  const before = await verifyChain(initial);
  const req = JSON.parse(request);
  for (const [patch, code, file] of [
    [{ requestId: randomUUID() }, "E_REQUEST_MISMATCH", 3],
    [{ slot: 1 }, "E_REQUEST_MISMATCH", 3],
    [{ receiptId: "a".repeat(43) }, "E_CHAIN", 2],
    [{ contacto: "NO_DEBE_MOSTRARSE" }, "E_SCHEMA", 2],
  ])
    await assert.rejects(
      verifyChain(initial, bytes({ ...req, ...patch }), grant),
      fails(code, file),
    );
  await assert.rejects(
    verifyChain(initial, request, newCase.grant),
    fails("E_OUTER_SIGNATURE", 3),
  );
  await assert.rejects(verifyChain(initial, request, null), fails("E_USAGE"));
  await assert.rejects(verifyChain(grant), fails("E_KIND", 1));
  assert.deepEqual(await verifyChain(initial), before);
});
test("perfil incorrecto con firma exterior válida se rechaza", async () => {
  for (const [patch, code] of [
    [{ slots: [1] }, "E_POSITION"],
    [{ slots: [3, 2] }, "E_POSITION"],
    [{ receiptId: "a".repeat(43) }, "E_RECEIPT_ID"],
    [{ contacto: "extra" }, "E_PROFILE"],
    [
      {
        presentation:
          newCase.first.presentation +
          newCase.first.presentation.split("~")[1] +
          "~",
      },
      "E_DISCLOSURE",
    ],
  ]) {
    const envelope = {
      v: 1,
      kind: "initial",
      key: newCase.key,
      delivery: await newCase.signJws({ ...newCase.first, ...patch }),
    };
    await assert.rejects(verifyChain(bytes(envelope)), fails(code, 1));
  }
  for (const typ of ["sealedlines+sd-jwt", "otro"])
    await assert.rejects(
      verifyChain(
        bytes({
          v: 1,
          kind: "initial",
          key: newCase.key,
          delivery: await newCase.signJws(newCase.first, typ),
        }),
      ),
      fails("E_OUTER_SIGNATURE", 1),
    );
});
test("firma interior inválida aunque la exterior sea válida", async () => {
  const parts = newCase.first.presentation.split("~");
  const compact = parts[0].split(".");
  const signature = Buffer.from(compact[2], "base64url");
  signature[0] ^= 1;
  compact[2] = signature.toString("base64url");
  parts[0] = compact.join(".");
  const receiptId = createHash("sha256").update(parts[0]).digest("base64url");
  await assert.rejects(
    verifyChain(
      bytes({
        v: 1,
        kind: "initial",
        key: newCase.key,
        delivery: await newCase.signJws({
          ...newCase.first,
          receiptId,
          presentation: parts.join("~"),
        }),
      }),
    ),
    fails("E_RECEIPT_SIGNATURE", 1),
  );
});
test("perfil del recibo y revelación comprobados con firmas nuevas válidas", async () => {
  const parts = newCase.first.presentation.split("~");
  const claims = JSON.parse(Buffer.from(parts[0].split(".")[1], "base64url"));
  // Recibos con firma válida cuyo contenido no cumple el perfil v1.
  for (const patch of [
    { n: 4 },
    { m004: claims.m003 },
    { m001: claims.m003 },
    { _sd_alg: "sha-512" },
    { exp: 1 },
  ]) {
    const receipt = await newCase.signJws(
      { ...claims, ...patch },
      "sealedlines+sd-jwt",
    );
    const receiptId = createHash("sha256").update(receipt).digest("base64url");
    await assert.rejects(
      verifyChain(
        bytes({
          v: 1,
          kind: "initial",
          key: newCase.key,
          delivery: await newCase.signJws({
            ...newCase.first,
            receiptId,
            presentation: [receipt, ...parts.slice(1)].join("~"),
          }),
        }),
      ),
      fails("E_PROFILE", 1),
    );
  }
  const disclosure = JSON.parse(Buffer.from(parts[1], "base64url"));
  disclosure[2].text = "Texto cambiado";
  parts[1] = bytes(disclosure).toString("base64url");
  await assert.rejects(
    verifyChain(
      bytes({
        v: 1,
        kind: "initial",
        key: newCase.key,
        delivery: await newCase.signJws({
          ...newCase.first,
          presentation: parts.join("~"),
        }),
      }),
    ),
    // El texto ya no corresponde a ningún resumen firmado: lo rechaza la biblioteca SD-JWT.
    fails("E_SD_JWT", 1),
  );
});
test("JSON estricto: duplicados, enteros, Unicode, profundidad, BOM y límites", () => {
  const req = JSON.parse(request);
  for (const [bad, code] of [
    [Buffer.from("\ufeff" + request), "E_ENCODING"],
    [Buffer.from('{"v":1,"v":1}'), "E_JSON"],
    [Buffer.from('{"v":1e0}'), "E_JSON"],
    [Buffer.from('{"v":1.0}'), "E_JSON"],
    [Buffer.from('{"v":1,}'), "E_JSON"],
    [Buffer.from("/*x*/{}"), "E_JSON"],
    [Buffer.from('{"x":"\\ud800"}'), "E_JSON"],
    [Buffer.from("[".repeat(13) + "0" + "]".repeat(13)), "E_JSON"],
    [Buffer.from([0xff]), "E_ENCODING"],
    [Buffer.alloc(0), "E_SIZE"],
    [Buffer.from("{}"), "E_SCHEMA"],
  ])
    assert.throws(() => document("envelope", bad), fails(code));
  assert.throws(
    () =>
      document("envelope", Buffer.concat([request, Buffer.alloc(4096, 32)])),
    fails("E_SIZE"),
  );
  assert.throws(
    () => document("envelope", Buffer.alloc(12 * 1024 * 1024 + 1, 32)),
    fails("E_SIZE"),
  );
  assert.throws(
    () => document("envelope", bytes({ ...req, slot: 1.5 })),
    fails("E_JSON"),
  );
});
test("cada clase de fallo conserva su código y el archivo al que corresponde", async () => {
  const flip = (envelopeBytes) => {
    const envelope = JSON.parse(envelopeBytes);
    const parts = envelope.delivery.split(".");
    const signature = Buffer.from(parts[2], "base64url");
    signature[0] ^= 1;
    parts[2] = signature.toString("base64url");
    return bytes({ ...envelope, delivery: parts.join(".") });
  };
  const { initial, request, grant, key } = newCase;
  await assert.rejects(
    verifyChain(flip(initial)),
    fails("E_OUTER_SIGNATURE", 1),
  );
  await assert.rejects(
    verifyChain(initial, request, flip(grant)),
    fails("E_OUTER_SIGNATURE", 3),
  );
  // Firma exterior hecha con otra clave: la clave aportada es válida, pero no la verifica.
  const other = await fresh();
  await assert.rejects(
    verifyChain(bytes({ ...JSON.parse(initial), key: other.key })),
    fails("E_OUTER_SIGNATURE", 1),
  );
  // Cabecera sustituida por otra con un algoritmo no admitido.
  const swapped = JSON.parse(initial).delivery.split(".");
  swapped[0] = bytes({
    alg: "HS256",
    typ: "sealedlines-delivery+jwt",
  }).toString("base64url");
  await assert.rejects(
    verifyChain(bytes({ ...JSON.parse(initial), delivery: swapped.join(".") })),
    fails("E_OUTER_SIGNATURE", 1),
  );
  // Coordenada con codificación no canónica y punto fuera de la curva.
  for (const x of ["A".repeat(42) + "B", "A".repeat(43)])
    await assert.rejects(
      verifyChain(bytes({ ...JSON.parse(initial), key: { ...key, x } })),
      fails("E_KEY", 1),
    );
  // Tipo de sobre inesperado en cada posición.
  await assert.rejects(verifyChain(request), fails("E_KIND", 1));
  await assert.rejects(
    verifyChain(initial, grant, request),
    fails("E_KIND", 2),
  );
  await assert.rejects(
    verifyChain(initial, request, initial),
    fails("E_KIND", 3),
  );
  // Sobre firmado como inicial y presentado como ampliación.
  await assert.rejects(
    verifyChain(
      initial,
      request,
      bytes({ v: 1, kind: "grant", delivery: JSON.parse(initial).delivery }),
    ),
    fails("E_KIND", 3),
  );
  // Lectura estricta y esquema, con el índice del archivo afectado.
  await assert.rejects(
    verifyChain(bytes({ v: 1, kind: "initial", secret: "NO_IMPRIMIR" })),
    fails("E_SCHEMA", 1),
  );
  await assert.rejects(
    verifyChain(bytes({ ...JSON.parse(initial), v: 2 })),
    fails("E_SCHEMA", 1),
  );
  await assert.rejects(
    verifyChain(initial, Buffer.from('{"v":1,"v":1}'), grant),
    fails("E_JSON", 2),
  );
  await assert.rejects(
    verifyChain(initial, request, Buffer.from([0xff])),
    fails("E_ENCODING", 3),
  );
  await assert.rejects(
    verifyChain(Buffer.alloc(12 * 1024 * 1024 + 1, 32)),
    fails("E_SIZE", 1),
  );
  await assert.rejects(
    verifyChain(
      initial,
      Buffer.concat([request, Buffer.alloc(4096, 32)]),
      grant,
    ),
    fails("E_SIZE", 2),
  );
  // Par petición/ampliación de otro recibo, con firmas válidas de la misma clave.
  await assert.rejects(
    verifyChain(initial, other.request, grant),
    fails("E_CHAIN", 2),
  );
  // Petición sobre una posición que la entrega inicial ya revelaba.
  const revealed = {
    ...newCase.second,
    slots: [3],
    presentation: newCase.first.presentation,
  };
  await assert.rejects(
    verifyChain(
      initial,
      bytes({ ...JSON.parse(request), slot: 3 }),
      bytes({ v: 1, kind: "grant", delivery: await newCase.signJws(revealed) }),
    ),
    fails("E_POSITION", 2),
  );
  // Un fallo inesperado (aquí, un argumento que no son bytes) no escapa sin código.
  await assert.rejects(verifyChain(null), fails("E_INTERNAL", 1));
});
test("el error no transporta contenido y la causa de biblioteca queda aparte", async () => {
  const error = await verifyChain(
    bytes({ v: 1, kind: "initial", secret: "NO_IMPRIMIR" }),
  ).catch((e) => e);
  assert.ok(!String(error).includes("NO_IMPRIMIR"));
  assert.equal(String(error), "VerifyError: Formato o contexto no válido");
  const decoding = await verifyChain(Buffer.from([0xff])).catch((e) => e);
  assert.equal(decoding.code, "E_ENCODING");
  assert.ok(decoding.cause instanceof TypeError);
  assert.equal(String(decoding), "VerifyError: Formato o contexto no válido");
  assert.throws(() => new VerifyError("E_INVENTADO"), TypeError);
});

const cliPath = fileURLToPath(new URL("./cli.mjs", import.meta.url));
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
    assert.doesNotMatch(
      shown.stdout,
      /[\u0000-\u0009\u000b-\u001f\u007f-\u009f\u061c\u200e\u200f\u2028-\u202e\u2066-\u2069\ufeff]/,
    );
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
    const productionModules = (
      await readdir(new URL(".", import.meta.url))
    ).filter((name) => name.endsWith(".mjs") && !name.endsWith(".test.mjs"));
    const copy = join(dir, "sin-esquemas", "verify");
    const bare = join(dir, "sin-dependencias", "verify");
    for (const target of [copy, bare]) {
      await mkdir(target, { recursive: true });
      for (const name of productionModules)
        await copyFile(
          new URL(`./${name}`, import.meta.url),
          join(target, name),
        );
    }
    const local = fileURLToPath(new URL("./node_modules", import.meta.url));
    await symlink(
      existsSync(join(local, "ajv"))
        ? local
        : fileURLToPath(new URL("../node_modules", import.meta.url)),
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

// ---- Formato 2: recibo rellenado hasta un cubo con resúmenes señuelo ----
const fixedV2 = async (name) =>
  readFile(new URL(`../examples/interop-v2/${name}`, import.meta.url));
const position = (slot) => `m${String(slot).padStart(3, "0")}`;
const revealedPositions = (result) =>
  result.lines.filter((l) => l.kind === "revealed").map((l) => l.position);
// Emisión v2 de Node: `size` mensajes reales contiguos a partir de `start`; el resto del cubo son
// señuelos de la biblioteca. Revela el último mensaje y amplía con el anterior, si existe.
async function freshV2({
  size = 3,
  start = 6,
  bucket = 16,
  receiptV = 2,
} = {}) {
  const { privateKey, publicKey } = generateKeyPairSync("ec", {
    namedCurve: "P-256",
  });
  const signJws = (value, typ = "sealedlines-delivery+jwt") =>
    new CompactSign(bytes(value))
      .setProtectedHeader({ alg: "ES256", typ })
      .sign(privateKey);
  const issuer = new SdJwtInstance({
    signAlg: "ES256",
    hashAlg: "sha-256",
    saltGenerator: async () => randomBytes(32).toString("base64url"),
    hasher: async (data) =>
      new Uint8Array(createHash("sha256").update(data).digest()),
    signer: async (data) =>
      sign("sha256", Buffer.from(data), {
        key: privateKey,
        dsaEncoding: "ieee-p1363",
      }).toString("base64url"),
  });
  const claims = { v: receiptV, iss: `urn:uuid:${randomUUID()}`, n: bucket };
  const frame = {};
  for (let slot = 1; slot <= bucket; slot++) {
    const name = position(slot);
    if (slot >= start && slot < start + size) {
      claims[name] = {
        [name]: {
          alias: "A",
          text: slot === start + size - 1 ? "Mensaje v2" : `PRIVADO_V2_${slot}`,
        },
      };
      frame[name] = { _sd: [name] };
    } else {
      claims[name] = {};
      frame[name] = { _sd_decoy: 1 };
    }
  }
  const full = await issuer.issue(claims, frame, {
    header: { typ: "sealedlines+sd-jwt" },
  });
  const receiptId = createHash("sha256")
    .update(full.split("~")[0])
    .digest("base64url");
  const requestId = randomUUID();
  const make = async (kind, slot, v = 2) => ({
    v,
    kind,
    receiptId,
    slots: [slot],
    presentation: await issuer.present(full, {
      [position(slot)]: { [position(slot)]: true },
    }),
    ...(kind === "grant" ? { requestId } : {}),
  });
  const last = start + size - 1;
  const first = await make("initial", last);
  const { kty, crv, x, y } = publicKey.export({ format: "jwk" });
  const key = { kty, crv, x, y };
  const result = {
    key,
    signJws,
    make,
    first,
    last,
    receiptId,
    requestId,
    initial: bytes({
      v: 2,
      kind: "initial",
      key,
      delivery: await signJws(first),
    }),
  };
  if (size > 1) {
    result.second = await make("grant", last - 1);
    result.request = bytes({
      v: 1,
      kind: "request",
      receiptId,
      requestId,
      slot: last - 1,
    });
    result.grant = bytes({
      v: 2,
      kind: "grant",
      delivery: await signJws(result.second),
    });
  }
  return result;
}
test("formato 2: ejemplos fijos, cubo completo y petición sobre relleno", async () => {
  const expected = JSON.parse(await fixedV2("esperado.json"));
  const first = await fixedV2("01-inicial.slines");
  const ask = await fixedV2("02-pedir-contexto.slines");
  const more = await fixedV2("03-ampliacion.slines");
  const filler = await fixedV2("04-pedir-relleno.slines");
  const opened = await verifyChain(first);
  const expanded = await verifyChain(first, ask, more);
  assert.equal(opened.format, 2);
  assert.equal(opened.receipt_id, expected.receiptId);
  assert.equal(opened.lines.length, expected.positions);
  assert.deepEqual(revealedPositions(opened), expected.firstVisible);
  assert.deepEqual(revealedPositions(expanded), expected.afterGrantVisible);
  assert.equal(
    expanded.lines[expected.afterGrantVisible[0] - 1].text,
    "Voy a denunciar el vertido.",
  );
  // El mensaje real nunca entregado y el relleno se ven igual: privados.
  for (const slot of [...expected.neverDisclosed, expected.fillerRequested])
    assert.deepEqual(expanded.lines[slot - 1], {
      kind: "private",
      position: slot,
    });
  assert.ok(!JSON.stringify(expanded).includes("PRIVADO_INTEROP_01"));
  // La petición sobre relleno es un documento v1 válido, pero esa ampliación no la responde.
  assert.equal(document("envelope", filler).slot, expected.fillerRequested);
  await assert.rejects(
    verifyChain(first, filler, more),
    fails("E_REQUEST_MISMATCH", 3),
  );
  // Los ejemplos v1 siguen siendo formato 1 y no se encadenan con los v2.
  assert.equal((await verifyChain(initial)).format, 1);
  await assert.rejects(
    verifyChain(initial, request, more),
    fails("E_OUTER_SIGNATURE", 3),
  );
  await assert.rejects(
    verifyChain(first, request, grant),
    fails("E_OUTER_SIGNATURE", 3),
  );
  await assert.rejects(verifyChain(first, request, more), fails("E_CHAIN", 2));
});
test("formato 2: emisión nueva de Node con señuelos de la biblioteca", async () => {
  const fresh2 = await freshV2();
  const result = await verifyChain(
    fresh2.initial,
    fresh2.request,
    fresh2.grant,
  );
  assert.equal(result.format, 2);
  assert.equal(result.lines.length, 16);
  assert.deepEqual(revealedPositions(result), [7, 8]);
  assert.equal(result.lines[7].text, "Mensaje v2");
  assert.ok(!JSON.stringify(result).includes("PRIVADO_V2_6"));
});
test("formato 2: el archivo no depende del tamaño real dentro del cubo", async () => {
  // Mismo mensaje revelado en la posición 16 para tramos de 1 a 16 mensajes.
  const lengths = new Set();
  const shapes = new Set();
  for (let size = 1; size <= 16; size++) {
    const made = await freshV2({ size, start: 17 - size });
    const result = await verifyChain(made.initial);
    assert.equal(result.lines.length, 16);
    assert.deepEqual(revealedPositions(result), [16]);
    lengths.add(made.initial.length);
    const receipt = JSON.parse(
      Buffer.from(
        made.first.presentation.split("~")[0].split(".")[1],
        "base64url",
      ),
    );
    receipt.iss = "EMISOR";
    for (let slot = 1; slot <= 16; slot++) {
      assert.equal(receipt[position(slot)]._sd.length, 1);
      receipt[position(slot)]._sd[0] = "RESUMEN";
    }
    shapes.add(JSON.stringify(receipt));
  }
  assert.equal(lengths.size, 1);
  assert.equal(shapes.size, 1);
});
test("formato 2: mezcla de versiones, cubos y tipos fuera del contrato", async () => {
  const made = await freshV2();
  const envelope = (value, v = 2, kind = "initial") =>
    made.signJws(value).then((delivery) =>
      bytes({
        v,
        kind,
        ...(kind === "initial" ? { key: made.key } : {}),
        delivery,
      }),
    );
  // Sobre v2 con entrega v1 firmada, y al revés.
  await assert.rejects(
    verifyChain(await envelope({ ...made.first, v: 1 })),
    fails("E_SCHEMA", 1),
  );
  await assert.rejects(
    verifyChain(await envelope(made.first, 1)),
    fails("E_PROFILE", 1),
  );
  // Ampliación en un sobre de otra versión que la entrega inicial.
  await assert.rejects(
    verifyChain(
      made.initial,
      made.request,
      await envelope(made.second, 1, "grant"),
    ),
    fails("E_PROFILE", 3),
  );
  // Entrega v2 con un recibo que declara la versión 1, y recibo v2 que no es un cubo.
  const mixed = await freshV2({ receiptV: 1 });
  await assert.rejects(verifyChain(mixed.initial), fails("E_PROFILE", 1));
  const small = await freshV2({ size: 3, start: 1, bucket: 3 });
  await assert.rejects(verifyChain(small.initial), fails("E_PROFILE", 1));
  // La petición no tiene versión 2 y las versiones desconocidas no se leen.
  await assert.rejects(
    verifyChain(
      made.initial,
      bytes({ ...JSON.parse(made.request), v: 2 }),
      made.grant,
    ),
    fails("E_SCHEMA", 2),
  );
  await assert.rejects(
    verifyChain(bytes({ ...JSON.parse(made.initial), v: 3 })),
    fails("E_SCHEMA", 1),
  );
  // Selección firmada que señala una posición de relleno: no hay revelación que la respalde.
  await assert.rejects(
    verifyChain(await envelope({ ...made.first, slots: [1] })),
    fails("E_POSITION", 1),
  );
  // Nada de lo anterior impide leer el caso correcto.
  assert.equal((await verifyChain(made.initial)).format, 2);
});
test("formato 2: el CLI avisa del relleno y solo en ese formato", () => {
  const run = (...files) =>
    spawnSync(
      process.execPath,
      [
        fileURLToPath(new URL("./cli.mjs", import.meta.url)),
        ...files.map((name) =>
          fileURLToPath(new URL(`../examples/${name}`, import.meta.url)),
        ),
      ],
      { encoding: "utf8" },
    );
  const second = run("interop-v2/01-inicial.slines");
  assert.equal(second.status, 0);
  assert.equal(second.stderr, "");
  const parsed = JSON.parse(second.stdout);
  assert.equal(parsed.format, 2);
  assert.equal(parsed.lines.length, 16);
  assert.match(parsed.relleno, /relleno/);
  assert.ok(!second.stdout.includes("Si haces eso"));
  const first = run("interop/01-inicial.slines");
  assert.equal(first.status, 0);
  const plain = JSON.parse(first.stdout);
  assert.equal(plain.format, 1);
  assert.ok(!("relleno" in plain));
});
