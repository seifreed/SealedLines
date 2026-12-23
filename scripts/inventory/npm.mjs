import { readFile, stat } from "node:fs/promises";
import { parseJson, requireRecord } from "../lib/json.mjs";
import { collectNotices, collectSupplemental } from "./notices.mjs";
import { spdx, sri } from "./parse.mjs";
import { provenance, web } from "./provenance.mjs";

/**
 * @import { Component, Contribution, Edge, Notices, NpmEntry, NpmLock, NpmManifest, Pending } from "./types.mjs"
 */

/**
 * Paquete npm instalado, con su ruta y su entrada del archivo de bloqueo.
 * @typedef {{ path: string, name: string, ref: string, entry: NpmEntry }} Installed
 */

// Binarios por plataforma que no traen licencia propia: valen los avisos del paquete que
// los distribuye, siempre que sea de la misma versión.
/** @type {[prefix: string, provider: string][]} */
const NOTICE_PROVIDERS = [
  ["@tauri-apps/cli-", "@tauri-apps/cli"],
  ["@rolldown/binding-", "rolldown"],
];

/**
 * `package.json` de un paquete instalado. La ruta es relativa al repositorio.
 * @param {string} path Carpeta del paquete.
 * @returns {Promise<NpmManifest & { version?: unknown }>}
 */
async function readManifest(path) {
  const file = `${path}/package.json`;
  return requireRecord(parseJson(await readFile(file, "utf8"), file), file);
}

/**
 * Resuelve un nombre como lo hace Node, subiendo por los `node_modules` anidados.
 * @param {Record<string, unknown>} packages Sección `packages` de `package-lock.json`; solo
 *   se miran sus rutas.
 * @param {string} from Ruta del paquete que importa; vacía para la raíz.
 * @param {string} name Nombre de la dependencia.
 * @returns {string | null} Ruta del paquete resuelto, si está en el bloqueo.
 */
export function resolveNpm(packages, from, name) {
  for (let base = from; ;) {
    const candidate = `${base ? `${base}/` : ""}node_modules/${name}`;
    if (packages[candidate]) return candidate;
    if (!base) return null;
    const cut = base.lastIndexOf("/node_modules/");
    base = cut < 0 ? "" : base.slice(0, cut);
  }
}

/**
 * Repositorio que declara un `package.json`, como URL.
 * @param {NpmManifest} manifest Manifiesto del paquete.
 * @returns {string | null} URL del repositorio; las abreviaturas se entienden de GitHub.
 */
export function upstreamOf(manifest) {
  const source =
    typeof manifest.repository === "string"
      ? manifest.repository
      : manifest.repository?.url;
  if (!source) return null;
  if (/^(?:git\+)?(?:https?|git|ssh):/.test(source)) return source;
  return `https://github.com/${source.replace(/^github:/, "")}`;
}

/**
 * Paquete del que un binario de plataforma toma los avisos de licencia.
 * @param {string} name Nombre del paquete npm.
 * @returns {string | null} Nombre del proveedor, si el paquete es uno de sus binarios.
 */
export const noticeProvider = (name) =>
  NOTICE_PROVIDERS.find(([prefix]) => name.startsWith(prefix))?.[1] ?? null;

/**
 * Componente CycloneDX de un paquete npm instalado.
 * @param {object} installed Datos ya recogidos del paquete.
 * @param {string} installed.name Nombre del paquete.
 * @param {string} installed.ref Referencia del componente.
 * @param {NpmEntry} installed.entry Entrada de `package-lock.json`.
 * @param {NpmManifest} installed.manifest Su `package.json` instalado.
 * @returns {Component} Componente de tipo biblioteca.
 */
export function npmComponent({ name, ref, entry, manifest }) {
  const upstream = upstreamOf(manifest);
  const authors = [manifest.author, ...(manifest.maintainers ?? [])];
  return {
    type: "library",
    "bom-ref": ref,
    ...provenance(
      authors.flatMap((author) => (author ? [author] : [])),
      upstream,
    ),
    name,
    version: entry.version,
    ...(manifest.description
      ? { description: manifest.description.trim() }
      : {}),
    purl: ref,
    scope: entry.dev ? "optional" : "required",
    hashes: sri(entry.integrity),
    licenses: entry.license ? [{ expression: spdx(entry.license) }] : [],
    properties: [
      {
        name: "sealedlines:phase",
        value: entry.dev ? "development" : "runtime",
      },
    ],
    externalReferences: [
      ...(/^https?:\/\//.test(web(upstream))
        ? [{ type: "vcs", url: web(upstream) }]
        : []),
      ...(entry.resolved
        ? [{ type: "distribution", url: entry.resolved }]
        : []),
    ],
  };
}

