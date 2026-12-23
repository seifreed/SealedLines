// Ayudas de las pruebas de `scripts/`; ningún script las importa.
import assert from "node:assert/strict";

/**
 * Valor anidado en datos sin tipo (un documento generado, un informe leído): sigue claves e
 * índices y falla, nombrando el tramo, si el camino se corta antes de llegar.
 * @param {unknown} value Dato de partida.
 * @param {...(string | number)} path Claves e índices, en orden.
 * @returns {unknown} Lo que hay al final del camino; `undefined` si solo falta la última clave.
 */
export function at(value, ...path) {
  let current = value;
  for (const key of path) {
    assert.ok(
      typeof current === "object" && current !== null,
      `No se puede leer «${key}»: el camino se corta antes`,
    );
    /** @type {unknown} */
    const next = Reflect.get(current, key);
    current = next;
  }
  return current;
}

/**
 * Exige que un valor exista: sirve para el elemento de una lista o de un mapa que la prueba
 * acaba de construir.
 * @template T
 * @param {T | undefined} value
 * @returns {T}
 */
export function present(value) {
  assert.ok(value !== undefined, "Falta un valor que la prueba esperaba");
  return value;
}
