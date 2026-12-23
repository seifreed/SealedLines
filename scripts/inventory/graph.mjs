/**
 * @import { CargoNode, Component, Edge, Phase } from "./types.mjs"
 */

/** @type {Record<Phase, number>} */
const RANK = { runtime: 0, build: 1, development: 2 };

/**
 * Valor de un mapa que tiene que estar: su ausencia es un fallo del inventario.
 * @template K, V
 * @param {Map<K, V>} map Mapa consultado.
 * @param {K} key Clave buscada.
 * @returns {V} Valor asociado.
 */
export function need(map, key) {
  const value = map.get(key);
  if (value === undefined) throw new Error(`Falta ${String(key)}`);
  return value;
}

/**
 * @param {string | null} kind
 * @param {Phase} phase
 * @returns {Phase}
 */
function inherited(kind, phase) {
  if (kind === "dev") return "development";
  if (kind === "build" && phase === "runtime") return "build";
  return phase;
}

/**
 * Fase más temprana en la que interviene cada paquete del grafo de Cargo: ejecución,
 * construcción o desarrollo.
 * @param {CargoNode[]} nodes Nodos de `resolve` en `cargo metadata`.
 * @param {string} rootId Identificador del paquete raíz.
 * @returns {Map<string, Phase>} Fase de cada paquete alcanzable.
 */
export function buildPhases(nodes, rootId) {
  const graph = new Map(nodes.map((node) => [node.id, node]));
  /** @type {Map<string, Phase>} */
  const phases = new Map();
  /**
   * @param {string} id
   * @param {Phase} phase
   */
  const visit = (id, phase) => {
    const known = phases.get(id);
    if (known !== undefined && RANK[known] <= RANK[phase]) return;
    phases.set(id, phase);
    for (const dep of graph.get(id)?.deps ?? [])
      for (const kind of dep.dep_kinds)
        visit(dep.pkg, inherited(kind.kind, phase));
  };
  visit(rootId, "runtime");
  return phases;
}

/**
 * Sección `dependencies` de CycloneDX a partir de aristas sueltas.
 * @param {Edge[]} edges Pares `[origen, destino]`; un origen sin
 *   destino declara el componente sin dependencias.
 * @returns {{ ref: string, dependsOn: string[] }[]} Dependencias ordenadas y sin repetir.
 */
export function dependencyList(edges) {
  /** @type {Map<string, Set<string>>} */
  const graph = new Map();
  for (const [from, to] of edges) {
    const targets = graph.get(from) ?? new Set();
    graph.set(from, targets);
    if (to && to !== from) targets.add(to);
  }
  return [...graph]
    .map(([ref, dependsOn]) => ({ ref, dependsOn: [...dependsOn].sort() }))
    .sort((a, b) => a.ref.localeCompare(b.ref));
}

/**
 * Componentes sin repetir y ordenados por referencia; de los repetidos queda el último.
 * @param {Component[]} components Componentes recogidos.
 * @returns {Component[]} Lista para el documento.
 */
export const uniqueComponents = (components) =>
  [...new Map(components.map((c) => [c["bom-ref"], c])).values()].sort((a, b) =>
    a["bom-ref"].localeCompare(b["bom-ref"]),
  );
