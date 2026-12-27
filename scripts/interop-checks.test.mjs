// Lo que el ensayo comprueba de una emisión de Rust, pieza a pieza: cada caso es una emisión bien
// firmada que incumple una sola cosa, y debe fallar justo en la comprobación que la vigila.
import assert from "node:assert/strict";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import {
  BUCKET,
  PRIVATE_MARKER,
  checkLibraryV1,
  checkLibraryV2,
  checkRustV1,
  checkRustV2,
  checkVerifierV1,
} from "./interop/checks.mjs";
import { DELIVERY_TYPE, receiptIdOf } from "./interop/format.mjs";
import {
  NAMES,
  RUST_V1,
  RUST_V2,
  emit,
  issue,
  present,
  save,
} from "./interop-testing.mjs";

/** @import { Draft, Files, Shape } from "./interop-testing.mjs" */

const CONTEXT = "Contexto sintético interop";
const MESSAGE = "Mensaje sintético interop";

/**
 * La promesa falla en una aserción con ese par «obtenido, esperado».
 * @param {Promise<unknown>} promise
 * @param {unknown} actual
 * @param {unknown} expected
 */
const fails = (promise, actual, expected) =>
  assert.rejects(promise, (error) => {
    assert.ok(error instanceof assert.AssertionError, String(error));
    assert.deepEqual([error.actual, error.expected], [actual, expected]);
    return true;
  });

/**
 * Emite y devuelve, con los archivos, lo que se firmó.
 * @param {Shape} shape
 * @param {(draft: Draft) => void | Promise<void>} [alter]
 * @returns {Promise<{ files: Files, draft: Draft }>}
 */
async function emitted(shape, alter = () => {}) {
  /** @type {Draft[]} */
  const kept = [];
  const files = await emit(shape, async (draft) => {
    await alter(draft);
    kept.push(draft);
  });
  const [draft] = kept;
  assert.ok(draft);
  return { files, draft };
}

/**
 * @param {Files} files
 * @param {"v1" | "v2"} names
 * @param {(directory: string) => Promise<void>} check
 */
async function saved(files, names, check) {
  const directory = await mkdtemp(join(tmpdir(), "sealedlines-checks-test-"));
  try {
    await save(directory, NAMES[names], files);
    await check(directory);
  } finally {
    await rm(directory, { recursive: true });
  }
}

/**
 * @param {Shape} shape
 * @param {number} changed
 * @param {string} text
 * @returns {Shape}
 */
const withText = (shape, changed, text) => ({
  ...shape,
  textOf: (slot) => (slot === changed ? text : shape.textOf(slot)),
});

test("los valores del ensayo son los de los generadores de Rust", () => {
  assert.equal(PRIVATE_MARKER, "PRIVADO_INTEROP_01");
  assert.equal(BUCKET, 16);
});

test("el verificador propio debe ver la primera línea privada y el texto de las otras dos", async () => {
  assert.equal(await checkVerifierV1(await emit(RUST_V1)), undefined);
  await fails(
    checkVerifierV1(await emit(withText(RUST_V1, 2, "Otro contexto"))),
    [null, "Otro contexto", MESSAGE],
    [null, CONTEXT, MESSAGE],
  );
  // La ampliación revela la primera línea en vez de la segunda.
  await fails(
    checkVerifierV1(await emit({ ...RUST_V1, grantSlot: 1 })),
    [PRIVATE_MARKER, null, MESSAGE],
    [null, CONTEXT, MESSAGE],
  );
});

test("la biblioteca exige el tipo de las entregas y las posiciones que declaran", async () => {
  assert.equal(await checkLibraryV1(await emit(RUST_V1)), undefined);
  /** @param {(draft: Draft) => void} alter */
  const altered = async (alter) => checkLibraryV1(await emit(RUST_V1, alter));
  await fails(
    altered((draft) => {
      draft.deliveryType = "otro+jwt";
    }),
    "otro+jwt",
    DELIVERY_TYPE,
  );
  // Las mismas líneas a la vista, reveladas en el otro orden: el verificador propio no lo nota.
  const swapped = await emit({ ...RUST_V1, initialSlot: 2, grantSlot: 3 });
  assert.equal(await checkVerifierV1(swapped), undefined);
  await fails(checkLibraryV1(swapped), [2], [3]);
  await fails(
    altered((draft) => {
      draft.grant.slots = [2, 3];
    }),
    [2, 3],
    [2],
  );
  await assert.rejects(
    altered((draft) => {
      delete draft.grant.slots;
    }),
    { message: "La entrega firmada no tiene su forma" },
  );
});

