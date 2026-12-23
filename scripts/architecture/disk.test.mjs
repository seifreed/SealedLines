// Lectura del disco: el árbol de texto, los paquetes, el registro de pruebas y las huellas.
import assert from "node:assert/strict";
import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { sha256 } from "../lib/hash.mjs";
import { main as architecture } from "../architecture.mjs";
import { main as contracts } from "../contracts.mjs";
import { MANIFEST } from "./contracts.mjs";
import { parsePackages, readContracts, readTests, readTree } from "./disk.mjs";

/**
 * Crea un repositorio de ejemplo en un temporal y lo borra al terminar.
 * @param {Record<string, string>} files
 * @param {(root: string) => Promise<void>} check
 */
async function withRepository(files, check) {
  const root = await mkdtemp(join(tmpdir(), "sealedlines-architecture-test-"));
  try {
    for (const [file, text] of Object.entries(files)) {
      await mkdir(dirname(join(root, file)), { recursive: true });
      await writeFile(join(root, file), text);
    }
    await check(root);
  } finally {
    await rm(root, { recursive: true });
  }
}

const REPOSITORY = {
  "Cargo.toml": "[workspace]\n",
  "clippy.toml": "",
  "package.json": "{}\n",
  "crates/app/Cargo.toml": "[package]\n",
  "crates/app/src/lib.rs": "mod cases;\n",
  "crates/app/src/cases/mod.rs": "",
  "crates/app/target/debug/build.rs": "",
  "src-tauri/src/main.rs": "fn main() {}\n",
  "src-tauri/icons/source.svg": "<svg/>",
  "src-tauri/gen/schema.rs": "",
  "scripts/check.sh": "true\n",
  "scripts/notas.txt": "no es una receta\n",
  ".github/workflows/check.yml": "on: push\n",
  "examples/interop/caso.slines": "caso",
  "schemas/receipt.schema.json": "{}",
  [MANIFEST]: `${sha256("caso")}  examples/interop/caso.slines\n${sha256("{}")}  schemas/receipt.schema.json\n`,
};

test("el árbol solo lleva texto de las carpetas medidas, con rutas POSIX", async () => {
  await withRepository(REPOSITORY, async (root) => {
    const tree = await readTree(root);
    assert.deepEqual([...tree.keys()].sort(), [
      ".github/workflows/check.yml",
      "Cargo.toml",
      "clippy.toml",
      "crates/app/Cargo.toml",
      "crates/app/src/cases/mod.rs",
      "crates/app/src/lib.rs",
      "package.json",
      "scripts/check.sh",
      "src-tauri/src/main.rs",
    ]);
    assert.equal(tree.get("crates/app/src/lib.rs"), "mod cases;\n");
    await writeFile(join(root, ".cargo-config"), "");
    await mkdir(join(root, ".cargo"));
    await writeFile(join(root, ".cargo/config.toml"), "[build]\n");
    assert.equal((await readTree(root)).get(".cargo/config.toml"), "[build]\n");
  });
});

test("sin una carpeta o un archivo obligatorios la lectura falla en lugar de medir de menos", async () => {
  const withoutClippy = Object.fromEntries(
    Object.entries(REPOSITORY).filter(([file]) => file !== "clippy.toml"),
  );
  await withRepository(withoutClippy, async (root) => {
    await assert.rejects(readTree(root), { code: "ENOENT" });
  });
  await withRepository(
    { "Cargo.toml": "", "clippy.toml": "", "package.json": "" },
    async (root) => {
      await assert.rejects(readTree(root), { code: "ENOENT" });
    },
  );
});

