import { sha256 } from "../lib/hash.mjs";
import { TREE_SCOPE } from "./tree.mjs";

/**
 * Identificador estable del documento: mismo commit y destino, mismo número.
 * @param {string} revision Revisión de Git inventariada.
 * @param {string} host Destino de compilación.
 * @returns {string} URN con forma de UUID derivado de ambos.
 */
export function serialNumber(revision, host) {
  const serial = sha256(`${revision} ${host}`);
  return `urn:uuid:${serial.slice(0, 8)}-${serial.slice(8, 12)}-5${serial.slice(13, 16)}-8${serial.slice(17, 20)}-${serial.slice(20, 32)}`;
}

/**
 * Referencia del icono original dentro del producto.
 * @param {string} app Referencia del producto.
 * @returns {string} Valor de `bom-ref`.
 */
export const iconRef = (app) => `${app}#src-tauri/icons/source.svg`;

/**
 * Componente del icono original, obra del propio proyecto.
 * @param {object} product Identidad del producto (véase {@link buildBom}).
 * @param {string} hash SHA-256 del archivo del icono.
 * @returns {object} Componente de tipo archivo.
 */
export const iconComponent = (product, hash) => ({
  type: "file",
  "bom-ref": iconRef(product.app),
  ...product.project,
  name: "Icono original de SealedLines",
  version: product.version,
  purl: iconRef(product.app),
  scope: "required",
  hashes: [{ alg: "SHA-256", content: hash }],
  licenses: [{ expression: product.license }],
});

const toolComponent = (product) => ({
  type: "application",
  ...product.project,
  name: "sealedlines-inventory",
  version: product.version,
  description:
    "scripts/inventory.mjs: inventario a partir de cargo metadata, Cargo.lock y package-lock.json",
});

const productComponent = (product) => ({
  type: "application",
  "bom-ref": product.app,
  ...product.project,
  name: "SealedLines",
  version: product.version,
  purl: product.app,
  hashes: product.hashes,
  licenses: [{ expression: product.license }],
  properties: [
    {
      ...TREE_SCOPE,
      value: `${TREE_SCOPE.value} (src-tauri, sin lo generado)`,
    },
  ],
  externalReferences: [
    { type: "vcs", url: product.repository },
    { type: "security-contact", url: `${product.repository}/security/policy` },
    { type: "advisories", url: `${product.repository}/security/advisories` },
  ],
});

const metadataSection = (product, build) => ({
  timestamp: new Date(Number(build.epoch) * 1000).toISOString(),
  lifecycles: [{ phase: "build" }],
  tools: { components: [toolComponent(product)] },
  ...product.project,
  manufacturer: product.project.supplier,
  component: productComponent(product),
  properties: [
    { name: "sealedlines:revision", value: build.revision },
    { name: "sealedlines:target", value: build.host },
    {
      name: "sealedlines:scope",
      value:
        "Grafo de compilación de este destino, incluidos desarrollo y construcción; no prueba de redistribución de cada componente",
    },
  ],
});

/**
 * Documento CycloneDX 1.6 del inventario.
 * @param {object} inventory Datos ya recogidos.
 * @param {object} inventory.product Identidad del producto: `app` (referencia), `project`
 *   (proveedor y autores), `version`, `license`, `repository` y `hashes` de sus fuentes.
 * @param {{ revision: string, host: string, epoch: string | number }} inventory.build
 *   Revisión, destino y fecha de la compilación en segundos Unix.
 * @param {object[]} inventory.components Componentes sin repetir y ordenados.
 * @param {{ ref: string, dependsOn: string[] }[]} inventory.dependencies Grafo de dependencias.
 * @returns {object} Documento listo para serializar.
 */
export const buildBom = ({ product, build, components, dependencies }) => ({
  bomFormat: "CycloneDX",
  specVersion: "1.6",
  serialNumber: serialNumber(build.revision, build.host),
  version: 1,
  metadata: metadataSection(product, build),
  components,
  dependencies,
  // El inventario sale de los archivos de bloqueo y es completo para ellos,
  // pero no enumera las bibliotecas del sistema ni la vista web de la plataforma.
  compositions: [{ aggregate: "incomplete", assemblies: [product.app] }],
});

/**
 * Resumen de las licencias que quedan por revisar a mano.
 * @param {string} host Destino de compilación.
 * @param {object[]} components Componentes del inventario.
 * @param {object[]} missing Componentes sin declaración o sin texto de licencia.
 * @returns {{ target: string, components: number, missing: object[] }} Contenido de
 *   `license-review.json`.
 */
export const licenseReview = (host, components, missing) => ({
  target: host,
  components: components.length,
  missing,
});
