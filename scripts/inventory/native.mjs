// Fuentes nativas que viajan dentro de un crate envoltorio: patrón que extrae sus versiones
// de la versión del envoltorio y, en ese orden, nombre, licencia SPDX, proveedor y página.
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

function wrapperOf(source, context) {
  const info = context.packages.find(
    (p) => p.name === source.wrapper && context.phases.has(p.id),
  );
  const versions = info?.version.match(source.pattern);
  if (!versions)
    throw new Error(`Revisa la versión nativa de ${source.wrapper}`);
  return {
    name: info.name,
    version: info.version,
    ref: context.refs.get(info.id),
    checksum: context.checksums.get(`${info.name}@${info.version}`),
    versions,
  };
}

/**
 * Componentes de las bibliotecas nativas compiladas desde las fuentes de sus envoltorios.
 * @param {object} context Datos de la compilación.
 * @param {{ id: string, name: string, version: string }[]} context.packages Paquetes de Cargo.
 * @param {Map<string, string>} context.phases Fase de cada paquete incluido.
 * @param {Map<string, string>} context.refs Referencia de cada paquete de Cargo.
 * @param {Map<string, string | undefined>} context.checksums Huellas de `Cargo.lock`.
 * @returns {{ components: object[], edges: string[][] }} Componentes y aristas del inventario.
 */
export function nativeComponents(context) {
  const components = [];
  const edges = [];
  const refs = new Map();
  for (const source of NATIVE_SOURCES) {
    const wrapper = wrapperOf(source, context);
    for (const [index, native] of source.natives.entries()) {
      const [name, license, supplier, url] = native;
      const version = wrapper.versions[index + 1];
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
    [refs.get("SQLCipher"), refs.get("SQLite")],
    [refs.get("SQLCipher"), refs.get("OpenSSL")],
  );
  return { components, edges };
}
