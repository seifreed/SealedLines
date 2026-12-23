const RANK = { runtime: 0, build: 1, development: 2 };

function inherited(kind, phase) {
  if (kind === "dev") return "development";
  if (kind === "build" && phase === "runtime") return "build";
  return phase;
}

/**
 * Fase más temprana en la que interviene cada paquete del grafo de Cargo: ejecución,
 * construcción o desarrollo.
 * @param {{ id: string, deps: { pkg: string, dep_kinds: { kind: string | null }[] }[] }[]} nodes
 *   Nodos de `resolve` en `cargo metadata`.
 * @param {string} rootId Identificador del paquete raíz.
 * @returns {Map<string, "runtime" | "build" | "development">} Fase de cada paquete alcanzable.
 */
export function buildPhases(nodes, rootId) {
  const graph = new Map(nodes.map((node) => [node.id, node]));
  const phases = new Map();
  const visit = (id, phase) => {
    if (phases.has(id) && RANK[phases.get(id)] <= RANK[phase]) return;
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
 * @param {[string, (string | undefined)?][]} edges Pares `[origen, destino]`; un origen sin
 *   destino declara el componente sin dependencias.
 * @returns {{ ref: string, dependsOn: string[] }[]} Dependencias ordenadas y sin repetir.
 */
export function dependencyList(edges) {
  const graph = new Map();
  for (const [from, to] of edges) {
    if (!graph.has(from)) graph.set(from, new Set());
    if (to && to !== from) graph.get(from).add(to);
  }
  return [...graph]
    .map(([ref, dependsOn]) => ({ ref, dependsOn: [...dependsOn].sort() }))
    .sort((a, b) => a.ref.localeCompare(b.ref));
}

/**
 * Componentes sin repetir y ordenados por referencia; de los repetidos queda el último.
 * @param {{ "bom-ref": string }[]} components Componentes recogidos.
 * @returns {{ "bom-ref": string }[]} Lista para el documento.
 */
export const uniqueComponents = (components) =>
  [...new Map(components.map((c) => [c["bom-ref"], c])).values()].sort((a, b) =>
    a["bom-ref"].localeCompare(b["bom-ref"]),
  );