// Solo cuenta lo instalado en esta plataforma: se descartan la raíz, los paquetes de otro
// sistema o procesador y los opcionales que npm no llegó a instalar.
/**
 * @param {string} path
 * @param {NpmEntry} entry
 */
async function isInstalled(path, entry) {
  if (!path) return false;
  if (entry.os && !entry.os.includes(process.platform)) return false;
  if (entry.cpu && !entry.cpu.includes(process.arch)) return false;
  if (!entry.optional) return true;
  return Boolean((await stat(path).catch(() => null))?.isDirectory());
}

/**
 * @param {Notices} notices
 * @param {Installed} installed
 * @returns {Promise<number>}
 */
async function countNotices(notices, installed) {
  const { path, name, ref, entry } = installed;
  const label = `${name}@${entry.version}`;
  const count =
    (await collectNotices(notices, path, label)) +
    (await collectSupplemental(notices, ref, label));
  const provider = noticeProvider(name);
  if (count || !provider) return count;
  const parent = `node_modules/${provider}`;
  if ((await readManifest(parent)).version !== entry.version)
    throw new Error(`Versión de avisos distinta: ${name}`);
  return collectNotices(
    notices,
    parent,
    `${label} (avisos del proveedor ${provider})`,
  );
}

/**
 * Recoge los paquetes npm instalados: componentes, aristas y licencias por revisar.
 * @param {object} context Datos de la compilación.
 * @param {NpmLock} context.lock `package-lock.json`.
 * @param {string} context.node Referencia de Node, del que dependen las herramientas.
 * @param {Notices} context.notices Cuaderno de avisos.
 * @returns {Promise<Contribution>} Referencia de cada ruta instalada y lo que aporta al
 *   inventario.
 */
export async function collectNpm({ lock, node, notices }) {
  /** @type {Map<string, string>} */
  const refs = new Map();
  /** @type {Component[]} */
  const components = [];
  /** @type {Edge[]} */
  const edges = [];
  /** @type {Pending[]} */
  const missing = [];
  for (const [path, entry] of Object.entries(lock.packages)) {
    if (!(await isInstalled(path, entry))) continue;
    const name = entry.name ?? path.split("node_modules/").pop() ?? path;
    const ref = `pkg:npm/${name.replace("@", "%40")}@${entry.version}`;
    const manifest = await readManifest(path);
    refs.set(path, ref);
    components.push(npmComponent({ name, ref, entry, manifest }));
    // Lo que se ejecuta con Node durante la compilación depende de ese entorno;
    // las bibliotecas que viajan a la ventana (dependencias de ejecución) no.
    if (entry.dev) edges.push([ref, node]);
    const count = await countNotices(notices, { path, name, ref, entry });
    if (entry.license && count) continue;
    missing.push({
      name,
      version: entry.version,
      phase: entry.dev ? "development" : "runtime",
      reason: "declaración o texto de licencia no disponible en la instalación",
    });
  }
  return { refs, components, edges, missing };
}

/**
 * Aristas entre paquetes npm. La aplicación depende de los declarados en la raíz.
 * @param {Record<string, NpmEntry>} packages Sección `packages` de `package-lock.json`.
 * @param {Map<string, string>} refs Referencia de cada ruta instalada.
 * @param {string} app Referencia del producto.
 * @returns {Edge[]} Aristas para {@link dependencyList}.
 */
export function npmEdges(packages, refs, app) {
  /** @type {Edge[]} */
  const edges = [];
  for (const [path, entry] of Object.entries(packages)) {
    const from = path ? refs.get(path) : app;
    if (!from) continue;
    edges.push([from]);
    const names = Object.keys({
      ...entry.dependencies,
      ...entry.optionalDependencies,
      ...(path ? {} : entry.devDependencies),
    });
    for (const name of names) {
      const target = resolveNpm(packages, path, name);
      edges.push([from, target === null ? undefined : refs.get(target)]);
    }
  }
  return edges;
}
