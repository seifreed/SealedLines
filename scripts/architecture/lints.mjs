// C6 en el código y la configuración: lints en `deny`, heredados y sin rebajas; `unsafe`,
// `allow` y `expect` acotados.
import {
  filesMatching,
  found,
  hits,
  measure,
  tableOf,
  textOf,
} from "./scan.mjs";

/** @import { Layers, Measure, Tree } from "./types.mjs" */

const RUST_LINTS = ["unreachable_pub", "missing_docs"];
export const CLIPPY_LINTS = [
  "unwrap_used",
  "expect_used",
  "panic",
  "todo",
  "dbg_macro",
  "print_stdout",
  "cast_possible_truncation",
  "cast_sign_loss",
  "too_many_lines",
  "too_many_arguments",
  "cognitive_complexity",
  "wildcard_imports",
  "undocumented_unsafe_blocks",
  "indexing_slicing",
  "string_slice",
  "as_conversions",
];
// Umbrales del criterio: subirlos en `clippy.toml` rebajaría el lint sin tocar `deny`.
const THRESHOLDS = [
  "too-many-lines-threshold = 60",
  "too-many-arguments-threshold = 7",
  "cognitive-complexity-threshold = 25",
];
const FORBID_UNSAFE = ["crates/protocol", "crates/app", "crates/desktop"];
// Únicos archivos con `unsafe`: cada bloque lleva su `// SAFETY:` (lo exige
// `clippy::undocumented_unsafe_blocks`); aquí se fija dónde puede haberlos.
const UNSAFE_FILES = [
  "crates/store/src/files.rs",
  "crates/store/src/vault/open.rs",
  "crates/store/src/privacy/windows.rs",
];
const UNSAFE = /(^|[^A-Za-z_])unsafe\s*(\{|fn|impl|extern)/;
const RELAXED = /--force-warn|--cap-lints|-A ?clippy::|-W ?clippy::/;
const MANIFEST = /^(crates\/[^/]+|src-tauri)\/Cargo\.toml$/;
// Recetas y configuración que podrían rebajar un lint. La propia medida nombra las opciones.
const RECIPES =
  /^(scripts\/(?!architecture[/.]).*\.(sh|mjs)|\.github\/workflows\/.*\.yml|package\.json|\.cargo\/config\.toml)$/;
const EXPECT =
  /^#!?\[expect\(\s*clippy::expect_used,\s*reason = "[^"]+",?\s*\)\]$/;

/**
 * @param {Tree} tree
 * @returns {string[]} Lints del criterio que el área de trabajo no deniega.
 */
function notDenied(tree) {
  const root = textOf(tree, "Cargo.toml");
  /**
   * @param {string} table
   * @param {string[]} lints
   */
  const missing = (table, lints) => {
    const rows = tableOf(root, table);
    return lints.filter((lint) => !rows.includes(`${lint} = "deny"`));
  };
  return [
    ...missing("workspace.lints.rust", RUST_LINTS),
    ...missing("workspace.lints.clippy", CLIPPY_LINTS),
  ];
}

/**
 * @param {Tree} tree
 * @returns {string[]} Umbrales del criterio que `clippy.toml` no fija tal cual.
 */
function loosened(tree) {
  const rows = textOf(tree, "clippy.toml")
    .split("\n")
    .map((row) => row.trim());
  return THRESHOLDS.filter((threshold) => !rows.includes(threshold));
}

/**
 * @param {Tree} tree
 * @returns {string[]} Manifiestos que no heredan los lints; sin manifiestos, la medida falla.
 */
function notInherited(tree) {
  const manifests = filesMatching(tree, MANIFEST);
  if (manifests.length === 0)
    return ["no se ha leído ningún Cargo.toml de crate"];
  return manifests.filter(
    (file) =>
      !tableOf(textOf(tree, file), "lints").includes("workspace = true"),
  );
}

/**
 * Atributos `#[expect(…)]` completos, aunque ocupen varias líneas.
 * @param {Tree} tree
 * @param {string[]} files
 * @returns {{ at: string, text: string }[]}
 */
function expectations(tree, files) {
  return files.flatMap((file) => {
    const lines = textOf(tree, file).split("\n");
    return hits(tree, [file], /#!?\[expect\(/).map((hit) => {
      const end = lines.findIndex(
        (line, i) => i >= hit.line - 1 && line.includes(")]"),
      );
      const last = end === -1 ? lines.length : end + 1;
      return {
        at: `${file}:${hit.line}`,
        text: lines
          .slice(hit.line - 1, last)
          .join(" ")
          .replace(/\s+/g, " ")
          .trim(),
      };
    });
  });
}

/**
 * @param {Tree} tree
 * @param {string[]} production
 * @returns {Measure[]}
 */
function attributeMeasures(tree, production) {
  const outside = [
    ...new Set(hits(tree, production, UNSAFE).map((hit) => hit.file)),
  ].filter((file) => !UNSAFE_FILES.includes(file));
  const stale = UNSAFE_FILES.filter(
    (file) =>
      !production.includes(file) || hits(tree, [file], UNSAFE).length === 0,
  );
  return [
    measure(
      "C6",
      "#[allow(…)] en el código",
      found(tree, production, /#!?\[(cfg_attr\(.*)?allow\(/),
    ),
    // Un `expect` admitido solo cubre `clippy::expect_used` y dice por qué.
    measure(
      "C6",
      "#[expect(…)] sin razón o de otro lint",
      expectations(tree, production)
        .filter((attribute) => !EXPECT.test(attribute.text))
        .map((attribute) => attribute.at),
    ),
    measure(
      "C6",
      "Archivos con unsafe fuera de los adaptadores admitidos",
      outside,
    ),
    measure("C6", "Adaptadores admitidos para unsafe que ya no lo usan", stale),
  ];
}

/**
 * @param {Tree} tree
 * @param {Layers} layers
 * @param {string[]} production
 * @returns {Measure[]}
 */
export const lintMeasures = (tree, layers, production) => [
  measure("C6", "Lints del criterio que no están en deny", notDenied(tree)),
  measure(
    "C6",
    "Umbrales de Clippy distintos de los del criterio",
    loosened(tree),
  ),
  measure(
    "C6",
    "Crates que no heredan los lints del área de trabajo",
    notInherited(tree),
  ),
  // El control es el comando literal: ninguna receta rebaja un lint.
  measure(
    "C6",
    "Lints rebajados en scripts o flujos",
    found(tree, filesMatching(tree, RECIPES), RELAXED),
  ),
  measure(
    "C6",
    "unsafe en dominio, aplicación y presentación",
    found(tree, layers.inner, /(^|[^A-Za-z_])unsafe\s/),
  ),
  measure(
    "C6",
    "Crates sin #![forbid(unsafe_code)] (protocol, app, desktop)",
    FORBID_UNSAFE.filter(
      (crate) =>
        !(tree.get(`${crate}/src/lib.rs`) ?? "").includes(
          "#![forbid(unsafe_code)]",
        ),
    ),
  ),
  ...attributeMeasures(tree, production),
];
