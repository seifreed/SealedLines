// Reglas que el contrato también expresa: el núcleo las aplica por sí mismo. Los contratos se le
// inyectan (la página trae los suyos, generados al construirse), así que aquí se le da uno que
// lo admite todo en lugar del que se prueba: lo que sigue rechazándose lo rechaza el código.
// Los demás contratos son los de `schemas/` y las firmas son válidas.
import assert from "node:assert/strict";
import { randomBytes } from "node:crypto";
import { test } from "node:test";
import { createVerifier } from "../chain.mjs";
import { loadValidators } from "../schemas.mjs";
import { verifyChain } from "../verify.mjs";
import {
  bytes,
  disclosureOf,
  fails,
  grantWith,
  handmadeInitial,
  initialWith,
  newCase,
  parsed,
  sealed,
  textAt,
} from "./support.mjs";

/** @import { SchemaName } from "../contracts.mjs" */

/**
 * Verificador con los contratos de `schemas/` salvo el indicado, que lo admite todo.
 * @param {SchemaName} name
 */
const without = (name) =>
  createVerifier({ ...loadValidators(), [name]: () => true });

const MESSAGE = { alias: "A", text: "Mensaje a mano" };

test("sin el contrato de la entrega: la ampliación revela una sola posición, la presentación tiene su tope y acaba en separador", async () => {
  const { verifyChain: lax } = without("delivery");
  const { initial, request, grant } = newCase;
  // Con el contrato relajado, la cadena correcta se sigue leyendo.
  assert.equal(textAt(await lax(initial, request, grant), 2), "Contexto nuevo");
  // Ampliación que, además de la posición pedida, revela otra que nadie pidió.
  const wide = await grantWith(newCase, await newCase.make("grant", 1, 2));
  const asking = bytes({ ...parsed(request), slot: 1 });
  await assert.rejects(
    lax(initial, asking, wide),
    fails("E_REQUEST_MISMATCH", 3),
  );
  await assert.rejects(
    verifyChain(initial, asking, wide),
    fails("E_PROFILE", 3),
  );
  // Presentación de 8 MiB justos, con una revelación enorme tras el recibo: cabe, y lo que se
  // rechaza es la revelación. Con un byte más ya no se llega a mirarla.
  const LIMIT = 8 * 1024 * 1024;
  /** @param {number} size */
  const sized = (size) => {
    const start = `${newCase.first.presentation}`;
    return `${start}${"A".repeat(size - start.length - 1)}~`;
  };
  assert.equal(sized(LIMIT).length, LIMIT);
  await assert.rejects(
    lax(
      await initialWith(newCase, {
        ...newCase.first,
        presentation: sized(LIMIT),
      }),
    ),
    fails("E_DISCLOSURE", 1),
  );
  await assert.rejects(
    lax(
      await initialWith(newCase, {
        ...newCase.first,
        presentation: sized(LIMIT + 1),
      }),
    ),
    fails("E_SIZE", 1),
  );
  // Un recibo mayor que su tope en una presentación que además no acaba en separador: se
  // comunica el tamaño, que se mira antes.
  const oversized = "A".repeat(256 * 1024 + 1);
  await assert.rejects(
    lax(
      await initialWith(newCase, {
        ...newCase.first,
        presentation: oversized,
      }),
    ),
    fails("E_SIZE", 1),
  );
  // Presentación que no acaba en separador. Lo que queda tras el último no es una revelación:
  // la biblioteca lo toma por una clave de enlace, y si tiene forma de JWS no lo verifica.
  const { delivery } = parsed(initial);
  for (const tail of ["x", delivery]) {
    const presentation = `${newCase.first.presentation}${tail}`;
    await assert.rejects(
      lax(await initialWith(newCase, { ...newCase.first, presentation })),
      fails("E_SD_JWT", 1),
      tail,
    );
  }
});

