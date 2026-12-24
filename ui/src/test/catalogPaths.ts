import type { PluralForms } from "../i18n/plural";

/** Un nodo del catálogo es un conjunto de formas plurales, no un grupo. */
export function isPlural(node: object): node is PluralForms {
  return "other" in node && typeof node.other === "string";
}

/**
 * Rutas de todas las entradas de un catálogo, con su clase: `string` o
 * `plural`. Qué formas plurales escribe cada idioma no cambia la ruta.
 */
export function entryPaths(node: unknown, prefix = ""): string[] {
  if (typeof node !== "object" || node === null)
    return [`${prefix}:${typeof node}`];
  if (isPlural(node)) return [`${prefix}:plural`];
  return Object.entries(node).flatMap(([key, value]) =>
    entryPaths(value, prefix ? `${prefix}.${key}` : key),
  );
}
