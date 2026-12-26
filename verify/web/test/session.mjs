// Estado de la página, sin página: qué comprobación está vigente, qué resultado corresponde
// pintar y si los mensajes revelados están a la vista.
import assert from "node:assert/strict";
import { test } from "node:test";
import { createSession } from "../session.mjs";

/** @import { Verdict } from "../session.mjs" */

/** @type {Verdict} */
const valid = {
  kind: "valid",
  result: {
    format: 1,
    receipt_id: "referencia",
    comparison: "pending",
    lines: [{ kind: "revealed", position: 1, alias: "A", text: "Hola" }],
  },
};

test("sesión: el veredicto de una entrada anterior se descarta", () => {
  /** @type {Verdict} */
  const rejected = { kind: "rejected", code: "E_JSON", file: 1 };
  const session = createSession();
  assert.deepEqual(session.outcome(), { kind: "idle" });

  const first = session.begin();
  assert.deepEqual(session.outcome(), { kind: "checking" });
  assert.equal(first(rejected), true);
  assert.deepEqual(session.outcome(), rejected);
  session.invalidate();
  assert.deepEqual(session.outcome(), { kind: "idle" });

  // La entrada cambia durante la comprobación: su veredicto llega tarde y no cuenta.
  const stale = session.begin();
  session.invalidate();
  assert.equal(stale(rejected), false);
  assert.deepEqual(session.outcome(), { kind: "idle" });

  // Dos comprobaciones cruzadas: solo cuenta la última pedida, termine cuando termine.
  const older = session.begin();
  const newer = session.begin();
  assert.equal(older(rejected), false);
  assert.deepEqual(session.outcome(), { kind: "checking" });
  assert.equal(newer(rejected), true);
  assert.equal(older(rejected), false);
  assert.deepEqual(session.outcome(), rejected);
});

test("sesión: ver los mensajes se pide para cada resultado válido", () => {
  const session = createSession();
  // Sin un resultado válido no hay nada que mostrar.
  session.toggleText();
  assert.equal(session.textShown(), false);
  const rejecting = session.begin();
  session.toggleText();
  assert.equal(session.textShown(), false);
  rejecting({ kind: "rejected", code: "E_JSON", file: 1 });
  session.toggleText();
  assert.equal(session.textShown(), false);

  session.begin()(valid);
  assert.equal(session.textShown(), false);
  session.toggleText();
  assert.equal(session.textShown(), true);
  session.toggleText();
  assert.equal(session.textShown(), false);

  // Otra comprobación, su veredicto o un cambio de entrada los vuelven a ocultar.
  session.toggleText();
  const again = session.begin();
  assert.equal(session.textShown(), false);
  again(valid);
  session.toggleText();
  session.begin()(valid);
  assert.equal(session.textShown(), false);
  session.toggleText();
  session.invalidate();
  assert.equal(session.textShown(), false);
});

test("sesión: ocultar los mensajes conserva el resultado y no los muestra si no se veían", () => {
  const session = createSession();
  session.hideText();
  assert.equal(session.textShown(), false);
  session.begin()(valid);
  session.hideText();
  assert.equal(session.textShown(), false);
  session.toggleText();
  assert.equal(session.textShown(), true);
  session.hideText();
  assert.equal(session.textShown(), false);
  assert.deepEqual(session.outcome(), valid);
});

test("sesión: un veredicto de antes de un cambio de entrada no vale para la comprobación siguiente", () => {
  /** @type {Verdict} */
  const rejected = { kind: "rejected", code: "E_JSON", file: 1 };
  const session = createSession();
  const before = session.begin();
  session.invalidate();
  const after = session.begin();
  assert.equal(before(rejected), false);
  assert.deepEqual(session.outcome(), { kind: "checking" });
  assert.equal(after(valid), true);
  assert.deepEqual(session.outcome(), valid);
  // Entregado ya el suyo, el anterior sigue sin contar.
  assert.equal(before(rejected), false);
  assert.deepEqual(session.outcome(), valid);
});
