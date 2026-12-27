// Clippy lee un solo `clippy.toml` por crate: los de las capas internas repiten los umbrales
// de la raíz y añaden lo que esa capa no puede tocar. Si la copia diverge, un umbral dejaría
// de aplicarse en silencio.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { test } from "node:test";

const ROOT = new URL("../../", import.meta.url);
const INNER = ["protocol", "app", "desktop"];
// Ninguna de las tres toca el sistema por ningún camino: tampoco por los métodos de `Path`
// que consultan el disco, ni por los que leen el reloj a partir de un instante recibido, ni
// esperando, ni por los tipos que abren el disco o la red. El escritorio lleva rutas de un
// diálogo a un puerto sin mirarlas, así que no se le exime de nada de esto. Lo único que se
// le permite y a las otras dos no es el azar de sus identificadores (`uuid`, que declara):
// por eso `uuid::Uuid::new_v4` solo se exige prohibido en el dominio.
const WITHOUT_SYSTEM = INNER;
const PATH_ON_DISK = [
  "exists",
  "try_exists",
  "is_file",
  "is_dir",
  "is_symlink",
  "metadata",
  "symlink_metadata",
  "canonicalize",
  "read_dir",
  "read_link",
];

/**
 * @param {string} path Ruta relativa a la raíz del repositorio.
 * @returns {Promise<string[]>} Líneas de configuración, sin comentarios ni huecos.
 */
async function settings(path) {
  const text = await readFile(new URL(path, ROOT), "utf8");
  return text
    .split("\n")
    .filter((line) => line.trim() !== "" && !line.startsWith("#"));
}

for (const crate of INNER) {
  test(`clippy.toml de ${crate} repite los umbrales de la raíz`, async () => {
    const root = await settings("clippy.toml");
    const own = await settings(`crates/${crate}/clippy.toml`);
    assert.deepEqual(own.slice(0, root.length), root);
  });

  test(`clippy.toml de ${crate} prohíbe reloj, disco, entorno y estado por hilo`, async () => {
    const own = (await settings(`crates/${crate}/clippy.toml`)).join("\n");
    for (const path of [
      "std::time::Instant::now",
      "std::time::SystemTime::now",
      "std::fs::read",
      "std::env::var",
      "std::process::Command::new",
      "std::net::TcpStream::connect",
      "std::thread_local",
    ]) {
      assert.ok(own.includes(`path = "${path}"`), path);
    }
  });

  test(`${crate} niega las listas prohibidas en su código de producción`, async () => {
    const lib = await readFile(
      new URL(`crates/${crate}/src/lib.rs`, ROOT),
      "utf8",
    );
    for (const lint of [
      "clippy::disallowed_methods",
      "clippy::disallowed_types",
      "clippy::disallowed_macros",
    ]) {
      assert.ok(lib.includes(lint), lint);
    }
  });
}

for (const crate of WITHOUT_SYSTEM) {
  test(`clippy.toml de ${crate} prohíbe consultar el disco por Path, leer el reloj transcurrido y esperar`, async () => {
    const own = (await settings(`crates/${crate}/clippy.toml`)).join("\n");
    for (const path of [
      ...PATH_ON_DISK.map((method) => `std::path::Path::${method}`),
      "std::fs::exists",
      "std::fs::canonicalize",
      "std::fs::hard_link",
      "std::time::Instant::elapsed",
      "std::time::SystemTime::elapsed",
      "std::thread::sleep",
    ]) {
      assert.ok(own.includes(`path = "${path}"`), path);
    }
  });
}

for (const crate of WITHOUT_SYSTEM) {
  // Prohibir `File::open` y `OpenOptions::new` deja pasar `File::options()`,
  // y prohibir `TcpStream::connect` deja pasar `connect_timeout`: lo que se
  // prohíbe es el tipo, se construya como se construya.
  test(`clippy.toml de ${crate} prohíbe los tipos que abren el disco o la red, no solo sus constructores`, async () => {
    const lines = await settings(`crates/${crate}/clippy.toml`);
    const start = lines.indexOf("disallowed-types = [");
    assert.notEqual(start, -1, "disallowed-types");
    const types = lines.slice(start, lines.indexOf("]", start)).join("\n");
    for (const path of [
      "std::fs::File",
      "std::fs::OpenOptions",
      "std::fs::DirBuilder",
      "std::net::TcpStream",
      "std::net::TcpListener",
      "std::net::UdpSocket",
    ]) {
      assert.ok(types.includes(`path = "${path}"`), path);
    }
  });
}

test("el dominio no puede abrir el azar del sistema", async () => {
  const own = (await settings("crates/protocol/clippy.toml")).join("\n");
  for (const path of [
    "uuid::Uuid::new_v4",
    "rand::rng",
    "rand::rngs::SysRng",
  ]) {
    assert.ok(own.includes(`path = "${path}"`), path);
  }
});
