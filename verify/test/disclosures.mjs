// Reglas de una revelación y codificación canónica, siempre con firmas válidas: lo único que
// separa cada caso de una entrega correcta es la regla que se prueba.
import assert from "node:assert/strict";
import { createHash, randomBytes } from "node:crypto";
import { test } from "node:test";
import { verifyChain } from "../verify.mjs";
import {
  bytes,
  DELIVERY_TYP,
  ephemeralIssuer,
  fails,
  fresh,
  initialWith,
  newCase,
  parsed,
  receiptClaims,
  RECEIPT_TYP,
  signedReceipt,
  textAt,
  withSpareBit,
} from "./support.mjs";

/** @import { ErrorCode } from "../errors.mjs" */

const TEXT_LIMIT_BYTES = 8192;
/** «é» ocupa dos bytes en UTF-8 y un solo carácter: separa el límite en bytes del de caracteres. */
const TWO_BYTES = "é";

/**
 * Texto base64url de un valor JSON.
 * @param {unknown} value
 */
const encoded = (value) => bytes(value).toString("base64url");

/**
 * Un valor JSON en base64url no canónico. Un espacio final, que JSON admite, deja bits sobrantes
 * en el último carácter cuando el tamaño es múltiplo de tres bytes.
 * @param {unknown} value
 */
function looselyEncoded(value) {
  const text = JSON.stringify(value);
  const padded = text.length % 3 === 0 ? `${text} ` : text;
  return withSpareBit(Buffer.from(padded).toString("base64url"));
}

/** @param {string} text */
const digest = (text) => createHash("sha256").update(text).digest("base64url");

test("revelación: un texto con retorno de carro o carácter nulo se rechaza", async () => {
  for (const text of ["línea\rfalsa", "antes\0después", "\r", "a\0"])
    await assert.rejects(
      verifyChain((await fresh(text)).initial),
      fails("E_DISCLOSURE", 1),
      JSON.stringify(text),
    );
  // El salto de línea y el tabulador componen el texto: no son caracteres prohibidos.
  const composed = "una línea\n\tsangrada";
  assert.equal(
    textAt(await verifyChain((await fresh(composed)).initial), 3),
    composed,
  );
});

test("revelación: un texto sin nada visible se rechaza", async () => {
  // Espacios de Unicode, no solo los de ASCII: U+0085 y U+3000 también son blancos.
  for (const text of [" ", " \n\t ", "\u0085", "\u00a0\u2003\u3000"])
    await assert.rejects(
      verifyChain((await fresh(text)).initial),
      fails("E_DISCLOSURE", 1),
      JSON.stringify(text),
    );
  // Un solo carácter visible entre blancos basta, y el texto se conserva entero.
  const padded = " \n x \t";
  assert.equal(
    textAt(await verifyChain((await fresh(padded)).initial), 3),
    padded,
  );
});

test("revelación: el texto cabe en 8 KiB medidos en bytes, no en caracteres", async () => {
  const atLimit = TWO_BYTES.repeat(TEXT_LIMIT_BYTES / 2);
  assert.equal(Buffer.byteLength(atLimit), TEXT_LIMIT_BYTES);
  assert.equal(
    textAt(await verifyChain((await fresh(atLimit)).initial), 3),
    atLimit,
  );
  // Un byte más, con la mitad de caracteres de los que admite el contrato.
  const over = atLimit + "a";
  assert.equal(Buffer.byteLength(over), TEXT_LIMIT_BYTES + 1);
  assert.ok(over.length < TEXT_LIMIT_BYTES);
  await assert.rejects(
    verifyChain((await fresh(over)).initial),
    fails("E_DISCLOSURE", 1),
  );
});

test("revelación: la sal es base64url canónico de 16 a 64 bytes", async () => {
  /** @param {() => string} salt Sal de cada revelación del recibo. */
  const withSalt = async (salt) =>
    (await fresh("Mensaje nuevo", ephemeralIssuer(salt))).initial;
  /** @param {number} size */
  const salt = (size) => randomBytes(size).toString("base64url");
  for (const size of [16, 64])
    assert.equal(
      textAt(await verifyChain(await withSalt(() => salt(size))), 3),
      "Mensaje nuevo",
      `sal de ${size} bytes`,
    );
  // 16 bytes escritos sin su forma canónica: los mismos bytes, otro texto.
  await assert.rejects(
    verifyChain(await withSalt(() => withSpareBit(salt(16)))),
    fails("E_DISCLOSURE", 1),
  );
});

/**
 * Archivo inicial cuya entrega lleva un recibo propio con una sola posición, revelada por la
 * revelación que se indica, escrita tal cual.
 * @param {string} disclosure Revelación ya codificada.
 * @param {string} [name] Declaración del recibo que lleva su resumen.
 */
async function initialRevealing(disclosure, name = "m001") {
  const claims = {
    v: 1,
    iss: receiptClaims(newCase.first.presentation).iss,
    n: 1,
    _sd_alg: "sha-256",
    [name]: { _sd: [digest(disclosure)] },
  };
  const receipt = await newCase.signJws(claims, RECEIPT_TYP);
  return initialWith(newCase, {
    v: 1,
    kind: "initial",
    receiptId: digest(receipt),
    slots: [1],
    presentation: `${receipt}~${disclosure}~`,
  });
}

const SALT = randomBytes(32).toString("base64url");
const MESSAGE = { alias: "A", text: "Mensaje a mano" };

