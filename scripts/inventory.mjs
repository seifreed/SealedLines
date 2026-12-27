import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname } from "node:path";
import { sha256 } from "./lib/hash.mjs";
import {
  field,
  formatJson,
  isRecord,
  parseJson,
  requireLists,
} from "./lib/json.mjs";
import { capture } from "./lib/process.mjs";
import { collectCrates } from "./inventory/cargo.mjs";
import {
  buildBom,
  iconComponent,
  iconRef,
  licenseReview,
} from "./inventory/document.mjs";
import {
  buildPhases,
  dependencyList,
  uniqueComponents,
} from "./inventory/graph.mjs";
import { nativeComponents } from "./inventory/native.mjs";
import { openNotices, renderThirdParty } from "./inventory/notices.mjs";
import { collectNpm, npmEdges } from "./inventory/npm.mjs";
import { parseCrateChecksums, repositorySlug } from "./inventory/parse.mjs";
import { projectIdentity } from "./inventory/provenance.mjs";
import { readToolchain, toolComponents } from "./inventory/toolchain.mjs";
import { treeHash } from "./inventory/tree.mjs";
import { rejects } from "./lib/options.mjs";

/**
 * @import { CargoMetadata, NpmLock, Product, RootPackage } from "./inventory/types.mjs"
 */

const ICON = "src-tauri/icons/source.svg";
const LOCK = "package-lock.json";

/**
 * Lee el archivo de bloqueo de npm; uno ilegible o sin su sección `packages` falla aquí,
 * nombrando el archivo, y no más adelante con un error sin contexto.
 * @returns {Promise<NpmLock>}
 */
async function readLock() {
  const lock = parseJson(await readFile(LOCK, "utf8"), LOCK);
  if (!isRecord(field(lock, "packages")))
    throw new Error(`${LOCK}: falta la sección «packages»`);
  return /** @type {NpmLock} */ (lock);
}

/**
 * @param {string} host
 * @returns {{ metadata: CargoMetadata, root: RootPackage }}
 */
function cargoMetadata(host) {
  const output = capture(
    "cargo",
    [
      "metadata",
      "--locked",
      "--format-version",
      "1",
      "--filter-platform",
      host,
    ],
    { maxBuffer: 64 * 1024 * 1024 },
  );
  const read = requireLists(
    parseJson(output, "cargo metadata"),
    "cargo metadata",
    [["packages"], ["resolve", "nodes"]],
  );
  const metadata = /** @type {CargoMetadata} */ (/** @type {unknown} */ (read));
  const root = metadata.packages.find((p) => p.name === "sealedlines");
  if (!root) throw new Error("No se encontró el paquete sealedlines");
  // El paquete del producto declara autores, repositorio y licencia en Cargo.toml.
  return { metadata, root: /** @type {RootPackage} */ (root) };
}

// Identidad del producto: el repositorio en la revisión compilada.
/**
 * @param {RootPackage} root
 * @param {string} revision
 * @returns {Promise<Product>}
 */
async function describeProduct(root, revision) {
  const slug = repositorySlug(root.repository);
  return {
    app: `pkg:github/${slug.toLowerCase()}@${revision}`,
    project: projectIdentity(root),
    version: root.version,
    license: root.license,
    repository: root.repository,
    hashes: await treeHash(dirname(root.manifest_path), (name) =>
      ["target", "gen"].includes(name),
    ),
  };
}

// Recogida de datos: cadenas de herramientas, grafo de Cargo, paquetes npm y avisos.
async function collect() {
  const toolchain = await readToolchain();
  const { metadata, root } = cargoMetadata(toolchain.host);
  // Una variable declarada vacía (`VAR=`) cuenta como no declarada, igual que en `package.mjs`:
  // una revisión o una fecha vacías no describen nada.
  const revision =
    process.env.SEALEDLINES_REVISION || capture("git", ["rev-parse", "HEAD"]);
  const product = await describeProduct(root, revision);
  const phases = buildPhases(metadata.resolve.nodes, root.id);
  const checksums = parseCrateChecksums(await readFile("Cargo.lock", "utf8"));
  const notices = await openNotices();
  const tools = toolComponents(toolchain);
  const crates = await collectCrates({
    metadata,
    rootId: root.id,
    app: product.app,
    rust: tools.refs.rust,
    phases,
    checksums,
    notices,
  });
  const lock = await readLock();
  const npm = await collectNpm({ lock, node: tools.refs.node, notices });
  const native = nativeComponents({
    packages: metadata.packages,
    phases,
    refs: crates.refs,
    checksums,
  });
  const epoch =
    process.env.SOURCE_DATE_EPOCH ||
    capture("git", ["show", "-s", "--format=%ct", "HEAD"]);
  return {
    product,
    build: { revision, host: toolchain.host, epoch },
    parts: { tools, crates, npm, native },
    lock,
    icon: sha256(await readFile(ICON)),
    texts: notices.texts,
  };
}

// Construcción de los tres documentos a partir de lo recogido, sin entrada ni salida.
/** @param {Awaited<ReturnType<typeof collect>>} collected */
function assemble({ product, build, parts, lock, icon, texts }) {
  const { tools, crates, npm, native } = parts;
  const components = uniqueComponents([
    ...tools.components,
    ...crates.components,
    ...npm.components,
    ...native.components,
    iconComponent(product, icon),
  ]);
  const dependencies = dependencyList([
    ...tools.edges,
    ...crates.edges,
    ...npm.edges,
    ...native.edges,
    [product.app, iconRef(product.app)],
    [iconRef(product.app)],
    ...npmEdges(lock.packages, npm.refs, product.app),
  ]);
  const missing = [...crates.missing, ...npm.missing];
  return {
    bom: buildBom({ product, build, components, dependencies }),
    review: licenseReview(build.host, components, missing),
    licenses: renderThirdParty(texts),
  };
}

/**
 * Genera en `artifacts/` el inventario CycloneDX, la revisión de licencias y los avisos de
 * terceros del destino actual.
 * @param {string[]} args Argumentos de la línea de órdenes; no admite ninguno.
 * @returns {Promise<number>} Código de salida.
 */
export async function main(args) {
  if (rejects(args, [], "inventory.mjs")) return 2;
  const { bom, review, licenses } = assemble(await collect());
  await mkdir("artifacts", { recursive: true });
  await writeFile("artifacts/SBOM.cdx.json", formatJson(bom));
  await writeFile("artifacts/license-review.json", formatJson(review));
  await writeFile("artifacts/THIRD_PARTY_LICENSES.txt", licenses);
  console.log(
    `Inventario ${review.target}: ${review.components} componentes; ${review.missing.length} declaraciones/textos pendientes de revisión. No contiene rutas personales.`,
  );
  return 0;
}

if (import.meta.main) process.exitCode = await main(process.argv.slice(2));
