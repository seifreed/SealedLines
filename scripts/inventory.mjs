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
for (const p of metadata.packages.filter((p) => phases.has(p.id))) {
  const ref = p.source
    ? `pkg:cargo/${p.name}@${p.version}`
    : `pkg:generic/${p.name}@${p.version}`;
  const phase = phases.get(p.id);
  components.push({
    type: p.name === "sealedlines" ? "application" : "library",
    "bom-ref": ref,
    name: p.name,
    version: p.version,
    purl: ref,
    scope: phase === "runtime" ? "required" : "optional",
    licenses: p.license ? [{ expression: p.license }] : [],
    properties: [{ name: "sealedlines:phase", value: phase }],
    externalReferences: p.repository
      ? [{ type: "vcs", url: p.repository }]
      : [],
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
  components.push({
    type: "library",
    "bom-ref": ref,
    name,
    version: p.version,
    purl: ref,
    scope: p.dev ? "optional" : "required",
    licenses: p.license ? [{ expression: p.license }] : [],
    properties: [{ name: "sealedlines:phase", value: phase }],
  });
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
for (const [wrapper, pattern, natives] of [
  [
    "sqlcipher-src",
    /sqlcipher-([0-9.]+)-sqlite-([0-9.]+)/,
    [
      ["SQLCipher", "BSD-3-Clause"],
      ["SQLite", null],
    ],
  ],
  ["openssl-src", /\+([0-9.]+)/, [["OpenSSL", "Apache-2.0"]]],
]) {
  const packageInfo = metadata.packages.find(
    (p) => p.name === wrapper && phases.has(p.id),
  );
  const versions = packageInfo?.version.match(pattern);
  if (!versions) throw new Error(`Revisa la versión nativa de ${wrapper}`);
  natives.forEach(([name, license], index) =>
    components.push({
      type: "library",
      name,
      version: versions[index + 1],
      "bom-ref": `pkg:generic/${name.toLowerCase()}@${versions[index + 1]}`,
      purl: `pkg:generic/${name.toLowerCase()}@${versions[index + 1]}`,
      scope: "required",
      licenses: license
        ? [{ expression: license }]
        : [{ license: { name: "Dominio público (SQLite)" } }],
      properties: [
        {
          name: "sealedlines:embedded-source",
          value: `${wrapper}@${packageInfo.version}`,
        },
      ],
    }),
  );
}
components.push({
  type: "file",
  name: "Icono original de SealedLines",
  "bom-ref": "sealedlines:icon",
  hashes: [
    {
      alg: "SHA-256",
      content: createHash("sha256")
        .update(await readFile("src-tauri/icons/source.svg"))
        .digest("hex"),
    },
  ],
  licenses: [{ expression: "MIT" }],
});
const unique = [
  ...new Map(components.map((c) => [c["bom-ref"], c])).values(),
].sort((a, b) => a["bom-ref"].localeCompare(b["bom-ref"]));
const revision =
  process.env.SEALEDLINES_REVISION ?? command("git", ["rev-parse", "HEAD"]);
const epoch =
  process.env.SOURCE_DATE_EPOCH ??
  command("git", ["show", "-s", "--format=%ct", "HEAD"]);
await mkdir("artifacts", { recursive: true });
const bom = {
  bomFormat: "CycloneDX",
  specVersion: "1.6",
  version: 1,
  metadata: {
    timestamp: new Date(Number(epoch) * 1000).toISOString(),
    component: {
      type: "application",
      name: "SealedLines",
      version: root.version,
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
