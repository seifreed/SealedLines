// Ayudas de las pruebas de `scripts/`; ningún script las importa.
import assert from "node:assert/strict";
import { chmod, mkdir, writeFile } from "node:fs/promises";
import { delimiter, join } from "node:path";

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

/**
 * Si las pruebas pueden sustituir órdenes por guiones de `sh` puestos delante en PATH y enviar
 * señales a un guion. En Windows no: allí un ejecutable necesita extensión y no hay señales.
 */
export const POSIX = process.platform !== "win32";

/**
 * Órdenes sustitutas: un guion de `sh` por orden, en `directory`, para que un guion del
 * repositorio las encuentre antes que las reales y la prueba vea qué lanza sin lanzarlo.
 * @param {string} directory Carpeta de la prueba donde se escriben.
 * @param {Record<string, string>} commands Cuerpo del guion de cada orden, por nombre.
 * @returns {Promise<string>} PATH con esa carpeta delante del heredado.
 */
export async function fakeCommands(directory, commands) {
  await mkdir(directory, { recursive: true });
  for (const [name, body] of Object.entries(commands)) {
    const file = join(directory, name);
    await writeFile(file, `#!/bin/sh\n${body}\n`);
    await chmod(file, 0o755);
  }
  return `${directory}${delimiter}${process.env.PATH ?? ""}`;
}
