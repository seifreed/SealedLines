import { readFile, readdir, writeFile, mkdir, stat } from "node:fs/promises";
import { dirname, join, relative } from "node:path";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";

const command = (name, args) => {
  const result = spawnSync(name, args, {
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
  });
  if (result.status !== 0)
    throw new Error(
      `No se pudo consultar ${name}: ${result.error ?? result.stderr}`,
    );
  return result.stdout.trim();
};
const host = command("rustc", ["-vV"])
  .split("\n")
  .find((line) => line.startsWith("host: "))
  .slice(6);
const metadata = JSON.parse(
  command("cargo", [
    "metadata",
    "--locked",
    "--format-version",
    "1",
    "--filter-platform",
    host,
  ]),
);
const root = metadata.packages.find((p) => p.name === "sealedlines");
const revision =
  process.env.SEALEDLINES_REVISION ?? command("git", ["rev-parse", "HEAD"]);
// Identificador del producto: el repositorio en la revisión compilada.
const repository = root.repository;
const slug = /github\.com\/([^/]+\/[^/]+?)(?:\.git)?$/.exec(repository)[1];
const APP = `pkg:github/${slug.toLowerCase()}@${revision}`;
const sha = (algorithm, data) =>
  createHash(algorithm).update(data).digest("hex");
// Huellas publicadas por los registros: Cargo.lock guarda el SHA-256 de cada
// .crate y package-lock.json la integridad SRI de cada tarball.
const crateChecksums = new Map(
  (await readFile("Cargo.lock", "utf8"))
    .split("[[package]]")
    .slice(1)
    .map((block) => [
      `${/^name = "(.+)"$/m.exec(block)[1]}@${/^version = "(.+)"$/m.exec(block)[1]}`,
      /^checksum = "([0-9a-f]{64})"$/m.exec(block)?.[1],
    ]),
);
const sri = (integrity) =>
  (integrity ?? "")
    .split(" ")
    .map((entry) => /^(sha(?:1|256|384|512))-(.+)$/.exec(entry))
    .filter(Boolean)
    .map(([, algorithm, value]) => ({
      alg: `SHA-${algorithm.slice(3)}`,
      content: Buffer.from(value, "base64").toString("hex"),
    }));
// Huella de un componente que no se distribuye como paquete: SHA-256 sobre la
// lista ordenada de «ruta relativa, SHA-256 del archivo» de su directorio.
async function treeHash(directory, skip = () => false) {
  const lines = [];
  async function walk(path) {
    for (const entry of (await readdir(path, { withFileTypes: true })).sort(
      (a, b) => (a.name < b.name ? -1 : 1),
    )) {
      const file = join(path, entry.name);
      if (skip(entry.name)) continue;
      if (entry.isDirectory()) await walk(file);
      else if (entry.isFile())
        lines.push(
          `${relative(directory, file).split("\\").join("/")} ${sha("sha256", await readFile(file))}`,
        );
    }
  }
  await walk(directory);
  return [{ alg: "SHA-256", content: sha("sha256", lines.join("\n")) }];
}
const TREE_SCOPE = {
  name: "sealedlines:hash-scope",
  value:
    "SHA-256 de la lista ordenada «ruta SHA-256» de los archivos del directorio de fuentes",
};
// Proveedor declarado por el propio paquete: su primer autor o, si no declara
// ninguno, la cuenta que aloja su repositorio. Nunca se inventa.
const person = (text) =>
  (typeof text === "string" ? text : (text?.name ?? ""))
    .replace(/<[^>]*>|\([^)]*\)/g, "")
    .trim();
const host_owner = (url) =>
  /^(?:git\+)?(?:https?|git|ssh):\/\/(?:git@)?(?:www\.)?[^/]+\/([^/]+)\//.exec(
    `${url ?? ""}/`,
  )?.[1];
