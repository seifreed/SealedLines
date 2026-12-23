// C9: superficie pública mínima.
import {
  filesMatching,
  found,
  linesOf,
  measure,
  textOf,
  withoutComments,
} from "./scan.mjs";

/** @import { Measure, Tree } from "./types.mjs" */

// Adaptadores de `sealedlines_store` que la raíz de composición inyecta.
const ADAPTERS = ["DiskFiles", "SystemClock", "VaultGate"];
const STORE_USE = /\bsealedlines_store\b(::\{[^}]*\}|(?:::[A-Za-z_]+)*)/g;
const DECLARATION =
  /^pub (?:const fn|async fn|fn|const|static|struct|enum|trait|type) ([A-Za-z_][A-Za-z0-9_]*)/;
const TYPE = /^pub (struct|enum|trait|type) /;
const TEST_GATE = /cfg\((test|feature = "testing")/;
// Excepciones comprobadas a mano, cada una con su motivo: la dorada del contrato IPC es una
// prueba de integración, no puede usar nada privado y construye la proyección con
// `Limits::CORE`.
const USED_BY_TESTS = ["crates/desktop/src/view/mod.rs: CORE"];
const STORE_ROOT = "crates/store/src/lib.rs";

/**
 * `src-tauri` nombra, en un único archivo, los adaptadores que inyecta; nunca el almacén por
 * dentro.
 * @param {Tree} tree
 * @returns {{ foreign: string[], roots: string[] }}
 */
function composition(tree) {
  /** @type {string[]} */
  const foreign = [];
  /** @type {string[]} */
  const roots = [];
  for (const file of filesMatching(tree, /^src-tauri\/src\/.*\.rs$/)) {
    const uses = [...withoutComments(textOf(tree, file)).matchAll(STORE_USE)];
    if (uses.length > 0) roots.push(file);
    for (const [text, path = ""] of uses) {
      const names = path.match(/[A-Za-z_]+/g) ?? [];
      if (names.length === 0 || names.some((name) => !ADAPTERS.includes(name)))
        foreign.push(`${file}: ${text.replace(/\s+/g, " ")}`);
    }
  }
  return { foreign, roots };
}

/**
 * Elementos `pub` de un archivo que no llevan una puerta de pruebas.
 * @param {Tree} tree
 * @param {string} file
 * @returns {{ name: string, line: number, isType: boolean }[]}
 */
function publicItems(tree, file) {
  /** @type {{ name: string, line: number, isType: boolean }[]} */
  const items = [];
  /** @type {string[]} */
  let attributes = [];
  linesOf(tree, file).forEach((raw, index) => {
    const text = raw.trim();
    if (text.startsWith("#[")) {
      attributes.push(text);
      return;
    }
    if (text.startsWith("//")) return;
    const name = DECLARATION.exec(text)?.[1];
    const gated = attributes.some((attribute) => TEST_GATE.test(attribute));
    attributes = [];
    if (name !== undefined && !gated)
      items.push({ name, line: index + 1, isType: TYPE.test(text) });
  });
  return items;
}

/**
 * Lo público de un crate lo usa la producción de otro crate. Una función o constante `pub` que
 * solo nombran su propio crate o las pruebas debe ser `pub(crate)` o vivir tras la
 * característica `testing`. Los tipos cuentan como usados si aparecen en la firma de algo que sí
 * se usa fuera, así que para ellos basta otra mención en producción. Es una medida por nombre:
 * dos elementos homónimos se tapan entre sí.
 * @param {Tree} tree
 * @param {string[]} production
 * @returns {string[]}
 */
function unusedPublic(tree, production) {
  const code = new Map(
    production.map((file) => [file, withoutComments(textOf(tree, file))]),
  );
  /** @param {string} file */
  const crateOf = (file) => file.split("/src/")[0];
  /**
   * @param {string} name
   * @param {(file: string) => boolean} where
   */
  const mentions = (name, where) => {
    const pattern = new RegExp(`\\b${name}\\b`, "g");
    let total = 0;
    for (const [file, text] of code)
      if (where(file)) total += (text.match(pattern) ?? []).length;
    return total;
  };
  // La raíz de composición no ofrece nada a nadie; lo suyo lo vigila el compilador.
  return production
    .filter((file) => file.startsWith("crates/"))
    .flatMap((file) =>
      publicItems(tree, file)
        .filter((item) => !USED_BY_TESTS.includes(`${file}: ${item.name}`))
        .filter(
          (item) =>
            mentions(item.name, (o) => crateOf(o) !== crateOf(file)) === 0,
        )
        .filter((item) => !(item.isType && mentions(item.name, () => true) > 1))
        .map((item) => `${file}:${item.line}: ${item.name}`),
    );
}

/**
 * El crate de adaptadores solo publica módulos enteros tras una puerta de pruebas: lo demás
 * sale por `pub use` de sus tres adaptadores.
 * @param {Tree} tree
 * @returns {string[]}
 */
const openModules = (tree) =>
  linesOf(tree, STORE_ROOT).flatMap((line, index, lines) =>
    /^pub mod /.test(line) && !TEST_GATE.test(lines[index - 1] ?? "")
      ? [`${STORE_ROOT}:${index + 1}: ${line.trim()}`]
      : [],
  );

/**
 * @param {Tree} tree
 * @param {string[]} production
 * @returns {Measure[]}
 */
export function surfaceMeasures(tree, production) {
  const { foreign, roots } = composition(tree);
  return [
    measure(
      "C9",
      "Usos en src-tauri del dominio o la aplicación",
      found(
        tree,
        filesMatching(tree, /^src-tauri\/src\/.*\.rs$/),
        /sealedlines_(protocol|app)/,
      ),
    ),
    measure(
      "C9",
      "Usos en src-tauri de sealedlines_store que no son adaptadores",
      foreign,
    ),
    measure(
      "C9",
      "Archivos de src-tauri que componen adaptadores, distintos de uno",
      roots.length === 1
        ? []
        : [`${roots.length} archivos: ${roots.join(", ")}`],
    ),
    measure(
      "C9",
      "Elementos pub que ninguna otra capa usa en producción",
      unusedPublic(tree, production),
    ),
    measure(
      "C9",
      "Módulos pub del crate de adaptadores sin puerta de pruebas",
      openModules(tree),
    ),
  ];
}
