// Árbol sintético mínimo que cumple todas las medidas. Solo lo usan las pruebas: cada una le
// introduce una infracción y comprueba qué medida la detecta.
import assert from "node:assert/strict";
import { measureAll } from "./index.mjs";
import { CLIPPY_LINTS } from "./lints.mjs";

/** @import { Inputs, Measure, Package } from "./types.mjs" */

/** @param {string} name */
const manifest = (name) =>
  `[package]\nname = "${name}"\n\n[lints]\nworkspace = true\n`;
/** @param {...string} lines */
const rust = (...lines) => `${lines.join("\n")}\n`;

const WORKSPACE = [
  "[workspace]",
  'members = ["crates/*", "src-tauri"]',
  "",
  "[workspace.lints.rust]",
  'unreachable_pub = "deny"',
  'missing_docs = "deny"',
  "",
  "[workspace.lints.clippy]",
  ...CLIPPY_LINTS.map((lint) => `${lint} = "deny"`),
  "",
].join("\n");

/** @type {Record<string, string>} */
const FILES = {
  "Cargo.toml": WORKSPACE,
  "clippy.toml": rust(
    "too-many-lines-threshold = 60",
    "too-many-arguments-threshold = 7",
    "cognitive-complexity-threshold = 25",
  ),
  "package.json": '{ "scripts": { "check": "sh scripts/check.sh" } }\n',
  "scripts/check.sh":
    "cargo clippy --workspace --all-targets --locked -- -D warnings\n",
  ".github/workflows/check.yml":
    "jobs:\n  native:\n    steps:\n      - run: sh scripts/check.sh\n",
  "crates/protocol/Cargo.toml": manifest("sealedlines-protocol"),
  "crates/protocol/src/lib.rs": rust(
    "#![forbid(unsafe_code)]",
    "mod entropy;",
    "mod format;",
    "mod limits;",
    "pub mod metrics;",
    "#[cfg(test)]",
    "mod tests;",
    "pub struct Receipt;",
  ),
  "crates/protocol/src/entropy.rs": rust(
    "pub(crate) fn id() -> u64 { rand::random() }",
  ),
  "crates/protocol/src/format.rs": rust(
    'pub(crate) const RECEIPT_TYPE: &str = "sealedlines+sd-jwt";',
  ),
  "crates/protocol/src/limits.rs": rust(
    "pub(crate) const INPUT_LIMIT: usize = 10 * 1024 * 1024;",
  ),
  "crates/protocol/src/metrics.rs": rust(
    "pub fn start() -> Instant { Instant::now() }",
  ),
  "crates/protocol/src/tests.rs": rust("#[test]", "fn works() {}"),
  "crates/app/Cargo.toml": manifest("sealedlines-app"),
  "crates/app/src/lib.rs": rust(
    "#![forbid(unsafe_code)]",
    "use sealedlines_protocol::Receipt;",
    "pub enum Failure { Rejected }",
    "pub fn issue(receipt: &Receipt) -> Result<(), Failure> { Ok(()) }",
  ),
  "crates/store/Cargo.toml": manifest("sealedlines-store"),
  "crates/store/src/lib.rs": rust(
    "mod files;",
    "mod privacy;",
    "mod vault;",
    "pub use files::DiskFiles;",
    "pub struct SystemClock;",
    "pub struct VaultGate;",
    '#[cfg(feature = "testing")]',
    "pub mod test_support;",
  ),
  "crates/store/src/files.rs": rust(
    "pub struct DiskFiles;",
    "// SAFETY: descriptor propio.",
    "fn sync() { unsafe { fsync(0) }; }",
  ),
  "crates/store/src/vault/mod.rs": rust("mod open;"),
  "crates/store/src/vault/open.rs": rust("fn open() { unsafe { flock(0) }; }"),
  "crates/store/src/privacy/mod.rs": rust("#[cfg(windows)]", "mod windows;"),
  "crates/store/src/privacy/windows.rs": rust(
    "fn acl() { unsafe { SetSecurityInfo() }; }",
  ),
  "crates/store/src/test_support.rs": rust("pub fn bench() {}"),
  "crates/desktop/Cargo.toml": manifest("sealedlines-desktop"),
  "crates/desktop/src/lib.rs": rust(
    "#![forbid(unsafe_code)]",
    "mod action;",
    "mod ids;",
    "pub mod view;",
    "pub fn dispatch() -> view::Screen {",
    "    sealedlines_protocol::metrics::start();",
    "    sealedlines_app::issue(&receipt);",
    "}",
  ),
  "crates/desktop/src/action.rs": rust(
    "pub enum Action { Lock {}, Open(String) }",
    "impl Action {",
    "    pub(crate) fn name(&self) -> &'static str {",
    "        match self {",
    '            Self::Lock {} => "lock",',
    '            Self::Open(_) => "open",',
    "        }",
    "    }",
    "}",
  ),
  "crates/desktop/src/ids.rs": rust(
    "pub(crate) fn fresh() -> String { Uuid::new_v4().to_string() }",
  ),
  "crates/desktop/src/view/mod.rs": rust(
    "pub enum Screen {",
    "    Locked {},",
    "    CaseList {},",
    "}",
  ),
  "crates/desktop/tests/ipc_golden.rs": rust(
    '// {"type":"lock"} {"type":"open"}',
  ),
  "crates/desktop/tests/ipc_golden_views.rs": rust(
    '// {"type":"locked"} {"type":"case_list"}',
  ),
  "src-tauri/Cargo.toml": manifest("sealedlines"),
  "src-tauri/src/main.rs": rust(
    "mod ipc;",
    "fn main() { sealedlines_desktop::dispatch(); }",
  ),
  "src-tauri/src/ipc.rs": rust(
    "use sealedlines_store::{DiskFiles, SystemClock, VaultGate};",
  ),
};