const web = (url) =>
  (url ?? "")
    .replace(/^git\+/, "")
    .replace(/^git:\/\//, "https://")
    .replace(/^ssh:\/\/git@/, "https://")
    .replace(/\.git$/, "");
function provenance(authors, repositoryUrl) {
  const names = authors.map(person).filter(Boolean);
  const name = names[0] ?? host_owner(repositoryUrl);
  const url = /^https?:\/\//.test(web(repositoryUrl))
    ? web(repositoryUrl)
    : null;
  return {
    ...(name ? { supplier: { name, ...(url ? { url: [url] } : {}) } } : {}),
    ...(names.length ? { authors: names.map((n) => ({ name: n })) } : {}),
  };
}
// Expresiones antiguas de Cargo («MIT/Apache-2.0») en sintaxis SPDX.
const spdx = (expression) => expression.replace(/\s*\/\s*/g, " OR ");
const refs = new Map();
const edges = new Map();
const depend = (from, to) => {
  if (!edges.has(from)) edges.set(from, new Set());
  if (to && to !== from) edges.get(from).add(to);
};
const graph = new Map(metadata.resolve.nodes.map((n) => [n.id, n]));
const phases = new Map();
const rank = { runtime: 0, build: 1, development: 2 };
function visit(id, phase) {
  if (phases.has(id) && rank[phases.get(id)] <= rank[phase]) return;
  phases.set(id, phase);
  for (const dep of graph.get(id)?.deps ?? []) {
    for (const kind of dep.dep_kinds) {
      visit(
        dep.pkg,
        kind.kind === "dev"
          ? "development"
          : kind.kind === "build" && phase === "runtime"
            ? "build"
            : phase,
      );
    }
  }
}
visit(root.id, "runtime");
const components = [],
  missing = [],
  licenseTexts = new Map();
const supplements = JSON.parse(
  await readFile("docs/third-party/sources.json", "utf8"),
);
async function supplemental(ref, component) {
  const sources = supplements[ref] ?? [];
  for (const source of sources) {
    const text = await readFile(join("docs/third-party", source.file), "utf8");
    const hash = createHash("sha256").update(text).digest("hex");
    if (hash !== source.sha256)
      throw new Error(`Aviso modificado: ${source.file}`);
    const value = licenseTexts.get(hash) ?? { text, components: [] };
    value.components.push(`${component}: ${source.url}`);
    licenseTexts.set(hash, value);
  }
  return sources.length;
}
async function notices(directory, component, native = false) {
  const found = [];
  async function scan(path, depth) {
    // Solo se tolera la carpeta ausente; cualquier otro fallo de lectura debe verse.
    for (const entry of await readdir(path, { withFileTypes: true }).catch(
      (error) => {
        if (error.code === "ENOENT") return [];
        throw error;
      },
    )) {
      const file = join(path, entry.name);
      if (
        entry.isFile() &&
        /^(licen[cs]e|copying|notice|third[-_]party[-_]licen[cs]e)([._-].*)?$/i.test(
          entry.name,
        )
      ) {
        const text = await readFile(file, "utf8");
        const hash = createHash("sha256").update(text).digest("hex");
        const value = licenseTexts.get(hash) ?? { text, components: [] };
        value.components.push(`${component}: ${relative(directory, file)}`);
        licenseTexts.set(hash, value);
        found.push(file);
      } else if (entry.isDirectory() && native && depth < 4)
        await scan(file, depth + 1);
    }
  }
  await scan(directory, 0);
  return found.length;
}
// Las dos cadenas de herramientas forman parte de lo que se compila: cada crate
// se compila y enlaza con el Rust fijado y cada herramienta npm se ejecuta con
// el Node en uso. La huella es la del ejecutable realmente utilizado.
const rustVersion = /^release: (.+)$/m.exec(command("rustc", ["-vV"]))[1];
const RUST = `pkg:generic/rust@${rustVersion}`;
const NODE = `pkg:generic/node@${process.versions.node}`;
const TOOL_SCOPE = {
  name: "sealedlines:hash-scope",
  value: "SHA-256 del ejecutable usado en esta compilación",
};
depend(RUST);
depend(NODE);
components.push(
  {
    type: "application",
    "bom-ref": RUST,
    supplier: {
      name: "The Rust Project Developers",
      url: ["https://www.rust-lang.org/"],
    },
    name: "rust",
    version: rustVersion,
    description:
      "Compilador y biblioteca estándar con los que se compilan y enlazan todos los crates",
    purl: RUST,
    scope: "required",
    hashes: [
      {
        alg: "SHA-256",
        content: sha(
          "sha256",
          await readFile(
            join(
              command("rustc", ["--print", "sysroot"]),
              "bin",
              process.platform === "win32" ? "rustc.exe" : "rustc",
            ),
          ),
        ),
      },
    ],
    licenses: [{ expression: "MIT OR Apache-2.0" }],
    properties: [
      { name: "sealedlines:phase", value: "build" },
      { name: "sealedlines:target", value: host },
      TOOL_SCOPE,
    ],
    externalReferences: [
      { type: "vcs", url: "https://github.com/rust-lang/rust" },
      { type: "website", url: "https://www.rust-lang.org/" },
    ],
  },
  {
    type: "platform",
    "bom-ref": NODE,
    supplier: { name: "OpenJS Foundation", url: ["https://nodejs.org/"] },
    name: "node",
    version: process.versions.node,
    description:
      "Entorno con el que se ejecutan las herramientas de compilación de la interfaz",
    purl: NODE,
    scope: "optional",
    hashes: [
      {
        alg: "SHA-256",
        content: sha("sha256", await readFile(process.execPath)),
      },
    ],
    licenses: [{ expression: "MIT" }],
    properties: [
      { name: "sealedlines:phase", value: "development" },
      TOOL_SCOPE,
    ],
    externalReferences: [
      { type: "vcs", url: "https://github.com/nodejs/node" },
      { type: "website", url: "https://nodejs.org/" },
    ],
  },
);
const included = metadata.packages.filter((p) => phases.has(p.id));
for (const p of included)
  refs.set(
    p.id,
    p.id === root.id
      ? APP
      : p.source
        ? `pkg:cargo/${p.name}@${p.version}`
        : `${APP}#${relative(".", dirname(p.manifest_path)).split("\\").join("/")}`,
  );
for (const p of included) {
  const ref = refs.get(p.id);
  const phase = phases.get(p.id);
  depend(ref, RUST);
  for (const dep of graph.get(p.id).deps)
    if (refs.has(dep.pkg)) depend(ref, refs.get(dep.pkg));
  const checksum = crateChecksums.get(`${p.name}@${p.version}`);
  if (p.id !== root.id)
    components.push({
      type: "library",
      "bom-ref": ref,
      ...provenance(p.authors ?? [], p.repository),
      name: p.name,
      version: p.version,
      ...(p.description ? { description: p.description.trim() } : {}),
      purl: ref,
      scope: phase === "runtime" ? "required" : "optional",
      hashes: checksum
        ? [{ alg: "SHA-256", content: checksum }]
        : await treeHash(dirname(p.manifest_path), (name) => name === "target"),
      licenses: p.license ? [{ expression: spdx(p.license) }] : [],
      properties: [
        { name: "sealedlines:phase", value: phase },
        ...(checksum ? [] : [TREE_SCOPE]),
      ],
      externalReferences: [
        ...(p.repository ? [{ type: "vcs", url: web(p.repository) }] : []),
        ...(p.source
          ? [
              {
                type: "distribution",
                url: `https://crates.io/api/v1/crates/${p.name}/${p.version}/download`,
              },
            ]
          : []),
      ],
    });
  const count =
    (await notices(
      p.source ? dirname(p.manifest_path) : ".",
      `${p.name}@${p.version}`,
      ["openssl-src", "sqlcipher-src"].includes(p.name),
    )) + (await supplemental(ref, `${p.name}@${p.version}`));
  if (!p.license || !count)
    missing.push({
      name: p.name,
      version: p.version,
      phase,
      reason: !p.license
        ? "sin expresión declarada"
        : "sin texto de licencia incluido en el paquete",
    });
}
const lock = JSON.parse(await readFile("package-lock.json", "utf8"));
for (const [path, p] of Object.entries(lock.packages)) {
  if (!path) continue;
  if (p.os && !p.os.includes(process.platform)) continue;
  if (p.cpu && !p.cpu.includes(process.arch)) continue;
  if (p.optional && !(await stat(path).catch(() => null))?.isDirectory())
    continue;
  const name = p.name ?? path.split("node_modules/").at(-1);
  const ref = `pkg:npm/${name.replace("@", "%40")}@${p.version}`;
  const phase = p.dev ? "development" : "runtime";
  const manifest = JSON.parse(await readFile(`${path}/package.json`, "utf8"));
  const source =
    typeof manifest.repository === "string"
      ? manifest.repository
      : manifest.repository?.url;
  const upstream = !source
    ? null
    : /^(https?|git|ssh|git\+)/.test(source)
      ? source
      : `https://github.com/${source.replace(/^github:/, "")}`;
  refs.set(path, ref);
  components.push({
    type: "library",
    "bom-ref": ref,
    ...provenance(
      [manifest.author, ...(manifest.maintainers ?? [])].filter(Boolean),
      upstream,
    ),
    name,
    version: p.version,
    ...(manifest.description
      ? { description: manifest.description.trim() }
      : {}),
    purl: ref,
    scope: p.dev ? "optional" : "required",
    hashes: sri(p.integrity),
    licenses: p.license ? [{ expression: spdx(p.license) }] : [],
    properties: [{ name: "sealedlines:phase", value: phase }],
    externalReferences: [
      ...(/^https?:\/\//.test(web(upstream))
        ? [{ type: "vcs", url: web(upstream) }]
        : []),
      ...(p.resolved ? [{ type: "distribution", url: p.resolved }] : []),
    ],
  });
  // Lo que se ejecuta con Node durante la compilación depende de ese entorno;
  // las bibliotecas que viajan a la ventana (dependencias de ejecución) no.
  if (p.dev) depend(ref, NODE);
  let count =
    (await notices(path, `${name}@${p.version}`)) +
    (await supplemental(ref, `${name}@${p.version}`));
  const provider = name.startsWith("@tauri-apps/cli-")
    ? "@tauri-apps/cli"
    : name.startsWith("@rolldown/binding-")
      ? "rolldown"
      : null;
  if (!count && provider) {
    const parent = `node_modules/${provider}`;
    const parentPackage = JSON.parse(
      await readFile(`${parent}/package.json`, "utf8"),
    );
    if (parentPackage.version !== p.version)
      throw new Error(`Versión de avisos distinta: ${name}`);
    count = await notices(
      parent,
      `${name}@${p.version} (avisos del proveedor ${provider})`,
    );
  }
  if (!p.license || !count)
    missing.push({
      name,
      version: p.version,
      phase,
      reason: "declaración o texto de licencia no disponible en la instalación",
    });
}
const native = new Map();
for (const [wrapper, pattern, natives] of [
  [
    "sqlcipher-src",
    /sqlcipher-([0-9.]+)-sqlite-([0-9.]+)/,
    [
      [
        "SQLCipher",
        "BSD-3-Clause",
        "Zetetic LLC",
        "https://www.zetetic.net/sqlcipher/",
      ],
      // La dedicatoria de SQLite al dominio público es la licencia SPDX «blessing».
      ["SQLite", "blessing", "SQLite Consortium", "https://www.sqlite.org/"],
    ],
  ],
  [
    "openssl-src",
    /\+([0-9.]+)/,
    [
      [
        "OpenSSL",
        "Apache-2.0",
        "OpenSSL Software Foundation",
        "https://www.openssl.org/",
      ],
    ],
  ],
]) {
  const packageInfo = metadata.packages.find(
    (p) => p.name === wrapper && phases.has(p.id),
  );
  const versions = packageInfo?.version.match(pattern);
  if (!versions) throw new Error(`Revisa la versión nativa de ${wrapper}`);
  // Las fuentes nativas viajan dentro del .crate del envoltorio: su huella es
  // la de ese paquete, que es lo que realmente se descarga y se compila.
  for (const [index, [name, license, supplier, url]] of natives.entries()) {
    const ref = `pkg:generic/${name.toLowerCase()}@${versions[index + 1]}`;
    depend(refs.get(packageInfo.id), ref);
    depend(ref);
    native.set(name, ref);
    components.push({
      type: "library",
      "bom-ref": ref,
      supplier: { name: supplier, url: [url] },
      name,
      version: versions[index + 1],
      purl: ref,
      scope: "required",
      hashes: [
        {
          alg: "SHA-256",
          content: crateChecksums.get(
            `${packageInfo.name}@${packageInfo.version}`,
          ),
        },
      ],
      licenses: [{ license: { id: license } }],
      properties: [
        {
          name: "sealedlines:embedded-source",
          value: `${wrapper}@${packageInfo.version}`,
        },
        {
          name: "sealedlines:hash-scope",
          value: "SHA-256 del .crate del envoltorio que contiene estas fuentes",
        },
      ],
      externalReferences: [{ type: "website", url }],
    });
  }
}
// SQLCipher es SQLite con cifrado de páginas y delega la criptografía en OpenSSL.
depend(native.get("SQLCipher"), native.get("SQLite"));
depend(native.get("SQLCipher"), native.get("OpenSSL"));
const project = provenance(root.authors, repository);
// Contacto del proyecto: el correo que declara el autor en Cargo.toml.
const contact = /<([^>]+@[^>]+)>/.exec(root.authors[0] ?? "")?.[1];
if (contact) {
  project.authors[0].email = contact;
  project.supplier.contact = [{ name: project.supplier.name, email: contact }];
}
const ICON = `${APP}#src-tauri/icons/source.svg`;
depend(APP, ICON);
depend(ICON);
components.push({
  type: "file",
  "bom-ref": ICON,
  ...project,
  name: "Icono original de SealedLines",
  version: root.version,
  purl: ICON,
  scope: "required",
  hashes: [
    {
      alg: "SHA-256",
      content: sha("sha256", await readFile("src-tauri/icons/source.svg")),
    },
  ],
  licenses: [{ expression: root.license }],
});
// Dependencias npm: cada nombre se resuelve como lo hace Node, subiendo por
// los node_modules anidados. La aplicación depende de las declaradas en la raíz.
function resolveNpm(from, name) {
  for (let base = from; ;) {
    const candidate = `${base ? `${base}/` : ""}node_modules/${name}`;
    if (lock.packages[candidate]) return candidate;
    if (!base) return null;
    const cut = base.lastIndexOf("/node_modules/");
    base = cut < 0 ? "" : base.slice(0, cut);
  }
}
for (const [path, p] of Object.entries(lock.packages)) {
  const from = path ? refs.get(path) : APP;
  if (!from) continue;
  depend(from);
  for (const name of Object.keys({
    ...p.dependencies,
    ...p.optionalDependencies,
    ...(path ? {} : p.devDependencies),
  }))
    depend(from, refs.get(resolveNpm(path, name)));
}
const unique = [
  ...new Map(components.map((c) => [c["bom-ref"], c])).values(),
].sort((a, b) => a["bom-ref"].localeCompare(b["bom-ref"]));
const epoch =
  process.env.SOURCE_DATE_EPOCH ??
  command("git", ["show", "-s", "--format=%ct", "HEAD"]);
await mkdir("artifacts", { recursive: true });
// Identificador estable del documento: mismo commit y destino, mismo número.
const serial = sha("sha256", `${revision} ${host}`);
const bom = {
  bomFormat: "CycloneDX",
  specVersion: "1.6",
  serialNumber: `urn:uuid:${serial.slice(0, 8)}-${serial.slice(8, 12)}-5${serial.slice(13, 16)}-8${serial.slice(17, 20)}-${serial.slice(20, 32)}`,
  version: 1,
  metadata: {
    timestamp: new Date(Number(epoch) * 1000).toISOString(),
    lifecycles: [{ phase: "build" }],
    tools: {
      components: [
        {
          type: "application",
          ...project,
          name: "sealedlines-inventory",
          version: root.version,
          description:
            "scripts/inventory.mjs: inventario a partir de cargo metadata, Cargo.lock y package-lock.json",
        },
      ],
    },
    ...project,
    manufacturer: project.supplier,
    component: {
      type: "application",
      "bom-ref": APP,
      ...project,
      name: "SealedLines",
      version: root.version,
      purl: APP,
      hashes: await treeHash(dirname(root.manifest_path), (name) =>
        ["target", "gen"].includes(name),
      ),
      licenses: [{ expression: root.license }],
      properties: [
        {
          ...TREE_SCOPE,
          value: `${TREE_SCOPE.value} (src-tauri, sin lo generado)`,
        },
      ],
      externalReferences: [
        { type: "vcs", url: repository },
        { type: "security-contact", url: `${repository}/security/policy` },
        { type: "advisories", url: `${repository}/security/advisories` },
      ],
    },
    properties: [
      { name: "sealedlines:revision", value: revision },
      { name: "sealedlines:target", value: host },
      {
        name: "sealedlines:scope",
        value:
          "Grafo de compilación de este destino, incluidos desarrollo y construcción; no prueba de redistribución de cada componente",
      },
    ],
  },
  components: unique,
  dependencies: [...edges]
    .map(([ref, dependsOn]) => ({ ref, dependsOn: [...dependsOn].sort() }))
    .sort((a, b) => a.ref.localeCompare(b.ref)),
  // El inventario sale de los archivos de bloqueo y es completo para ellos,
  // pero no enumera las bibliotecas del sistema ni la vista web de la plataforma.
  compositions: [{ aggregate: "incomplete", assemblies: [APP] }],
};
await writeFile("artifacts/SBOM.cdx.json", JSON.stringify(bom, null, 2) + "\n");
await writeFile(
  "artifacts/license-review.json",
  JSON.stringify(
    { target: host, components: unique.length, missing },
    null,
    2,
  ) + "\n",
);
const sections = [...licenseTexts.values()]
  .map((v) => ({ text: v.text, components: [...new Set(v.components)].sort() }))
  .sort((a, b) => a.components[0].localeCompare(b.components[0]));
await writeFile(
  "artifacts/THIRD_PARTY_LICENSES.txt",
  "SealedLines · Avisos y licencias de dependencias\nSe incluyen también componentes de desarrollo y compilación. Consulte el inventario de este destino.\n\n" +
    sections
      .map(
        (v) =>
          `${"=".repeat(72)}\n${v.components.join("\n")}\n${"=".repeat(72)}\n${v.text}`,
      )
      .join("\n\n"),
);
console.log(
  `Inventario ${host}: ${unique.length} componentes; ${missing.length} declaraciones/textos pendientes de revisión. No contiene rutas personales.`,
);