test("los paquetes de cargo metadata se leen sin dar su forma por supuesta", () => {
  const text = JSON.stringify({
    packages: [
      {
        name: "sealedlines-app",
        dependencies: [
          {
            name: "sealedlines-protocol",
            kind: null,
            features: ["testing", 7],
          },
          { name: "tempfile", kind: "dev", features: [] },
        ],
      },
    ],
  });
  assert.deepEqual(parsePackages(text), [
    {
      name: "sealedlines-app",
      dependencies: [
        { name: "sealedlines-protocol", kind: null, features: ["testing"] },
        { name: "tempfile", kind: "dev", features: [] },
      ],
    },
  ]);
  assert.throws(() => parsePackages("<html>"), {
    message: "cargo metadata: JSON no válido",
  });
  assert.throws(() => parsePackages("[]"), {
    message: "cargo metadata: no es un objeto",
  });
  assert.throws(() => parsePackages("{}"), {
    message: "cargo metadata: falta la lista «packages»",
  });
  assert.throws(
    () => parsePackages('{"packages":[{"name":"x"}]}'),
    /paquete sin nombre o sin dependencias/,
  );
  assert.throws(
    () =>
      parsePackages(
        '{"packages":[{"name":"x","dependencies":[{"name":"y"}]}]}',
      ),
    /dependencia sin nombre o sin características/,
  );
});

test("un registro de pruebas reutilizado que no existe cuenta como ejecución fallida", async () => {
  await withRepository(
    { "tests.log": "test result: ok. 1 passed; 0 failed;\n" },
    async (root) => {
      assert.deepEqual(await readTests(root, join(root, "tests.log")), {
        failed: false,
        log: "test result: ok. 1 passed; 0 failed;\n",
      });
      assert.deepEqual(await readTests(root, join(root, "ausente.log")), {
        failed: true,
        log: "",
      });
    },
  );
});

/**
 * Ejecuta una orden desde otra carpeta, sin dejar que escriba en la salida de la prueba.
 * @param {string} root
 * @param {() => Promise<number>} command
 * @returns {Promise<{ status: number, output: string }>}
 */
async function inside(root, command) {
  const previous = process.cwd();
  const { log, error } = console;
  /** @type {string[]} */
  const lines = [];
  console.log = (/** @type {unknown} */ line) => void lines.push(String(line));
  console.error = console.log;
  process.chdir(root);
  try {
    return { status: await command(), output: lines.join("\n") };
  } finally {
    process.chdir(previous);
    Object.assign(console, { log, error });
  }
}

test("las huellas de los contratos y la orden que los comprueba", async () => {
  await withRepository(REPOSITORY, async (root) => {
    const read = await readContracts(root);
    assert.deepEqual(
      [...read.actual],
      [
        ["examples/interop/caso.slines", sha256("caso")],
        ["schemas/receipt.schema.json", sha256("{}")],
      ],
    );
    assert.deepEqual(await inside(root, () => contracts([])), {
      status: 0,
      output: `Contratos congelados: 2 archivos coinciden con ${MANIFEST}`,
    });

    // Un archivo cambiado y otro nuevo: falla, y `--add` solo acepta el nuevo.
    await writeFile(join(root, "schemas/receipt.schema.json"), "{ }");
    await writeFile(join(root, "examples/interop/nuevo.slines"), "nuevo");
    const changed = await inside(root, () => contracts([]));
    assert.equal(changed.status, 1);
    assert.match(changed.output, /^difiere: schemas\/receipt\.schema\.json$/m);
    assert.match(
      changed.output,
      /^sobra \(no consta en el manifiesto\): examples\/interop\/nuevo\.slines$/m,
    );
    const added = await inside(root, () => contracts(["--add"]));
    assert.equal(added.status, 1);
    assert.match(
      added.output,
      /^Añadido al manifiesto: examples\/interop\/nuevo\.slines$/m,
    );
    assert.doesNotMatch(added.output, /sobra/);
    assert.match(added.output, /^difiere: schemas\/receipt\.schema\.json$/m);
    assert.equal((await inside(root, () => contracts(["--force"]))).status, 2);
  });
});

test("la medida rechaza una opción que no conoce antes de medir nada", async () => {
  await withRepository({}, async (root) => {
    const { status, output } = await inside(root, () =>
      architecture(["--enforce", "--strict"]),
    );
    assert.equal(status, 2);
    assert.match(output, /^Opción desconocida: --strict\./);
  });
});