test("sin el contrato del sobre: una JWS sin sus tres partes o con caracteres de fuera del alfabeto se rechaza con su código", async () => {
  const { verifyChain: lax } = without("envelope");
  const envelope = parsed(newCase.initial);
  assert.equal(textAt(await lax(newCase.initial), 3), "Mensaje nuevo");
  const [header, payload, signature] = envelope.delivery.split(".");
  /** @type {[name: string, delivery: string][]} */
  const malformed = [
    ["sin firma", `${header}.${payload}`],
    ["solo la cabecera", header],
    ["cuatro partes", `${envelope.delivery}.${signature}`],
    ["contenido con un carácter ajeno", `${header}.${payload}*.${signature}`],
    ["firma con relleno", `${header}.${payload}.${signature}==`],
  ];
  for (const [name, delivery] of malformed)
    await assert.rejects(
      lax(bytes({ ...envelope, delivery })),
      fails("E_OUTER_SIGNATURE", 1),
      name,
    );
  for (const x of [`${envelope.key.x.slice(0, -1)}*`, 5, ""])
    await assert.rejects(
      lax(bytes({ ...envelope, key: { ...envelope.key, x } })),
      fails("E_KEY", 1),
      JSON.stringify(x),
    );
});

test("sin el contrato de la revelación: la sal tiene de 16 a 64 bytes", async () => {
  const { verifyChain: lax } = without("disclosure");
  /** @param {number} size Tamaño de la sal, en bytes. */
  const salted = (size) => {
    const salt = randomBytes(size).toString("base64url");
    const disclosure = disclosureOf("m001", MESSAGE, salt);
    return handmadeInitial(newCase, {
      positions: { m001: sealed(disclosure) },
      disclosures: [disclosure],
      slots: [1],
    });
  };
  for (const size of [16, 64])
    assert.equal(
      textAt(await lax(await salted(size)), 1),
      MESSAGE.text,
      `${size}`,
    );
  for (const size of [15, 65])
    await assert.rejects(
      lax(await salted(size)),
      fails("E_DISCLOSURE", 1),
      `${size}`,
    );
  // Una sal con un carácter de fuera del alfabeto no es base64url.
  const disclosure = disclosureOf("m001", MESSAGE, `${"A".repeat(21)}*`);
  await assert.rejects(
    lax(
      await handmadeInitial(newCase, {
        positions: { m001: sealed(disclosure) },
        disclosures: [disclosure],
        slots: [1],
      }),
    ),
    fails("E_DISCLOSURE", 1),
  );
});

test("sin el contrato del recibo: resumen de 32 bytes, SHA-256 y posiciones sin nada más que su revelación", async () => {
  const { verifyChain: lax } = without("receipt");
  const disclosure = disclosureOf("m002", MESSAGE);
  /**
   * @param {Record<string, unknown>} positions
   * @param {Record<string, unknown>} [claims]
   */
  const sealing = (positions, claims = {}) =>
    handmadeInitial(newCase, {
      positions: { m001: sealed(), m002: sealed(disclosure), ...positions },
      disclosures: [disclosure],
      slots: [2],
      claims,
    });
  assert.equal(textAt(await lax(await sealing({})), 2), MESSAGE.text);
  // Resumen canónico de 31 bytes en una posición que no se revela.
  const short = { _sd: [randomBytes(31).toString("base64url")] };
  await assert.rejects(
    lax(await sealing({ m001: short })),
    fails("E_PROFILE", 1),
  );
  // Recibo que declara otro algoritmo de resumen: no se resume con SHA-256 en su nombre.
  await assert.rejects(
    lax(await sealing({}, { _sd_alg: "sha-512" })),
    fails("E_SD_JWT", 1),
  );
  // Posición privada, y posición revelada, con una declaración en claro junto a su resumen.
  for (const name of ["m001", "m002"]) {
    const extra = {
      ...sealed(name === "m002" ? disclosure : undefined),
      nota: "en claro",
    };
    await assert.rejects(
      lax(await sealing({ [name]: extra })),
      fails("E_DISCLOSURE", 1),
      name,
    );
  }
});
