import assert from "node:assert/strict";
import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { run } from "./lib/process.mjs";
import { controlled, main } from "./outdated.mjs";

/**
 * Crea un repositorio con los tres `package.json` y lo borra al terminar.
 * @param {Record<string, object>} manifests Manifiesto de cada carpeta.
 * @param {(root: string) => Promise<void>} check
 */
async function withManifests(manifests, check) {
  const root = await mkdtemp(join(tmpdir(), "sealedlines-outdated-test-"));
  try {
    for (const [directory, manifest] of Object.entries(manifests)) {
      await mkdir(join(root, directory), { recursive: true });
      await writeFile(
        join(root, directory, "package.json"),
        JSON.stringify(manifest),
      );
    }
    await check(root);
  } finally {
    await rm(root, { recursive: true });
  }
}

const LINT = {
  devDependencies: {
    "@eslint/js": "~9.39.5",
    eslint: "~9.39.5",
    typescript: "~6.0.3",
  },
};

test("tres manifiestos con versiones exactas y coincidentes cumplen sin consultar el registro", async () => {
  await withManifests(
    {
      ".": {
        dependencies: { ajv: "8.20.0" },
        devDependencies: { vite: "8.4.5" },
      },
      verify: { dependencies: { ajv: "8.20.0" } },
      lint: LINT,
    },
    async (root) => {
      assert.deepEqual(await controlled(root), []);
    },
  );
});

test("un rango, una retención suelta y una versión distinta en verify incumplen", async () => {
  await withManifests(
    {
      ".": { dependencies: { ajv: "^8.20.0", jose: "6.3.1" } },
      verify: { dependencies: { ajv: "8.19.0", jose: "6.3.1" } },
      lint: { devDependencies: { eslint: "9.39.5", typescript: "~6.0.3" } },
    },
    async (root) => {
      assert.deepEqual(await controlled(root), [
        "raíz: ajv: ^8.20.0 no es una versión exacta",
        "lint: eslint: retenido, debe fijar su línea con ~x.y.z",
        "lint: @eslint/js: retenido sin ser una dependencia",
        "raíz y verify: ajv: ^8.20.0 y 8.19.0",
      ]);
    },
  );
});

test("sin un manifiesto la revisión falla en lugar de darlo por bueno", async () => {
  await withManifests({ ".": {}, verify: {} }, async (root) => {
    await assert.rejects(controlled(root), { code: "ENOENT" });
  });
});

test("la orden rechaza una opción que no conoce antes de revisar nada", async () => {
  const { error } = console;
  /** @type {string[]} */
  const lines = [];
  console.error = (/** @type {unknown} */ line) =>
    void lines.push(String(line));
  try {
    assert.equal(await main(["--report", "--fix"]), 2);
  } finally {
    Object.assign(console, { error });
  }
  assert.deepEqual(lines, [
    "Opción desconocida: --fix. Uso: outdated.mjs [--report]",
  ]);
});

// Un registro que rechaza la conexión: el puerto 9 de la propia máquina, sin reintentos.
const NO_REGISTRY = {
  ...process.env,
  npm_config_registry: "http://127.0.0.1:9",
  npm_config_fetch_retries: "0",
  GITHUB_ACTIONS: "false",
};

/**
 * Ejecuta la orden sin registro.
 * @param {string[]} args
 */
function withoutRegistry(args) {
  const script = fileURLToPath(new URL("outdated.mjs", import.meta.url));
  return run(process.execPath, [script, ...args], {
    cwd: fileURLToPath(new URL("..", import.meta.url)),
    env: NO_REGISTRY,
  });
}

/**
 * Líneas escritas, con el código de sistema del rechazo de conexión sustituido: lo demás es fijo.
 * @param {string} text
 */
const written = (text) =>
  text
    .trim()
    .split(/\r?\n/)
    .map((line) => line.replace(/\(E[A-Z_]+\)$/, "(código)"));

const UNCHECKED = [
  "raíz: npm outdated no pudo consultar el registro (código)",
  "verify: npm outdated no pudo consultar el registro (código)",
  "lint: npm outdated no pudo consultar el registro (código)",
  "Dependencias de npm: 3 consultas al registro no se pudieron hacer; no se da nada por al día.",
];

test("sin registro la orden falla y dice que no pudo consultar", () => {
  const result = withoutRegistry([]);
  assert.equal(result.status, 1);
  assert.deepEqual(written(result.stderr), UNCHECKED);
  assert.equal(result.stdout, "");
});

test("sin registro el informe avisa de la consulta fallida y no da nada por al día", () => {
  const result = withoutRegistry(["--report"]);
  assert.equal(result.status, 0);
  assert.deepEqual(written(result.stdout), UNCHECKED);
  assert.equal(result.stderr, "");
});
