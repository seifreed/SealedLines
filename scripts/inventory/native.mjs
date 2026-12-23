import { need } from "./graph.mjs";

/**
 * @import { CargoPackage, Component, Edge, Phase } from "./types.mjs"
 */

/**
 * Datos de la compilación que hacen falta para situar las fuentes nativas.
 * @typedef {object} NativeContext
 * @property {Pick<CargoPackage, "id" | "name" | "version">[]} packages Paquetes de Cargo.
 * @property {Map<string, Phase>} phases Fase de cada paquete incluido.
 * @property {Map<string, string>} refs Referencia de cada paquete de Cargo.
 * @property {Map<string, string | undefined>} checksums Huellas de `Cargo.lock`.
 */

/**
 * Envoltorio localizado en el grafo, con las versiones nativas que declara.
 * @typedef {object} Wrapper
 * @property {string} name
 * @property {string} version
 * @property {string} ref
 * @property {string | undefined} checksum
 * @property {RegExpMatchArray} versions
 */

/**
 * Biblioteca nativa compilada desde las fuentes de un envoltorio.
 * @typedef {{ ref: string, name: string, version: string, license: string, supplier: string, url: string }} Native
 */

/**
 * Biblioteca nativa tal como se declara: nombre, licencia SPDX, proveedor y página.
 * @typedef {[name: string, license: string, supplier: string, url: string]} NativeEntry
 */

// Fuentes nativas que viajan dentro de un crate envoltorio: patrón que extrae sus versiones
// de la versión del envoltorio y, en ese orden, nombre, licencia SPDX, proveedor y página.
/** @type {{ wrapper: string, pattern: RegExp, natives: NativeEntry[] }[]} */
const NATIVE_SOURCES = [
  {
    wrapper: "sqlcipher-src",
    pattern: /sqlcipher-([0-9.]+)-sqlite-([0-9.]+)/,
    natives: [
      [
        "SQLCipher",
        "BSD-3-Clause",
        "Zetetic LLC",
        "https://www.zetetic.net/sqlcipher/",
      ],
      // La dedicatoria de SQLite al dominio público es la licencia SPDX «blessing».
      ["SQLite", "blessing", "SQLite Consortium", "https://www.sqlite.org/"],
    ],
  },
  {
    wrapper: "openssl-src",
    pattern: /\+([0-9.]+)/,
    natives: [
      [
        "OpenSSL",
        "Apache-2.0",
        "OpenSSL Software Foundation",
        "https://www.openssl.org/",
      ],
    ],
  },
];

// Las fuentes nativas viajan dentro del .crate del envoltorio: su huella es
// la de ese paquete, que es lo que realmente se descarga y se compila.
/**
 * @param {Native} native
 * @param {Wrapper} wrapper
 * @returns {Component}
 */
const nativeComponent = (native, wrapper) => ({
  type: "library",
  "bom-ref": native.ref,
  supplier: { name: native.supplier, url: [native.url] },
  name: native.name,
  version: native.version,
  purl: native.ref,
  scope: "required",
  hashes: [{ alg: "SHA-256", content: wrapper.checksum }],
  licenses: [{ license: { id: native.license } }],
  properties: [
    {
      name: "sealedlines:embedded-source",
      value: `${wrapper.name}@${wrapper.version}`,
    },
    {
      name: "sealedlines:hash-scope",
      value: "SHA-256 del .crate del envoltorio que contiene estas fuentes",
    },
  ],
  externalReferences: [{ type: "website", url: native.url }],
});

/**
 * @param {{ wrapper: string, pattern: RegExp }} source
 * @param {NativeContext} context
 * @returns {Wrapper}
 */
function wrapperOf(source, context) {
  const info = context.packages.find(
    (p) => p.name === source.wrapper && context.phases.has(p.id),
  );
  const versions = info?.version.match(source.pattern);
  if (!info || !versions)
    throw new Error(`Revisa la versión nativa de ${source.wrapper}`);
  return {
    name: info.name,
    version: info.version,
    ref: need(context.refs, info.id),
    checksum: context.checksums.get(`${info.name}@${info.version}`),
    versions,
  };
}

/**
 * Componentes de las bibliotecas nativas compiladas desde las fuentes de sus envoltorios.
 * @param {NativeContext} context Datos de la compilación.
 * @returns {{ components: Component[], edges: Edge[] }} Componentes y aristas del inventario.
 */
export function nativeComponents(context) {
  /** @type {Component[]} */
  const components = [];
  /** @type {Edge[]} */
  const edges = [];
  /** @type {Map<string, string>} */
  const refs = new Map();
  for (const source of NATIVE_SOURCES) {
    const wrapper = wrapperOf(source, context);
    for (const [index, native] of source.natives.entries()) {
      const [name, license, supplier, url] = native;
      const version = wrapper.versions[index + 1];
      if (version === undefined)
        throw new Error(`Revisa la versión de ${name} en ${wrapper.name}`);
      const ref = `pkg:generic/${name.toLowerCase()}@${version}`;
      refs.set(name, ref);
      edges.push([wrapper.ref, ref], [ref]);
      components.push(
        nativeComponent(
          { ref, name, version, license, supplier, url },
          wrapper,
        ),
      );
    }
  }
  // SQLCipher es SQLite con cifrado de páginas y delega la criptografía en OpenSSL.
  edges.push(
    [need(refs, "SQLCipher"), refs.get("SQLite")],
    [need(refs, "SQLCipher"), refs.get("OpenSSL")],
  );
  return { components, edges };
}
