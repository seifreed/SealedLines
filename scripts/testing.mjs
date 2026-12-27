// Ayudas de las pruebas de `scripts/`; ningún script las importa.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
  chmod,
  copyFile,
  mkdir,
  readFile,
  readdir,
  writeFile,
} from "node:fs/promises";
import { delimiter, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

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

const ROOT = fileURLToPath(new URL("..", import.meta.url));
/** Lo que leen los guiones de shell al arrancar: versiones fijadas y el valor de los trabajos de Cargo. */
const READ_BY_SCRIPTS = [
  ".node-version",
  "rust-toolchain.toml",
  "mobile/android/gradle.properties",
  "scripts/tools.properties",
  "scripts/cargo-jobs.mjs",
  "scripts/lib/cargo-jobs.mjs",
];

/**
 * Repositorio sintético para lanzar un guion de shell sin tocar el real: los `.sh` de
 * `scripts/` tal como están, los archivos de versiones que leen y lo que la prueba añada o
 * sustituya.
 * @param {string} root Carpeta nueva de la prueba.
 * @param {Record<string, string>} [files] Contenido por ruta, desde la raíz; un `.sh` se deja ejecutable.
 * @returns {Promise<string>} La misma raíz, con barras de POSIX (los guiones usan `dirname`).
 */
export async function stagedRepository(root, files = {}) {
  await mkdir(join(root, "scripts"), { recursive: true });
  const scripts = (await readdir(join(ROOT, "scripts"))).filter((name) =>
    name.endsWith(".sh"),
  );
  for (const file of [
    ...scripts.map((name) => `scripts/${name}`),
    ...READ_BY_SCRIPTS,
  ]) {
    await mkdir(dirname(join(root, file)), { recursive: true });
    await copyFile(join(ROOT, file), join(root, file));
  }
  for (const [file, content] of Object.entries(files)) {
    await mkdir(dirname(join(root, file)), { recursive: true });
    await writeFile(join(root, file), content);
    if (file.endsWith(".sh") || file.endsWith("gradlew"))
      await chmod(join(root, file), 0o755);
  }
  return root.replaceAll("\\", "/");
}

/**
 * Cuerpo de una orden sustituta que anota en `$FAKE_LOG` cómo la llaman («nombre argumentos»)
 * y termina con `$FAKE_STATUS` (1 si no se dice) cuando esa línea es la de `$FAKE_FAILS`.
 * @param {string} name Nombre con el que se anota.
 * @param {string} [then] Órdenes de shell que siguen si no falla.
 * @returns {string}
 */
export const recorded = (name, then = "") =>
  [
    `printf '%s\\n' "${name} $*" >>"$FAKE_LOG"`,
    `[ "${name} $*" != "\${FAKE_FAILS:-}" ] || exit "\${FAKE_STATUS:-1}"`,
    then,
  ].join("\n");

/**
 * Líneas no vacías de un archivo de anotaciones; ninguna si no existe.
 * @param {string} file
 * @returns {Promise<string[]>}
 */
export async function logged(file) {
  const text = await readFile(file, "utf8").catch(() => "");
  return text.split("\n").filter(Boolean);
}

/**
 * PATH con solo las órdenes sustitutas y las reales que se nombren: sirve para probar qué hace
 * un guion cuando una herramienta falta, la tenga instalada o no el equipo que lanza la prueba.
 * @param {string} directory Carpeta de la prueba donde se escriben.
 * @param {Record<string, string>} commands Cuerpo del guion de cada orden sustituta.
 * @param {string[]} real Órdenes del sistema (`sh`, `sed`…) que el guion necesita de verdad.
 * @returns {Promise<string>} PATH con esa carpeta y ninguna más.
 */
export async function isolatedCommands(directory, commands, real) {
  /** @type {Record<string, string>} */
  const wrappers = {};
  for (const name of real) {
    // En las carpetas del sistema, no en lo que el PATH de quien lanza ponga delante.
    const found = spawnSync(
      "sh",
      ["-c", `PATH=$(getconf PATH); command -v ${name}`],
      {
        encoding: "utf8",
      },
    ).stdout.trim();
    assert.ok(found.startsWith("/"), `Falta ${name} en este equipo`);
    wrappers[name] = `exec "${found}" "$@"`;
  }
  await fakeCommands(directory, { ...wrappers, ...commands });
  return directory;
}