/**
 * @param {string} name
 * @param {string[]} dependencies
 * @returns {Package}
 */
const crate = (name, dependencies) => ({
  name,
  dependencies: dependencies.map((dependency) => ({
    name: dependency,
    kind: null,
    features: [],
  })),
});

/** @returns {Package[]} Los crates del proyecto con las flechas admitidas. */
export const packages = () => [
  crate("sealedlines-protocol", ["serde"]),
  crate("sealedlines-diagnostics", ["tracing"]),
  crate("sealedlines-app", ["sealedlines-protocol"]),
  crate("sealedlines-store", [
    "sealedlines-app",
    "sealedlines-protocol",
    "rusqlite",
  ]),
  crate("sealedlines-desktop", ["sealedlines-app", "sealedlines-protocol"]),
  crate("sealedlines-mobile", ["sealedlines-protocol"]),
  crate("sealedlines", [
    "sealedlines-desktop",
    "sealedlines-store",
    "sealedlines-diagnostics",
  ]),
];

/**
 * @param {string} announced Lo que sigue a `Running`.
 * @param {number} passed
 * @returns {string[]}
 */
export const target = (announced, passed) => [
  `     Running ${announced}`,
  "",
  `running ${passed} tests`,
  `test result: ok. ${passed} passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s`,
  "",
];

export const TEST_LOG = [
  "   Compiling sealedlines-protocol v0.1.0",
  ...target(
    "unittests src/lib.rs (target/debug/deps/sealedlines_protocol-0a1b2c3d4e5f6071)",
    3,
  ),
  ...target(
    "unittests src/lib.rs (target/debug/deps/sealedlines_store-0a1b2c3d4e5f6071)",
    2,
  ),
  ...target(
    "tests/ipc_golden.rs (target/debug/deps/ipc_golden-0a1b2c3d4e5f6071)",
    4,
  ),
  ...target(
    "tests/ipc_golden_views.rs (target/debug/deps/ipc_golden_views-0a1b2c3d4e5f6071)",
    2,
  ),
  "   Doc-tests sealedlines_protocol",
  "test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s",
  "",
].join("\n");

const HASH = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

/**
 * Entradas que cumplen todas las medidas, con los archivos indicados añadidos, sustituidos o
 * (con `null`) retirados.
 * @param {Record<string, string | null>} [changes]
 * @returns {Inputs}
 */
export function inputs(changes = {}) {
  const tree = new Map(Object.entries(FILES));
  for (const [file, text] of Object.entries(changes)) {
    if (text === null) tree.delete(file);
    else tree.set(file, text);
  }
  return {
    tree,
    packages: packages(),
    clippy: {
      failed: false,
      output: '{"reason":"build-finished","success":true}\n',
    },
    tests: { failed: false, log: TEST_LOG },
    contracts: {
      manifest: `${HASH}  schemas/receipt.schema.json\n`,
      actual: new Map([["schemas/receipt.schema.json", HASH]]),
    },
  };
}

/**
 * @param {string} file
 * @returns {string} Contenido de un archivo del árbol que cumple.
 */
export function original(file) {
  const text = FILES[file];
  assert.ok(text !== undefined, `El árbol de ejemplo no tiene ${file}`);
  return text;
}

/**
 * @param {Inputs} given
 * @returns {Measure[]} Medidas con algún incumplimiento.
 */
export const failures = (given) =>
  measureAll(given).measures.filter((entry) => entry.findings.length > 0);

/**
 * Exige que unas entradas incumplan exactamente una medida y devuelve sus hallazgos.
 * @param {Inputs} given
 * @param {string} name Nombre de la medida esperada.
 * @returns {string[]}
 */
export function onlyFailure(given, name) {
  const failed = failures(given);
  assert.deepEqual(
    failed.map((entry) => entry.name),
    [name],
    JSON.stringify(failed, null, 2),
  );
  return failed.flatMap((entry) => entry.findings);
}

/**
 * @param {Inputs} given
 * @param {string} name Nombre de una medida.
 * @returns {string[]} Sus hallazgos, aunque otras medidas incumplan también.
 */
export function findingsOf(given, name) {
  const found = measureAll(given).measures.find((entry) => entry.name === name);
  assert.ok(found, `No existe la medida «${name}»`);
  return found.findings;
}

/**
 * Entradas con unas líneas añadidas al final de un archivo del árbol que cumple.
 * @param {string} file
 * @param {...string} lines
 * @returns {Inputs}
 */
export const withLines = (file, ...lines) =>
  inputs({ [file]: `${original(file)}${lines.join("\n")}\n` });

/**
 * Entradas con un texto sustituido en un archivo del árbol que cumple.
 * @param {string} file
 * @param {string} from Texto que debe estar presente.
 * @param {string} to
 * @returns {Inputs}
 */
export function withChange(file, from, to) {
  const text = original(file);
  assert.ok(text.includes(from), `${file} no contiene «${from}»`);
  return inputs({ [file]: text.replace(from, to) });
}
