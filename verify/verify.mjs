import { readFileSync } from "node:fs";
import { createHash } from "node:crypto";
import Ajv from "ajv/dist/2020.js";
import { parseTree } from "jsonc-parser";
import { importJWK, compactVerify } from "jose";
import { SdJwtInstance } from "@sd-jwt/core";

// Códigos estables de diagnóstico. Cada comprobación recibe el suyo en el punto de llamada;
// ninguno se deriva de los datos leídos. La tabla comentada está en verify/README.md.
export const CODES = Object.freeze([
  "E_USAGE",
  "E_READ",
  "E_SIZE",
  "E_ENCODING",
  "E_JSON",
  "E_SCHEMA",
  "E_KIND",
  "E_KEY",
  "E_OUTER_SIGNATURE",
  "E_RECEIPT_SIGNATURE",
  "E_PROFILE",
  "E_RECEIPT_ID",
  "E_SD_JWT",
  "E_DISCLOSURE",
  "E_POSITION",
  "E_CHAIN",
  "E_REQUEST_MISMATCH",
  "E_RECEIPT_MISMATCH",
  "E_SCHEMAS_UNAVAILABLE",
  "E_DEPENDENCIES",
  "E_INTERNAL",
]);
// El mensaje es constante: los errores de bibliotecas quedan solo en `cause` y nunca se imprimen,
// porque pueden incluir valores de los archivos o rutas.
export class VerifyError extends Error {
  constructor(code, options) {
    if (!CODES.includes(code)) throw new TypeError("Código desconocido");
    super("Formato o contexto no válido", options);
    this.name = "VerifyError";
    this.code = code;
    this.file = null;
  }
}
const check = (condition, code) => {
  if (!condition) throw new VerifyError(code);
};
// Frontera con bibliotecas: su excepción se conserva como causa bajo el código del paso.
const wrap = (code, error) =>
  error instanceof VerifyError
    ? error
    : new VerifyError(code, { cause: error });
// Agrupa bajo un código los fallos de un documento anidado (cabecera, contenido firmado, revelación).
const regroup = (code, error) => new VerifyError(code, { cause: error });
// Anota a cuál de los archivos (1..3) corresponde el fallo, sin sobrescribir una anotación previa.
const tag = (file, error) => {
  const tagged = wrap("E_INTERNAL", error);
  tagged.file ??= file;
  return tagged;
};
const inFile = (file, action) => {
  try {
    return action();
  } catch (error) {
    throw tag(file, error);
  }
};
const inFileAsync = async (file, action) => {
  try {
    return await action();
  } catch (error) {
    throw tag(file, error);
  }
};