test("la biblioteca exige que la ampliación responda a la petición sobre el mismo recibo", async () => {
  const other = await emitted(RUST_V1, (draft) => {
    draft.grant.requestId = "otra-peticion";
  });
  await fails(
    checkLibraryV1(other.files),
    "otra-peticion",
    other.draft.request.requestId,
  );
  const foreign = await emitted(RUST_V1, (draft) => {
    draft.grant.receiptId = "otro-recibo";
  });
  await fails(
    checkLibraryV1(foreign.files),
    "otro-recibo",
    foreign.draft.request.receiptId,
  );
  // La ampliación presenta otro recibo del mismo emisor, con los mismos mensajes.
  /** @type {string[]} */
  const receipts = [];
  const mixed = await emitted(RUST_V1, async (draft) => {
    const receipt = await issue(draft.signer, RUST_V1);
    receipts.push(receipt);
    draft.grant.presentation = await present(draft.signer, receipt, [2]);
  });
  await fails(
    checkLibraryV1(mixed.files),
    mixed.draft.receipt.split("~")[0],
    receipts[0]?.split("~")[0],
  );
  const renamed = await emitted(RUST_V1, (draft) => {
    draft.initial.receiptId = "otro-recibo";
  });
  await fails(
    checkLibraryV1(renamed.files),
    receiptIdOf(renamed.draft.receipt),
    "otro-recibo",
  );
});

test("la biblioteca exige el tipo del recibo, el texto de cada posición y nada más a la vista", async () => {
  await assert.rejects(
    checkLibraryV1(await emit({ ...RUST_V1, receiptType: "otro+sd-jwt" })),
    (error) => !(error instanceof assert.AssertionError),
  );
  await fails(
    checkLibraryV1(await emit(withText(RUST_V1, 3, "Otro mensaje"))),
    "Otro mensaje",
    MESSAGE,
  );
  await fails(
    checkLibraryV1(await emit(withText(RUST_V1, 2, "Otro contexto"))),
    "Otro contexto",
    CONTEXT,
  );
  // La entrega inicial revela también la primera posición, con un texto cualquiera.
  const open = await emit(withText(RUST_V1, 1, "Ficticio"), async (draft) => {
    draft.initial.presentation = await present(
      draft.signer,
      draft.receipt,
      [3, 1],
    );
  });
  await fails(
    checkLibraryV1(open),
    { m001: { alias: "A", text: "Ficticio" } },
    {},
  );
  // El marcador privado, fuera de las posiciones: en una reclamación de más del recibo.
  await fails(
    checkLibraryV1(
      await emit({ ...RUST_V1, claims: { nota: `x${PRIVATE_MARKER}x` } }),
    ),
    false,
    true,
  );
  // Sin clave en la entrega inicial no hay con qué leer.
  await assert.rejects(
    checkLibraryV1(
      await emit(RUST_V1, (draft) => {
        Reflect.deleteProperty(draft.signer, "jwk");
      }),
    ),
    { message: "La entrega inicial debe llevar la clave del emisor" },
  );
});

test("la emisión v1 se lee de sus tres archivos, con el verificador propio y con la biblioteca", async () => {
  await saved(await emit(RUST_V1), "v1", async (directory) => {
    assert.equal(await checkRustV1(directory), undefined);
    await assert.rejects(checkRustV1(join(directory, "ausente")), {
      code: "ENOENT",
    });
  });
  // Solo lo nota la biblioteca: las líneas son las mismas, reveladas en el otro orden.
  const swapped = await emit({ ...RUST_V1, initialSlot: 2, grantSlot: 3 });
  await saved(swapped, "v1", (directory) =>
    fails(checkRustV1(directory), [2], [3]),
  );
  // Solo lo nota el verificador propio: la petición pide una posición y la ampliación da otra.
  const mismatched = await emit(RUST_V1, (draft) => {
    draft.request.slot = 1;
  });
  assert.equal(await checkLibraryV1(mismatched), undefined);
  await saved(mismatched, "v1", (directory) =>
    assert.rejects(checkRustV1(directory), { code: "E_REQUEST_MISMATCH" }),
  );
});

