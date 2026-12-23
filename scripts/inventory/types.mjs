// Tipos de datos del inventario. Describen lo que devuelven `cargo metadata`, los archivos
// de bloqueo y los manifiestos instalados; este módulo no contiene código.

/**
 * Fase más temprana en la que interviene un paquete.
 * @typedef {"runtime" | "build" | "development"} Phase
 */

/**
 * Huella CycloneDX.
 * @typedef {{ alg: string, content: string }} Hash
 */

/**
 * Componente CycloneDX: siempre lleva referencia; el resto depende de su tipo.
 * @typedef {{ "bom-ref": string, [field: string]: unknown }} Component
 */

/**
 * Arista `[origen, destino]`; sin destino declara el componente sin dependencias.
 * @typedef {[string, (string | undefined)?]} Edge
 */

/**
 * Componente cuya licencia queda por revisar a mano.
 * @typedef {{ name: string, version: string, phase: Phase | undefined, reason: string }} Pending
 */

/**
 * Lo que una fuente aporta al inventario.
 * @typedef {object} Contribution
 * @property {Map<string, string>} refs Referencia de cada paquete.
 * @property {Component[]} components
 * @property {Edge[]} edges
 * @property {Pending[]} missing
 */

/**
 * Autor declarado por un paquete: texto u objeto de npm.
 * @typedef {string | { name?: string }} Author
 */

/**
 * Proveedor y autores de un componente; se omiten los que no constan.
 * @typedef {object} Provenance
 * @property {{ name: string, url?: string[], contact?: { name: string, email: string }[] }} [supplier]
 * @property {{ name: string, email?: string }[]} [authors]
 */

/**
 * Paquete de `cargo metadata`.
 * @typedef {object} CargoPackage
 * @property {string} id
 * @property {string} name
 * @property {string} version
 * @property {string | null} source Registro de origen; nulo en los paquetes locales.
 * @property {string} manifest_path
 * @property {string[]} [authors]
 * @property {string | null} [repository]
 * @property {string | null} [description]
 * @property {string | null} [license]
 */

/**
 * Paquete raíz, que declara autores, repositorio y licencia.
 * @typedef {CargoPackage & { authors: string[], repository: string, license: string }} RootPackage
 */

/**
 * Nodo de `resolve` en `cargo metadata`.
 * @typedef {{ id: string, deps: { pkg: string, dep_kinds: { kind: string | null }[] }[] }} CargoNode
 */

/**
 * Salida de `cargo metadata`.
 * @typedef {{ packages: CargoPackage[], resolve: { nodes: CargoNode[] } }} CargoMetadata
 */

/**
 * Entrada de la sección `packages` de `package-lock.json`.
 * @typedef {object} NpmEntry
 * @property {string} [name]
 * @property {string} version
 * @property {boolean} [dev]
 * @property {boolean} [optional]
 * @property {string[]} [os]
 * @property {string[]} [cpu]
 * @property {string} [integrity]
 * @property {string} [license]
 * @property {string} [resolved]
 * @property {Record<string, string>} [dependencies]
 * @property {Record<string, string>} [optionalDependencies]
 * @property {Record<string, string>} [devDependencies]
 */

/**
 * `package-lock.json`.
 * @typedef {{ packages: Record<string, NpmEntry> }} NpmLock
 */

/**
 * `package.json` de un paquete instalado.
 * @typedef {object} NpmManifest
 * @property {Author} [author]
 * @property {Author[]} [maintainers]
 * @property {string} [description]
 * @property {string | { url?: string }} [repository]
 */

/**
 * Aviso suplementario declarado en `docs/third-party/sources.json`.
 * @typedef {{ file: string, sha256: string, url: string }} NoticeSource
 */

/**
 * Textos de licencia por huella, con los componentes que los traen.
 * @typedef {Map<string, { text: string, components: string[] }>} NoticeTexts
 */

/**
 * Cuaderno donde se acumulan los textos de licencia de la compilación.
 * @typedef {{ texts: NoticeTexts, supplements: Record<string, NoticeSource[]> }} Notices
 */

/**
 * Cadenas de herramientas en uso.
 * @typedef {object} Toolchain
 * @property {string} host Destino de compilación.
 * @property {{ version: string, sha256: string }} rust
 * @property {{ version: string, sha256: string }} node
 */

/**
 * Identidad del producto inventariado.
 * @typedef {object} Product
 * @property {string} app Referencia del producto.
 * @property {Provenance} project Proveedor y autores.
 * @property {string} version
 * @property {string} license
 * @property {string} repository
 * @property {Hash[]} hashes Huella de sus fuentes.
 */

/**
 * Compilación inventariada: revisión, destino y fecha en segundos Unix.
 * @typedef {{ revision: string, host: string, epoch: string | number }} Build
 */

export {};
