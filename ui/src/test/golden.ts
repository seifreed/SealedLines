// Las doradas del contrato IPC compartidas con el núcleo: los JSON de
// `crates/desktop/tests/golden/`. Las pruebas de `crates/desktop/tests/`
// afirman que el núcleo lee o escribe exactamente cada entrada; las de
// `ui/src/ipc/contract*.test.ts`, que los tipos de la interfaz son esas
// mismas entradas. Cambiar un lado sin el otro deja en rojo a uno de los dos.
// Motivo: docs/decisions/0030.
import { readFileSync } from "node:fs";
import { join } from "node:path";

const read = (name: string): unknown =>
  JSON.parse(
    readFileSync(
      join(
        import.meta.dirname,
        "../../../crates/desktop/tests/golden",
        `${name}.json`,
      ),
      "utf8",
    ),
  );

export const golden = {
  /** Cada acción que la interfaz envía, por su nombre. */
  actions: read("actions"),
  /** Proyecciones de muestra: las dos envolturas y cada pantalla. */
  views: read("views"),
  /** Cada conjunto cerrado, con todos sus valores. */
  sets: read("sets"),
  /** Lo que el núcleo dice a la persona: avisos, motivos, advertencias y rechazos. */
  text: read("text"),
};
