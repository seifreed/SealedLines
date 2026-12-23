// La prueba dorada del contrato IPC, leída tal cual: es la única fuente de
// las instantáneas con las que se comparan los tipos de la interfaz.
import { readFileSync } from "node:fs";
import { join } from "node:path";

export const golden = readFileSync(
  join(import.meta.dirname, "../../../crates/desktop/tests/ipc_golden.rs"),
  "utf8",
);
/** Todas las cadenas literales `r#"…"#` de la prueba dorada. */
export const literals = new Set(
  Array.from(golden.matchAll(/r#"(.*?)"#/gs), (match) => match[1] ?? ""),
);
