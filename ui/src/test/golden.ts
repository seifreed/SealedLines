// Las pruebas doradas del contrato IPC, leídas tal cual: son la única fuente
// de las instantáneas con las que se comparan los tipos de la interfaz.
import { readFileSync } from "node:fs";
import { join } from "node:path";

const read = (name: string) =>
  readFileSync(
    join(import.meta.dirname, "../../../crates/desktop/tests", name),
    "utf8",
  );
/** Acciones, proyecciones y conjuntos cerrados. */
export const golden = [
  "ipc_golden.rs",
  "ipc_golden_views.rs",
  "ipc_golden_sets.rs",
]
  .map(read)
  .join("\n");
/** Lo que el núcleo dice a la persona: avisos, motivos, advertencias y rechazos. */
export const goldenText = read("ipc_golden_text.rs");
/** Todas las cadenas literales `r#"…"#` de las pruebas doradas. */
export const literals = new Set(
  Array.from(
    `${golden}\n${goldenText}`.matchAll(/r#"(.*?)"#/gs),
    (match) => match[1] ?? "",
  ),
);