test("revelación: escrita a mano con su resumen firmado se lee, y la que no cumple su forma se rechaza", async () => {
  // El caso correcto, para que los rechazos de abajo solo se deban a lo que cambian.
  const good = encoded([SALT, "m001", MESSAGE]);
  assert.equal(
    textAt(await verifyChain(await initialRevealing(good)), 1),
    MESSAGE.text,
  );
  /** @type {[name: string, disclosure: string, code: ErrorCode][]} */
  const rejected = [
    [
      "base64url no canónico",
      looselyEncoded([SALT, "m001", MESSAGE]),
      "E_DISCLOSURE",
    ],
    ["cuatro elementos", encoded([SALT, "m001", MESSAGE, 1]), "E_DISCLOSURE"],
    [
      "campo sobrante",
      encoded([SALT, "m001", { ...MESSAGE, fecha: "hoy" }]),
      "E_DISCLOSURE",
    ],
    [
      "alias que no es una letra",
      encoded([SALT, "m001", { ...MESSAGE, alias: "Ana" }]),
      "E_DISCLOSURE",
    ],
    [
      "no es JSON estricto",
      Buffer.from(`["${SALT}","m001",{"alias":"A","text":"x",}]`).toString(
        "base64url",
      ),
      "E_DISCLOSURE",
    ],
    [
      "sal de 15 bytes",
      encoded([randomBytes(15).toString("base64url"), "m001", MESSAGE]),
      "E_DISCLOSURE",
    ],
    [
      "sal de 65 bytes",
      encoded([randomBytes(65).toString("base64url"), "m001", MESSAGE]),
      "E_DISCLOSURE",
    ],
  ];
  for (const [name, disclosure, code] of rejected)
    await assert.rejects(
      verifyChain(await initialRevealing(disclosure)),
      fails(code, 1),
      name,
    );
});

test("codificación: la firma exterior, su contenido y su cabecera se exigen en base64url canónico", async () => {
  const { signEncoded, first } = newCase;
  const envelope = parsed(newCase.initial);
  const [header = "", payload = "", signature = ""] =
    envelope.delivery.split(".");
  /** @param {string} delivery */
  const carrying = (delivery) => bytes({ ...envelope, delivery });
  // Firma: los mismos 64 bytes con un bit sobrante. La biblioteca la verificaría.
  await assert.rejects(
    verifyChain(carrying([header, payload, withSpareBit(signature)].join("."))),
    fails("E_OUTER_SIGNATURE", 1),
  );
  // Contenido y cabecera: la firma es válida para el texto no canónico, que es lo firmado.
  await assert.rejects(
    verifyChain(carrying(signEncoded(header, looselyEncoded(first)))),
    fails("E_OUTER_SIGNATURE", 1),
  );
  const looseHeader = looselyEncoded({ alg: "ES256", typ: DELIVERY_TYP });
  await assert.rejects(
    verifyChain(carrying(signEncoded(looseHeader, payload))),
    fails("E_OUTER_SIGNATURE", 1),
  );
  // Las mismas partes, firmadas a mano en su forma canónica, se leen: solo cambiaba eso.
  const canonical = signEncoded(header, encoded(first));
  assert.equal(
    textAt(await verifyChain(carrying(canonical)), 3),
    "Mensaje nuevo",
  );
});

test("codificación: las coordenadas de la clave se exigen en base64url canónico", async () => {
  const { key } = newCase;
  const envelope = parsed(newCase.initial);
  // El mismo punto de la curva, escrito de otra manera.
  for (const coordinate of /** @type {const} */ (["x", "y"]))
    await assert.rejects(
      verifyChain(
        bytes({
          ...envelope,
          key: { ...key, [coordinate]: withSpareBit(key[coordinate]) },
        }),
      ),
      fails("E_KEY", 1),
      coordinate,
    );
});

test("codificación: la firma del recibo y el resumen de cada posición se exigen en base64url canónico", async () => {
  const { first } = newCase;
  const [, ...disclosures] = first.presentation.split("~");
  /**
   * Archivo inicial con ese recibo en lugar del propio, y la referencia que le corresponde.
   * @param {string} receipt
   */
  const sealing = (receipt) =>
    initialWith(newCase, {
      ...first,
      receiptId: digest(receipt),
      presentation: [receipt, ...disclosures].join("~"),
    });
  // Firma interior: el recibo cambia de texto, y la entrega declara el resumen del que lleva.
  const [header = "", payload = "", signature = ""] = signedReceipt(
    first.presentation,
  ).split(".");
  await assert.rejects(
    verifyChain(
      await sealing([header, payload, withSpareBit(signature)].join(".")),
    ),
    fails("E_RECEIPT_SIGNATURE", 1),
  );
  // Resumen de una posición del recibo, en un recibo firmado de nuevo.
  const claims = receiptClaims(first.presentation);
  const looseDigest = await newCase.signJws(
    { ...claims, m001: { _sd: [withSpareBit(claims.m001._sd[0])] } },
    RECEIPT_TYP,
  );
  await assert.rejects(
    verifyChain(await sealing(looseDigest)),
    fails("E_PROFILE", 1),
  );
  // El mismo recibo, firmado de nuevo sin cambiar el resumen, se lee.
  const resigned = await newCase.signJws(claims, RECEIPT_TYP);
  assert.equal(
    textAt(await verifyChain(await sealing(resigned)), 3),
    "Mensaje nuevo",
  );
});
