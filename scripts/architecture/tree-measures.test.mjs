// Medidas sobre el código cuya infracción no cabe en una línea añadida.
import assert from "node:assert/strict";
import { test } from "node:test";
import {
  failures,
  findingsOf,
  inputs,
  onlyFailure,
  original,
  withChange,
  withLines,
} from "./fixture.mjs";

const APP = "crates/app/src/lib.rs";
const DOMAIN = "crates/protocol/src/lib.rs";
const STORE = "crates/store/src/lib.rs";
const MAIN = "src-tauri/src/main.rs";

test("C2: un archivo sin declarar y una capa sin producción incumplen", () => {
  assert.deepEqual(
    onlyFailure(
      inputs({ "crates/app/src/suelto.rs": "" }),
      "Archivos Rust que ningún módulo declara",
    ),
    ["crates/app/src/suelto.rs"],
  );
  const empty = inputs({ [MAIN]: null, "src-tauri/src/ipc.rs": null });
  assert.deepEqual(
    findingsOf(empty, "Capas sin archivos de producción que medir"),
    ["src-tauri/src/: ningún archivo de producción"],
  );
});

test("C3: una exención sin su archivo deja de valer", () => {
  const given = inputs({
    "crates/protocol/src/entropy.rs": null,
    [DOMAIN]: original(DOMAIN).replace("mod entropy;\n", ""),
  });
  assert.deepEqual(
    onlyFailure(given, "Exenciones que no corresponden a un único archivo"),
    ["entropy.rs (pide azar): 0 archivos"],
  );
});

test("C4: el límite de líneas por archivo cuenta a partir de la 401", () => {
  const body = (/** @type {number} */ lines) => "// línea\n".repeat(lines);
  const name = "Archivos de producción de más de 400 líneas";
  assert.deepEqual(
    failures(
      inputs({ "crates/store/src/vault/mod.rs": `mod open;\n${body(399)}` }),
    ),
    [],
  );
  assert.deepEqual(
    onlyFailure(
      inputs({ "crates/store/src/vault/mod.rs": `mod open;\n${body(400)}` }),
      name,
    ),
    ["crates/store/src/vault/mod.rs (401)"],
  );
});

test("C5: el soporte de pruebas sin puerta se compila en producción y se detecta", () => {
  const given = inputs({
    [APP]:
      "#![forbid(unsafe_code)]\nuse sealedlines_protocol::Receipt;\nmod testing;\npub enum Failure { Rejected }\npub fn issue(receipt: &Receipt) -> Result<(), Failure> { Ok(()) }\n",
    "crates/app/src/testing.rs": "",
  });
  assert.deepEqual(
    onlyFailure(
      given,
      "Soporte de pruebas sin cfg(test) ni característica testing",
    ),
    ["crates/app/src/lib.rs:3: mod testing;"],
  );
});

test("C6: lints fuera de deny, umbrales subidos y crates que no heredan", () => {
  assert.deepEqual(
    onlyFailure(
      withChange("Cargo.toml", 'panic = "deny"', 'panic = "warn"'),
      "Lints del criterio que no están en deny",
    ),
    ["panic"],
  );
  // La línea existe, pero fuera de la tabla de lints: no cuenta.
  assert.deepEqual(
    onlyFailure(
      withChange(
        "Cargo.toml",
        '[workspace.lints.rust]\nunreachable_pub = "deny"',
        'unreachable_pub = "deny"\n[workspace.lints.rust]',
      ),
      "Lints del criterio que no están en deny",
    ),
    ["unreachable_pub"],
  );
  assert.deepEqual(
    onlyFailure(
      withChange("clippy.toml", "threshold = 60", "threshold = 600"),
      "Umbrales de Clippy distintos de los del criterio",
    ),
    ["too-many-lines-threshold = 60"],
  );
  assert.deepEqual(
    onlyFailure(
      withChange(
        "crates/app/Cargo.toml",
        "workspace = true",
        "workspace = false",
      ),
      "Crates que no heredan los lints del área de trabajo",
    ),
    ["crates/app/Cargo.toml"],
  );
});

test("C6: ninguna receta rebaja un lint; la medida no se cuenta a sí misma", () => {
  const name = "Lints rebajados en scripts o flujos";
  assert.deepEqual(
    onlyFailure(
      withLines("scripts/check.sh", "cargo clippy -- -A clippy::panic"),
      name,
    ),
    ["scripts/check.sh:2: cargo clippy -- -A clippy::panic"],
  );
  assert.equal(
    onlyFailure(
      withLines(
        ".github/workflows/check.yml",
        "      - run: cargo clippy -- --cap-lints warn",
      ),
      name,
    ).length,
    1,
  );
  assert.equal(
    onlyFailure(
      withLines(
        "package.json",
        '"lint:rust": "cargo clippy -- -W clippy::todo"',
      ),
      name,
    ).length,
    1,
  );
  assert.equal(
    onlyFailure(
      inputs({ ".cargo/config.toml": 'rustflags = ["--force-warn", "x"]\n' }),
      name,
    ).length,
    1,
  );
  assert.deepEqual(
    failures(
      inputs({
        "scripts/architecture/lints.mjs": "const RELAXED = /--cap-lints/;\n",
      }),
    ),
    [],
  );
});

