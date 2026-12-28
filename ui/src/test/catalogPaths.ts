import type { PluralForms } from "../i18n/plural";

export type CatalogLeaf = string | PluralForms;

/** Un nodo del catálogo es un conjunto de formas plurales, no un grupo. */
function isPlural(node: object): node is PluralForms {
  return "other" in node && typeof node.other === "string";
}

/** Entradas de un catálogo por su ruta; los nodos que no son datos se rechazan. */
export function catalogEntries(
  node: unknown,
  prefix = "",
): [string, CatalogLeaf][] {
  if (typeof node === "string") return [[prefix, node]];
  if (typeof node !== "object" || node === null) throw new Error(prefix);
  if (isPlural(node)) return [[prefix, node]];
  return Object.entries(node).flatMap(([key, value]) =>
    catalogEntries(value, prefix ? `${prefix}.${key}` : key),
  );
}

/**
 * Rutas de todas las entradas de un catálogo, con su clase: `string` o
 * `plural`. Qué formas plurales escribe cada idioma no cambia la ruta.
 */
export function entryPaths(node: unknown, prefix = ""): string[] {
  return catalogEntries(node, prefix).map(
    ([path, leaf]) =>
      `${path}:${typeof leaf === "string" ? "string" : "plural"}`,
  );
}
