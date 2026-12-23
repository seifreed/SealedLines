// Cada medida sobre el código detecta su infracción, y solo ella, en un árbol sintético:
// una línea añadida a un archivo que cumple.
import assert from "node:assert/strict";
import { test } from "node:test";
import { failures, onlyFailure, withLines } from "./fixture.mjs";

const APP = "crates/app/src/lib.rs";
const DOMAIN = "crates/protocol/src/lib.rs";
const STORE = "crates/store/src/lib.rs";
const DESKTOP = "crates/desktop/src/lib.rs";

/**
 * Una línea añadida a un archivo que hace incumplir exactamente una medida.
 * @type {[string, string, string][]}
 */
const LINES = [
  [
    "Importaciones entre capas fuera de la regla",
    APP,
    "use sealedlines_desktop::dispatch;",
  ],
  [
    "Llamadas directas a puertos desde la presentación",
    DESKTOP,
    "adapters.gate.unlock(phrase);",
  ],
  [
    "Llamadas directas a puertos desde la presentación",
    DESKTOP,
    "let cases = store.list_cases();",
  ],
  [
    "Reglas de negocio en el adaptador de almacén",
    STORE,
    "if confirmed { wipe(); }",
  ],
  [
    "Lectura manual del formato fuera del dominio",
    APP,
    "let raw: serde_json::Value = body;",
  ],
  [
    "Lectura manual del formato fuera del dominio",
    STORE,
    'let slot = &document["slot"];',
  ],
  [
    "std::fs en dominio, aplicación y presentación",
    APP,
    "let bytes = fs::read(path);",
  ],
  [
    "SystemTime en dominio, aplicación y presentación",
    DESKTOP,
    "let now = SystemTime::now();",
  ],
  [
    "thread_local! en dominio, aplicación y presentación",
    DOMAIN,
    "thread_local! { static X: u8 = 0; }",
  ],
  ["Instant::now fuera de metrics.rs", APP, "let started = Instant::now();"],
  [
    "std::env, std::process o std::net en las capas internas",
    DESKTOP,
    'let home = std::env::var("HOME");',
  ],
  [
    "Crates de tiempo (time, chrono) en las capas internas",
    DOMAIN,
    "let now = time::OffsetDateTime::now_utc();",
  ],
  [
    "Azar en el dominio fuera de entropy.rs",
    DOMAIN,
    "let key = SigningKey::random(&mut OsRng);",
  ],
  ["Azar en la aplicación", APP, "let id: u64 = rand::random();"],
  [
    "Azar en la presentación fuera de ids.rs",
    DESKTOP,
    "let id = Uuid::new_v4();",
  ],
  ["Módulos de prueba en línea (mod tests {)", APP, "mod tests {"],
  ["#[test] en archivos de producción", APP, "#[test]"],
  [
    "cfg(test) de producción que no declara un módulo",
    APP,
    "#[cfg(test)]\nfn helper() {}",
  ],
  ["#[allow(…)] en el código", APP, "#[allow(dead_code)]"],
  [
    "#[allow(…)] en el código",
    STORE,
    "#![cfg_attr(test, allow(clippy::panic))]",
  ],
  [
    "#[expect(…)] sin razón o de otro lint",
    APP,
    "#[expect(clippy::expect_used)]",
  ],
  [
    "#[expect(…)] sin razón o de otro lint",
    APP,
    '#[expect(\n    clippy::panic,\n    reason = "x"\n)]',
  ],
  [
    "Archivos con unsafe fuera de los adaptadores admitidos",
    STORE,
    "unsafe impl Send for VaultGate {}",
  ],
  [
    "Tamaños calculados fuera de una constante con nombre",
    STORE,
    "let block = vec![0_u8; 64 * 1024];",
  ],
  ["Result<_, ()>", APP, "fn parse() -> Result<u8, ()> {"],
  ["Errores tupla", APP, "fn parse() -> Result<u8, (u8, bool)> {"],
  [
    "Errores sin tipo (&str, String o Box<dyn Error>)",
    STORE,
    "fn parse() -> Result<u8, String> {",
  ],
  [
    "Errores sin tipo (&str, String o Box<dyn Error>)",
    APP,
    "fn parse() -> Result<u8, Box<dyn Error>> {",
  ],
  ["Variantes de error que solo llevan un texto", APP, "    Other(String),"],
  [
    "Usos en src-tauri de sealedlines_store que no son adaptadores",
    "src-tauri/src/ipc.rs",
    "use sealedlines_store::vault::Vault;",
  ],
  [
    "Elementos pub que ninguna otra capa usa en producción",
    APP,
    "pub fn lonely() {}",
  ],
  [
    "Elementos pub que ninguna otra capa usa en producción",
    DOMAIN,
    "pub struct Unused;",
  ],
];

for (const [name, file, line] of LINES) {
  test(`${name}: detecta «${line.split("\n").at(-1)}» en ${file}`, () => {
    const findings = onlyFailure(withLines(file, line), name);
    assert.equal(findings.length, 1);
    assert.ok(findings[0]?.startsWith(file), findings[0]);
  });
}

/**
 * Líneas que se parecen a una infracción y no lo son.
 * @type {[string, string][]}
 */
const ALLOWED = [
  [APP, "// En un comentario: sealedlines_desktop no es una importación."],
  [
    "crates/protocol/src/metrics.rs",
    "pub(crate) fn again() -> Instant { Instant::now() }",
  ],
  [
    "crates/protocol/src/entropy.rs",
    "pub(crate) fn key() -> Key { Key::random(&mut OsRng) }",
  ],
  [
    "crates/desktop/src/ids.rs",
    "pub(crate) fn other() -> Uuid { Uuid::new_v4() }",
  ],
  ["crates/store/src/files.rs", "const WIPE_BLOCK_BYTES: usize = 64 * 1024;"],
  [STORE, "fn read() -> std::io::Result<Vec<u8>> { std::fs::read(path) }"],
  [APP, '#[cfg(feature = "testing")]\npub fn only_for_tests() {}'],
  [
    APP,
    '#[expect(\n    clippy::expect_used,\n    reason = "constante del binario"\n)]',
  ],
];

for (const [file, line] of ALLOWED) {
  test(`no es una infracción: «${line.split("\n").at(-1)}» en ${file}`, () => {
    assert.deepEqual(failures(withLines(file, line)), []);
  });
}