// Los cinco contratos v1 y los tres que cambian en la versión 2. Cabecera y revelación son comunes.
const SCHEMAS = [
  "envelope",
  "header",
  "delivery",
  "receipt",
  "disclosure",
  "envelope-v2",
  "delivery-v2",
  "receipt-v2",
];
let validators = null;
// Carga perezosa: un `schemas/` ausente o dañado se comunica con su código, no al importar el módulo.
function loadValidators() {
  if (validators) return validators;
  try {
    const ajv = new Ajv({ strict: true }),
      loaded = {};
    for (const name of SCHEMAS)
      loaded[name] = ajv.compile(
        JSON.parse(
          readFileSync(
            new URL(`../schemas/${name}.schema.json`, import.meta.url),
            "utf8",
          ),
        ),
      );
    return (validators = loaded);
  } catch (error) {
    throw new VerifyError("E_SCHEMAS_UNAVAILABLE", { cause: error });
  }
}
export const MAX_FILE = 12 * 1024 * 1024;
const hash = (bytes) => createHash("sha256").update(bytes).digest("base64url");
function b64(text, limit, code) {
  check(
    typeof text === "string" &&
      text.length > 0 &&
      /^[A-Za-z0-9_-]+$/.test(text) &&
      text.length <= limit,
    code,
  );
  const bytes = Buffer.from(text, "base64url");
  check(bytes.toString("base64url") === text, code);
  return bytes;
}
// `version` elige el contrato del contenido firmado (entrega y recibo) y la fija el sobre que lo
// transporta. El sobre declara la suya: con `v` = 2 se valida contra el contrato v2, que solo admite
// `initial` y `grant`; la petición no tiene versión 2.
export function document(name, bytes, limit = MAX_FILE, version = 1) {
  const loaded = loadValidators();
  check(bytes.length > 0 && bytes.length <= limit, "E_SIZE");
  check(
    !(bytes[0] === 239 && bytes[1] === 187 && bytes[2] === 191),
    "E_ENCODING",
  );
  let text;
  try {
    text = new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch (error) {
    throw new VerifyError("E_ENCODING", { cause: error });
  }
  const errors = [];
  const tree = parseTree(text, errors, {
    disallowComments: true,
    allowTrailingComma: false,
    allowEmptyContent: false,
  });
  check(tree && errors.length === 0, "E_JSON");
  const walk = (node, depth) => {
    check(depth <= 12, "E_JSON");
    if (node.type === "object") {
      const names = new Set();
      for (const property of node.children ?? []) {
        const [key, value] = property.children;
        check(key.value.isWellFormed() && !names.has(key.value), "E_JSON");
        names.add(key.value);
        walk(value, depth + 1);
      }
    } else if (node.type === "array") {
      for (const child of node.children ?? []) walk(child, depth + 1);
    } else if (node.type === "number")
      check(
        /^(0|[1-9][0-9]*)$/.test(
          text.slice(node.offset, node.offset + node.length),
        ) && Number.isSafeInteger(node.value),
        "E_JSON",
      );
    else if (node.type === "string") check(node.value.isWellFormed(), "E_JSON");
  };
  walk(tree, 1);
  let value;
  try {
    value = JSON.parse(text);
  } catch (error) {
    throw new VerifyError("E_JSON", { cause: error });
  }
  const second =
    name === "envelope"
      ? value?.v === 2
      : version === 2 && (name === "delivery" || name === "receipt");
  check(loaded[second ? `${name}-v2` : name](value), "E_SCHEMA");
  if (name === "envelope" && value.kind === "request")
    check(bytes.length <= 4096, "E_SIZE");
  return value;
}
// `signature` cubre la JWS malformada, el tipo inesperado y la firma inválida; el contenido
// firmado que no cumple su esquema se comunica como E_PROFILE.
async function jws(compact, key, typ, kind, signature, version) {
  check(typeof compact === "string", signature);
  const parts = compact.split(".");
  check(parts.length === 3, signature);
  let header;
  try {
    header = document("header", b64(parts[0], 1400, signature), 1024);
  } catch (error) {
    throw regroup(signature, error);
  }
  check(header.typ === typ, signature);
  const payload = b64(parts[1], MAX_FILE, signature);
  check(b64(parts[2], 86, signature).length === 64, signature);
  let result;
  try {
    result = await compactVerify(compact, key, { algorithms: ["ES256"] });
  } catch (error) {
    throw new VerifyError(signature, { cause: error });
  }
  check(Buffer.from(result.payload).equals(payload), signature);
  try {
    return document(kind, payload, MAX_FILE, version);
  } catch (error) {
    throw regroup("E_PROFILE", error);
  }
}
// Versión que declara el contenido de una JWS, sin verificarla. Solo sirve para comprobar que
// coincide con la del sobre; si no se puede leer, lo comunica después el paso de la firma.
function declaredVersion(compact) {
  try {
    return JSON.parse(
      Buffer.from(compact.split(".")[1], "base64url").toString("utf8"),
    )?.v;
  } catch {
    return undefined;
  }
}
// Lee un sobre de entrega. En la versión 2 exige, antes de cualquier firma, que el contenido
// declare esa misma versión: un sobre v2 con una entrega de otra versión no cumple su contrato.
function deliveryEnvelope(bytes) {
  const envelope = document("envelope", bytes);
  if (envelope.v === 2 && typeof envelope.delivery === "string") {
    const declared = declaredVersion(envelope.delivery);
    check(declared === undefined || declared === 2, "E_SCHEMA");
  }
  return envelope;
}
async function delivery(envelope, key) {
  const version = envelope.v;
  const outer = await jws(
    envelope.delivery,
    key,
    "sealedlines-delivery+jwt",
    "delivery",
    "E_OUTER_SIGNATURE",
    version,
  );
  check(outer.kind === envelope.kind, "E_KIND");
  check(Buffer.byteLength(outer.presentation) <= 8 * 1024 * 1024, "E_SIZE");
  const [receipt, ...rest] = outer.presentation.split("~");
  check(Buffer.byteLength(receipt) <= 256 * 1024, "E_SIZE");
  check(rest.pop() === "", "E_SD_JWT");
  const claims = await jws(
    receipt,
    key,
    "sealedlines+sd-jwt",
    "receipt",
    "E_RECEIPT_SIGNATURE",
    version,
  );
  const receiptId = hash(Buffer.from(receipt, "ascii"));
  check(receiptId === outer.receiptId, "E_RECEIPT_ID");
  const names = Array.from(
    { length: claims.n },
    (_, i) => `m${String(i + 1).padStart(3, "0")}`,
  );
  check(
    Object.keys(claims).length === claims.n + 4 &&
      names.every((name) => Object.hasOwn(claims, name)),
    "E_PROFILE",
  );
  const digests = new Set();
  for (const name of names) {
    const digest = claims[name]._sd[0];
    check(
      b64(digest, 43, "E_PROFILE").length === 32 && !digests.has(digest),
      "E_PROFILE",
    );
    digests.add(digest);
  }
  check(
    outer.slots.every(
      (slot, i) => slot <= claims.n && (i === 0 || slot > outer.slots[i - 1]),
    ),
    "E_POSITION",
  );
  const disclosed = new Map();
  for (const encoded of rest) {
    let salt, name, value;
    try {
      [salt, name, value] = document(
        "disclosure",
        b64(encoded, 32768, "E_DISCLOSURE"),
      );
    } catch (error) {
      throw regroup("E_DISCLOSURE", error);
    }
    const saltBytes = b64(salt, 86, "E_DISCLOSURE");
    check(saltBytes.length >= 16 && saltBytes.length <= 64, "E_DISCLOSURE");
    check(
      Buffer.byteLength(value.text) <= 8192 &&
        /[^\p{White_Space}]/u.test(value.text) &&
        !/[\r\0]/.test(value.text) &&
        !disclosed.has(name),
      "E_DISCLOSURE",
    );
    disclosed.set(name, value);
  }
  const sdk = new SdJwtInstance({
    hashAlg: "sha-256",
    hasher: async (data, algorithm) => {
      check(algorithm === "sha-256", "E_SD_JWT");
      return new Uint8Array(createHash("sha256").update(data).digest());
    },
    verifier: async (data, signature) => {
      try {
        await jws(
          `${data}.${signature}`,
          key,
          "sealedlines+sd-jwt",
          "receipt",
          "E_RECEIPT_SIGNATURE",
          version,
        );
        return true;
      } catch {
        return false;
      }
    },
  });
  let payload;
  try {
    ({ payload } = await sdk.verify(outer.presentation));
  } catch (error) {
    throw new VerifyError("E_SD_JWT", { cause: error });
  }
  const lines = names.map((name, i) => {
    const value = payload[name];
    check(
      value && typeof value === "object" && !Array.isArray(value),
      "E_SD_JWT",
    );
    if (!disclosed.has(name)) {
      check(Object.keys(value).length === 0, "E_DISCLOSURE");
      return { kind: "private", position: i + 1 };
    }
    check(
      Object.keys(value).length === 1 && Object.hasOwn(value, name),
      "E_DISCLOSURE",
    );
    check(
      value[name].alias === disclosed.get(name).alias &&
        value[name].text === disclosed.get(name).text &&
        Object.keys(value[name]).length === 2,
      "E_DISCLOSURE",
    );
    return {
      kind: "revealed",
      position: i + 1,
      alias: value[name].alias,
      text: value[name].text,
    };
  });
  check(
    disclosed.size === outer.slots.length &&
      lines
        .filter((l) => l.kind === "revealed")
        .map((l) => l.position)
        .join(",") === outer.slots.join(","),
    "E_POSITION",
  );
  return { receiptId, receipt, lines, outer, version };
}
// Auditor sin persistencia: coteja un par explícito petición/respuesta; no lo convierte en petición local del visor.
// Rechaza con VerifyError: `code` es uno de CODES y `file` (1..3) indica el archivo, si procede.
export async function verifyChain(
  initialBytes,
  requestBytes = null,
  grantBytes = null,
  expectedReceipt = null,
) {
  try {
    loadValidators();
    const { initial, key, first } = await inFileAsync(1, async () => {
      const initial = deliveryEnvelope(initialBytes);
      check(initial.kind === "initial", "E_KIND");
      for (const coordinate of ["x", "y"])
        check(b64(initial.key[coordinate], 43, "E_KEY").length === 32, "E_KEY");
      let key;
      try {
        key = await importJWK(initial.key, "ES256");
      } catch (error) {
        throw new VerifyError("E_KEY", { cause: error });
      }
      return { initial, key, first: await delivery(initial, key) };
    });
    if (expectedReceipt !== null)
      inFile(1, () =>
        check(first.receiptId === expectedReceipt, "E_RECEIPT_MISMATCH"),
      );
    let lines = first.lines;
    if (requestBytes !== null || grantBytes !== null) {
      check(requestBytes !== null && grantBytes !== null, "E_USAGE");
      const request = inFile(2, () => document("envelope", requestBytes)),
        grant = inFile(3, () => deliveryEnvelope(grantBytes));
      inFile(2, () => check(request.kind === "request", "E_KIND"));
      const second = await inFileAsync(3, async () => {
        check(grant.kind === "grant", "E_KIND");
        const second = await delivery(grant, key);
        check(
          second.receipt === first.receipt &&
            second.receiptId === first.receiptId,
          "E_CHAIN",
        );
        return second;
      });
      inFile(2, () => check(request.receiptId === first.receiptId, "E_CHAIN"));
      inFile(3, () =>
        check(
          second.outer.requestId === request.requestId &&
            second.outer.slots.length === 1 &&
            second.outer.slots[0] === request.slot,
          "E_REQUEST_MISMATCH",
        ),
      );
      inFile(2, () =>
        check(first.lines[request.slot - 1]?.kind === "private", "E_POSITION"),
      );
      lines = first.lines.map((line, i) =>
        second.lines[i].kind === "revealed" ? second.lines[i] : line,
      );
    }
    // En el formato 2 el número de posiciones es un cubo fijo y una posición privada puede ser
    // relleno sin mensaje: `lines` no dice cuántos mensajes tiene el tramo.
    return {
      format: first.version,
      receipt_id: first.receiptId,
      comparison:
        expectedReceipt === null ? "pendiente" : "identificador coincidente",
      lines,
    };
  } catch (error) {
    throw wrap("E_INTERNAL", error);
  }
}