test("la emisión v2 debe ser lo que su generador declara en esperado.json", async () => {
  const { files, draft } = await emitted(RUST_V2);
  await saved(files, "v2", async (directory) => {
    const { initial, expected } = await checkRustV2(directory);
    assert.deepEqual(initial, files.initial);
    assert.deepEqual(expected, draft.expected);
  });
  /**
   * @param {Shape} shape
   * @param {(expected: Record<string, unknown>) => void} declare
   * @param {[unknown, unknown]} pair
   */
  const declared = async (shape, declare, [actual, expected]) =>
    saved(
      await emit(shape, (altered) => declare(altered.expected)),
      "v2",
      (directory) => fails(checkRustV2(directory), actual, expected),
    );
  await declared(RUST_V1, () => {}, [1, 2]);
  const renamed = await emitted(RUST_V2, ({ expected }) => {
    expected.receiptId = "otro-recibo";
  });
  await saved(renamed.files, "v2", (directory) =>
    fails(
      checkRustV2(directory),
      receiptIdOf(renamed.draft.receipt),
      "otro-recibo",
    ),
  );
  await declared(
    RUST_V2,
    (expected) => {
      expected.positions = 15;
    },
    [16, 15],
  );
  await declared(
    RUST_V2,
    (expected) => {
      expected.afterGrantVisible = [7];
    },
    [[6, 7], [7]],
  );
  await declared(
    RUST_V2,
    (expected) => {
      expected.firstVisible = [6];
    },
    [[7], [6]],
  );
  // El marcador privado, a la vista en la línea que revela la ampliación.
  await declared(withText(RUST_V2, 6, `x${PRIVATE_MARKER}x`), () => {}, [
    false,
    true,
  ]);
  const shapeless = await emit(RUST_V2, ({ expected }) => {
    delete expected.positions;
  });
  await saved(shapeless, "v2", (directory) =>
    assert.rejects(checkRustV2(directory), {
      message: "El archivo de lo esperado no tiene la forma esperada",
    }),
  );
});

/**
 * Un cubo de 16 con un solo mensaje, que es el que se revela.
 * @param {number} slot
 * @returns {Shape}
 */
const lone = (slot) => ({
  ...RUST_V2,
  textOf: (other) => (other === slot ? "Ficticio" : null),
  initialSlot: slot,
});

test("la biblioteca debe ver un cubo de 16 del formato 2 con una sola posición revelada", async () => {
  const { initial } = await emit(RUST_V2);
  assert.equal(await checkLibraryV2(initial, { firstVisible: [7] }), undefined);
  await fails(checkLibraryV2(initial, { firstVisible: [6] }), 0, 1);
  await fails(checkLibraryV2(initial, { firstVisible: [8, 7] }), 1, 0);
  for (const slot of [1, 16]) {
    const edge = await emit(lone(slot));
    assert.equal(
      await checkLibraryV2(edge.initial, { firstVisible: [slot] }),
      undefined,
    );
    await fails(checkLibraryV2(edge.initial, { firstVisible: [] }), 1, 0);
  }
  const signedAsV1 = await emit(RUST_V2, (draft) => {
    draft.initial.v = 1;
  });
  await fails(checkLibraryV2(signedAsV1.initial, { firstVisible: [7] }), 1, 2);
  const receiptV1 = await emit({ ...RUST_V2, version: 1 }, (draft) => {
    draft.initial.v = 2;
  });
  await fails(checkLibraryV2(receiptV1.initial, { firstVisible: [7] }), 1, 2);
  const wide = await emit({ ...RUST_V2, positions: 32 });
  await fails(checkLibraryV2(wide.initial, { firstVisible: [7] }), 32, 16);
});
