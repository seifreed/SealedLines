import { dirname } from "node:path";
import { relativePosix } from "../lib/walk.mjs";
import { collectNotices, collectSupplemental } from "./notices.mjs";
import { spdx } from "./parse.mjs";
import { provenance, web } from "./provenance.mjs";
import { TREE_SCOPE, treeHash } from "./tree.mjs";

// Paquetes que traen fuentes nativas con sus licencias en subcarpetas.
const NATIVE_WRAPPERS = ["openssl-src", "sqlcipher-src"];

/**
 * Referencia de un paquete de Cargo: la del producto para el raíz, el purl de crates.io
 * para los publicados y la ruta dentro del repositorio para los locales.
 * @param {{ id: string, name: string, version: string, source: string | null, manifest_path: string }} p
 *   Paquete de `cargo metadata`.
 * @param {string} rootId Identificador del paquete raíz.
 * @param {string} app Referencia del producto.
 * @returns {string} Valor de `bom-ref`.
 */
export function crateRef(p, rootId, app) {
  if (p.id === rootId) return app;
  if (p.source) return `pkg:cargo/${p.name}@${p.version}`;
  return `${app}#${relativePosix(".", dirname(p.manifest_path))}`;
}

const crateReferences = (p) => [
  ...(p.repository ? [{ type: "vcs", url: web(p.repository) }] : []),
  ...(p.source
    ? [
        {
          type: "distribution",
          url: `https://crates.io/api/v1/crates/${p.name}/${p.version}/download`,
        },
      ]
    : []),
];

/**
 * Componente CycloneDX de un crate.
 * @param {object} crate Datos ya recogidos del crate.
 * @param {object} crate.p Paquete de `cargo metadata`.
 * @param {string} crate.ref Referencia del componente.
 * @param {string} crate.phase Fase en la que interviene.
 * @param {{ alg: string, content: string }[]} crate.hashes Huella del `.crate` o del directorio.
 * @param {boolean} crate.published Si la huella es la publicada por el registro.
 * @returns {object} Componente de tipo biblioteca.
 */
export const crateComponent = ({ p, ref, phase, hashes, published }) => ({
  type: "library",
  "bom-ref": ref,
  ...provenance(p.authors ?? [], p.repository),
  name: p.name,
  version: p.version,
  ...(p.description ? { description: p.description.trim() } : {}),
  purl: ref,
  scope: phase === "runtime" ? "required" : "optional",
  hashes,
  licenses: p.license ? [{ expression: spdx(p.license) }] : [],
  properties: [
    { name: "sealedlines:phase", value: phase },
    ...(published ? [] : [TREE_SCOPE]),
  ],
  externalReferences: crateReferences(p),
});

async function describeCrate(p, ref, context) {
  const phase = context.phases.get(p.id);
  const checksum = context.checksums.get(`${p.name}@${p.version}`);
  const hashes = checksum
    ? [{ alg: "SHA-256", content: checksum }]
    : await treeHash(dirname(p.manifest_path), (name) => name === "target");
  return crateComponent({
    p,
    ref,
    phase,
    hashes,
    published: Boolean(checksum),
  });
}

async function reviewCrate(p, ref, context) {
  const label = `${p.name}@${p.version}`;
  const count =
    (await collectNotices(
      context.notices,
      p.source ? dirname(p.manifest_path) : ".",
      label,
      NATIVE_WRAPPERS.includes(p.name),
    )) + (await collectSupplemental(context.notices, ref, label));
  if (p.license && count) return [];
  const reason = p.license
    ? "sin texto de licencia incluido en el paquete"
    : "sin expresión declarada";
  return [
    {
      name: p.name,
      version: p.version,
      phase: context.phases.get(p.id),
      reason,
    },
  ];
}

/**
 * Recoge los crates del grafo de compilación: componentes, aristas y licencias por revisar.
 * @param {object} context Datos de la compilación.
 * @param {{ packages: object[], resolve: { nodes: object[] } }} context.metadata `cargo metadata`.
 * @param {string} context.rootId Identificador del paquete raíz, que no se lista como componente.
 * @param {string} context.app Referencia del producto.
 * @param {string} context.rust Referencia del compilador, del que depende cada crate.
 * @param {Map<string, string>} context.phases Fase de cada paquete incluido.
 * @param {Map<string, string | undefined>} context.checksums Huellas de `Cargo.lock`.
 * @param {object} context.notices Cuaderno de avisos.
 * @returns {Promise<{ refs: Map<string, string>, components: object[], edges: string[][], missing: object[] }>}
 *   Referencia de cada paquete y lo que aporta al inventario.
 */
export async function collectCrates(context) {
  const { metadata, rootId, app, rust, phases } = context;
  const included = metadata.packages.filter((p) => phases.has(p.id));
  const refs = new Map(included.map((p) => [p.id, crateRef(p, rootId, app)]));
  const deps = new Map(metadata.resolve.nodes.map((n) => [n.id, n.deps]));
  const components = [];
  const edges = [];
  const missing = [];
  for (const p of included) {
    const ref = refs.get(p.id);
    edges.push([ref, rust]);
    for (const dep of deps.get(p.id))
      if (refs.has(dep.pkg)) edges.push([ref, refs.get(dep.pkg)]);
    if (p.id !== rootId) components.push(await describeCrate(p, ref, context));
    missing.push(...(await reviewCrate(p, ref, context)));
  }
  return { refs, components, edges, missing };
}
