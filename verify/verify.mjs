import { readFile } from "node:fs/promises";
import { createHash } from "node:crypto";
import Ajv from "ajv/dist/2020.js";
import { parseTree } from "jsonc-parser";
import { importJWK, compactVerify } from "jose";
import { SdJwtInstance } from "@sd-jwt/core";

const ajv = new Ajv({ strict: true });
const validators = {};
for (const name of ["envelope", "header", "delivery", "receipt", "disclosure"])
  validators[name] = ajv.compile(
    JSON.parse(
      await readFile(
        new URL(`../schemas/${name}.schema.json`, import.meta.url),
        "utf8",
      ),
    ),
  );
export const MAX_FILE = 12 * 1024 * 1024;
const check = (condition) => {
  if (!condition) throw new Error("Formato o contexto no válido");
};
const hash = (bytes) => createHash("sha256").update(bytes).digest("base64url");
function b64(text, limit) {
  check(
    typeof text === "string" &&
      text.length > 0 &&
      /^[A-Za-z0-9_-]+$/.test(text) &&
      text.length <= limit,
  );
  const bytes = Buffer.from(text, "base64url");
  check(bytes.toString("base64url") === text);
  return bytes;
}
export function document(name, bytes, limit = MAX_FILE) {
  check(
    bytes.length > 0 &&
      bytes.length <= limit &&
      !(bytes[0] === 239 && bytes[1] === 187 && bytes[2] === 191),
  );
  const text = new TextDecoder("utf-8", { fatal: true }).decode(bytes),
    errors = [];
  const tree = parseTree(text, errors, {
    disallowComments: true,
    allowTrailingComma: false,
    allowEmptyContent: false,
  });
  check(tree && errors.length === 0);
  const walk = (node, depth) => {
    check(depth <= 12);
    if (node.type === "object") {
      const names = new Set();
      for (const property of node.children ?? []) {
        const [key, value] = property.children;
        check(key.value.isWellFormed() && !names.has(key.value));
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
      );
    else if (node.type === "string") check(node.value.isWellFormed());
  };
  walk(tree, 1);
  const value = JSON.parse(text);
  check(validators[name](value));
  if (name === "envelope" && value.kind === "request")
    check(bytes.length <= 4096);
  return value;
}
async function jws(compact, key, typ, kind) {
  check(typeof compact === "string");
  const parts = compact.split(".");
  check(parts.length === 3);
  const header = document("header", b64(parts[0], 1400), 1024);
  check(header.typ === typ);
  const payload = b64(parts[1], MAX_FILE);
  check(b64(parts[2], 86).length === 64);
  const result = await compactVerify(compact, key, { algorithms: ["ES256"] });
  check(Buffer.from(result.payload).equals(payload));
  return document(kind, payload);
}
async function delivery(envelope, key) {
  const outer = await jws(
    envelope.delivery,
    key,
    "sealedlines-delivery+jwt",
    "delivery",
  );
  check(
    outer.kind === envelope.kind &&
      Buffer.byteLength(outer.presentation) <= 8 * 1024 * 1024,
  );
  const [receipt, ...rest] = outer.presentation.split("~");
  check(Buffer.byteLength(receipt) <= 256 * 1024);
  check(rest.pop() === "");
  const claims = await jws(receipt, key, "sealedlines+sd-jwt", "receipt");
  const receiptId = hash(Buffer.from(receipt, "ascii"));
  check(receiptId === outer.receiptId);
  const names = Array.from(
    { length: claims.n },
    (_, i) => `m${String(i + 1).padStart(3, "0")}`,
  );
  check(
    Object.keys(claims).length === claims.n + 4 &&
      names.every((name) => Object.hasOwn(claims, name)),
  );
  const digests = new Set();
  for (const name of names) {
    const digest = claims[name]._sd[0];
    check(b64(digest, 43).length === 32 && !digests.has(digest));
    digests.add(digest);
  }
  check(
    outer.slots.every(
      (slot, i) => slot <= claims.n && (i === 0 || slot > outer.slots[i - 1]),
    ),
  );
  const disclosed = new Map();
  for (const encoded of rest) {
    const [salt, name, value] = document("disclosure", b64(encoded, 32768));
    const saltBytes = b64(salt, 86);
    check(saltBytes.length >= 16 && saltBytes.length <= 64);
    check(
      Buffer.byteLength(value.text) <= 8192 &&
        /[^\p{White_Space}]/u.test(value.text) &&
        !/[\r\0]/.test(value.text) &&
        !disclosed.has(name),
    );
    disclosed.set(name, value);
  }
  const sdk = new SdJwtInstance({
    hashAlg: "sha-256",
    hasher: async (data, algorithm) => {
      check(algorithm === "sha-256");
      return new Uint8Array(createHash("sha256").update(data).digest());
    },
    verifier: async (data, signature) => {
      try {
        await jws(`${data}.${signature}`, key, "sealedlines+sd-jwt", "receipt");
        return true;
      } catch {
        return false;
      }
    },
  });
  const { payload } = await sdk.verify(outer.presentation);
  const lines = names.map((name, i) => {
    const value = payload[name];
    check(value && typeof value === "object" && !Array.isArray(value));
    if (!disclosed.has(name)) {
      check(Object.keys(value).length === 0);
      return { kind: "private", position: i + 1 };
    }
    check(Object.keys(value).length === 1 && Object.hasOwn(value, name));
    check(
      value[name].alias === disclosed.get(name).alias &&
        value[name].text === disclosed.get(name).text &&
        Object.keys(value[name]).length === 2,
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
  );
  return { receiptId, receipt, lines, outer };
}
// Auditor sin persistencia: coteja un par explícito petición/respuesta; no lo convierte en petición local del visor.
export async function verifyChain(
  initialBytes,
  requestBytes = null,
  grantBytes = null,
  expectedReceipt = null,
) {
  const initial = document("envelope", initialBytes);
  check(initial.kind === "initial");
  for (const coordinate of ["x", "y"])
    check(b64(initial.key[coordinate], 43).length === 32);
  const key = await importJWK(initial.key, "ES256");
  const first = await delivery(initial, key);
  if (expectedReceipt !== null) check(first.receiptId === expectedReceipt);
  let lines = first.lines;
  if (requestBytes !== null || grantBytes !== null) {
    check(requestBytes !== null && grantBytes !== null);
    const request = document("envelope", requestBytes),
      grant = document("envelope", grantBytes);
    check(request.kind === "request" && grant.kind === "grant");
    const second = await delivery(grant, key);
    check(
      second.receipt === first.receipt &&
        second.receiptId === first.receiptId &&
        request.receiptId === first.receiptId,
    );
    check(
      second.outer.requestId === request.requestId &&
        second.outer.slots.length === 1 &&
        second.outer.slots[0] === request.slot,
    );
    check(first.lines[request.slot - 1]?.kind === "private");
    lines = first.lines.map((line, i) =>
      second.lines[i].kind === "revealed" ? second.lines[i] : line,
    );
  }
  return {
    receipt_id: first.receiptId,
    comparison:
      expectedReceipt === null ? "pendiente" : "identificador coincidente",
    lines,
  };
}
