import { readFile, stat } from "node:fs/promises";
import { collectNotices, collectSupplemental } from "./notices.mjs";
import { spdx, sri } from "./parse.mjs";
import { provenance, web } from "./provenance.mjs";

// Binarios por plataforma que no traen licencia propia: valen los avisos del paquete que
// los distribuye, siempre que sea de la misma versión.
const NOTICE_PROVIDERS = [
  ["@tauri-apps/cli-", "@tauri-apps/cli"],
  ["@rolldown/binding-", "rolldown"],
];

const readJson = async (path) => JSON.parse(await readFile(path, "utf8"));

/**
 * Resuelve un nombre como lo hace Node, subiendo por los `node_modules` anidados.
 * @param {Record<string, object>} packages Sección `packages` de `package-lock.json`.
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
 * @param {{ repository?: string | { url?: string } }} manifest Manifiesto del paquete.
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
 * @param {object} installed.entry Entrada de `package-lock.json`.
 * @param {object} installed.manifest Su `package.json` instalado.
 * @returns {object} Componente de tipo biblioteca.
 */
export function npmComponent({ name, ref, entry, manifest }) {
  const upstream = upstreamOf(manifest);
  const authors = [manifest.author, ...(manifest.maintainers ?? [])];
  return {
    type: "library",
    "bom-ref": ref,
    ...provenance(authors.filter(Boolean), upstream),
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
async function isInstalled(path, entry) {
  if (!path) return false;
  if (entry.os && !entry.os.includes(process.platform)) return false;
  if (entry.cpu && !entry.cpu.includes(process.arch)) return false;
  if (!entry.optional) return true;
  return Boolean((await stat(path).catch(() => null))?.isDirectory());
}

async function countNotices(notices, installed) {
  const { path, name, ref, entry } = installed;
  const label = `${name}@${entry.version}`;
  const count =
    (await collectNotices(notices, path, label)) +
    (await collectSupplemental(notices, ref, label));
  const provider = noticeProvider(name);
  if (count || !provider) return count;
  const parent = `node_modules/${provider}`;
  if ((await readJson(`${parent}/package.json`)).version !== entry.version)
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
 * @param {{ packages: Record<string, object> }} context.lock `package-lock.json`.
 * @param {string} context.node Referencia de Node, del que dependen las herramientas.
 * @param {object} context.notices Cuaderno de avisos.
 * @returns {Promise<{ refs: Map<string, string>, components: object[], edges: string[][], missing: object[] }>}
 *   Referencia de cada ruta instalada y lo que aporta al inventario.
 */
export async function collectNpm({ lock, node, notices }) {
  const refs = new Map();
  const components = [];
  const edges = [];
  const missing = [];
  for (const [path, entry] of Object.entries(lock.packages)) {
    if (!(await isInstalled(path, entry))) continue;
    const name = entry.name ?? path.split("node_modules/").at(-1);
    const ref = `pkg:npm/${name.replace("@", "%40")}@${entry.version}`;
    const manifest = await readJson(`${path}/package.json`);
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
 * @param {Record<string, object>} packages Sección `packages` de `package-lock.json`.
 * @param {Map<string, string>} refs Referencia de cada ruta instalada.
 * @param {string} app Referencia del producto.
 * @returns {[string, (string | undefined)?][]} Aristas para {@link dependencyList}.
 */
export function npmEdges(packages, refs, app) {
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
    for (const name of names)
      edges.push([from, refs.get(resolveNpm(packages, path, name))]);
  }
  return edges;
}