test("C6: forbid(unsafe_code) y los adaptadores admitidos para unsafe", () => {
  assert.deepEqual(
    onlyFailure(
      withChange(APP, "#![forbid(unsafe_code)]\n", ""),
      "Crates sin #![forbid(unsafe_code)] (protocol, app, desktop)",
    ),
    ["crates/app"],
  );
  assert.deepEqual(
    onlyFailure(
      inputs({ "crates/store/src/vault/open.rs": "fn open() {}\n" }),
      "Adaptadores admitidos para unsafe que ya no lo usan",
    ),
    ["crates/store/src/vault/open.rs"],
  );
});

test("C7: sin ningún tipo JOSE en producción la medida no pasa en vacío", () => {
  assert.deepEqual(
    onlyFailure(
      inputs({ "crates/protocol/src/format.rs": "" }),
      "Tipos JOSE del formato escritos más de una vez",
    ),
    ["ningún tipo JOSE del formato en producción"],
  );
});

test("C9: la raíz de composición y los módulos públicos del almacén", () => {
  const named = withLines(MAIN, "use sealedlines_protocol::Receipt;");
  assert.equal(
    findingsOf(named, "Usos en src-tauri del dominio o la aplicación").length,
    1,
  );
  assert.equal(
    findingsOf(named, "Importaciones entre capas fuera de la regla").length,
    1,
  );
  assert.deepEqual(
    findingsOf(
      inputs({ "src-tauri/src/ipc.rs": "" }),
      "Archivos de src-tauri que componen adaptadores, distintos de uno",
    ),
    ["0 archivos: "],
  );
  assert.deepEqual(
    onlyFailure(
      withChange(STORE, "mod vault;", "pub mod vault;"),
      "Módulos pub del crate de adaptadores sin puerta de pruebas",
    ),
    ["crates/store/src/lib.rs:3: pub mod vault;"],
  );
});

test("C10: la dorada cubre cada acción y cada pantalla, y debe existir", () => {
  const name = "Acciones o pantallas que la dorada no cubre";
  assert.deepEqual(
    onlyFailure(
      withChange(
        "crates/desktop/src/action.rs",
        '            Self::Open(_) => "open",',
        '            Self::Open(_) => "open",\n            Self::Wipe {} => "wipe",',
      ),
      name,
    ),
    ["acción sin caso en la dorada: wipe"],
  );
  assert.deepEqual(
    onlyFailure(
      withChange(
        "crates/desktop/src/view/mod.rs",
        "    CaseList {},",
        "    CaseList {},\n    ScanCodes {},",
      ),
      name,
    ),
    ["pantalla sin caso en la dorada: scan_codes"],
  );
  assert.deepEqual(
    findingsOf(inputs({ "crates/desktop/tests/ipc_golden.rs": null }), name),
    ["falta crates/desktop/tests/ipc_golden.rs"],
  );
  assert.deepEqual(
    findingsOf(
      inputs({ "crates/desktop/tests/ipc_golden_views.rs": null }),
      name,
    ),
    ["falta crates/desktop/tests/ipc_golden_views.rs"],
  );
  assert.deepEqual(
    findingsOf(
      inputs({ "crates/desktop/src/action.rs": "pub enum Action {}\n" }),
      name,
    ),
    ["Action::name no tiene ramas legibles"],
  );
});

test("C6: un unsafe en una capa interna incumple por el lugar y por la capa", () => {
  const given = withLines(
    APP,
    "// SAFETY: ninguna.",
    "let x = unsafe { read(p) };",
  );
  assert.deepEqual(
    failures(given).map((entry) => entry.name),
    [
      "unsafe en dominio, aplicación y presentación",
      "Archivos con unsafe fuera de los adaptadores admitidos",
    ],
  );
});

test("C7: un tipo JOSE repetido nombra los dos sitios", () => {
  assert.deepEqual(
    onlyFailure(
      withLines(APP, 'let typ = "sealedlines+sd-jwt";'),
      "Tipos JOSE del formato escritos más de una vez",
    ),
    [
      '"sealedlines+sd-jwt": crates/app/src/lib.rs:5, crates/protocol/src/format.rs:1',
    ],
  );
});

test("C9: los adaptadores se componen en un único archivo", () => {
  assert.deepEqual(
    onlyFailure(
      withLines(MAIN, "use sealedlines_store::DiskFiles;"),
      "Archivos de src-tauri que componen adaptadores, distintos de uno",
    ),
    ["2 archivos: src-tauri/src/ipc.rs, src-tauri/src/main.rs"],
  );
});
