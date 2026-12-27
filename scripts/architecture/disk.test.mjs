// Lectura del disco y de cargo: los paquetes, los archivos de `tests/` y las huellas.
import assert from "node:assert/strict";
import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { sha256 } from "../lib/hash.mjs";
import { main as architecture } from "../architecture.mjs";
import { main as contracts } from "../contracts.mjs";
import { MANIFEST } from "./contracts.mjs";
import {
  insideWorkspace,
  parsePackages,
  readContracts,
  readSwiftSources,
  readTestFiles,
} from "./disk.mjs";
import { CRATES_IO, packages } from "./fixture.mjs";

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
  "examples/interop/caso.slines": "caso",
  "schemas/receipt.schema.json": "{}",
  [MANIFEST]: `${sha256("caso")}  examples/interop/caso.slines\n${sha256("{}")}  schemas/receipt.schema.json\n`,
};

/**
 * Salida de `cargo metadata` de un área de trabajo con un solo paquete.
 * @param {string} root Raíz, con el separador de la plataforma que se imita.
 * @param {string} separator
 * @param {Record<string, unknown>} [overrides] Campos del paquete que cambian.
 */
const metadata = (root, separator, overrides = {}) =>
  JSON.stringify({
    workspace_root: root,
    packages: [
      {
        name: "sealedlines-app",
        manifest_path: [root, "crates", "app", "Cargo.toml"].join(separator),
        features: { default: ["std", 7], testing: [] },
        dependencies: [
          {
            name: "sealedlines-protocol",
            kind: null,
            source: null,
            features: ["testing", 7],
          },
          { name: "tempfile", kind: "dev", source: CRATES_IO, features: [] },
        ],
        targets: [
          {
            name: "sealedlines_app",
            kind: ["lib"],
            test: true,
            src_path: [root, "crates", "app", "src", "lib.rs"].join(separator),
          },
        ],
        ...overrides,
      },
    ],
  });

const PARSED = [
  {
    name: "sealedlines-app",
    directory: "crates/app",
    defaults: ["std"],
    dependencies: [
      {
        name: "sealedlines-protocol",
        kind: null,
        source: null,
        features: ["testing"],
      },
      { name: "tempfile", kind: "dev", source: CRATES_IO, features: [] },
    ],
    targets: [
      {
        name: "sealedlines_app",
        kinds: ["lib"],
        test: true,
        source: "crates/app/src/lib.rs",
      },
    ],
  },
];

test("los paquetes se leen igual con rutas de Unix y de Windows", () => {
  assert.deepEqual(parsePackages(metadata("/repo", "/")), PARSED);
  assert.deepEqual(parsePackages(metadata("C:\\repo", "\\")), PARSED);
  assert.equal(insideWorkspace("C:\\repo\\", "C:\\repo\\a\\b.rs"), "a/b.rs");
  assert.throws(() => insideWorkspace("/repo", "/repositorio/a.rs"), {
    message: "cargo metadata: una ruta queda fuera del área de trabajo",
  });
});

test("un paquete en la raíz del área de trabajo tiene carpeta vacía", () => {
  const [root] = parsePackages(
    metadata("/repo", "/", { manifest_path: "/repo/Cargo.toml" }),
  );
  assert.equal(root?.directory, "");
});

test("cargo metadata se lee sin dar su forma por supuesta", () => {
  assert.throws(() => parsePackages("<html>"), {
    message: "cargo metadata: JSON no válido",
  });
  assert.throws(() => parsePackages("[]"), {
    message: "cargo metadata: no es un objeto",
  });
  assert.throws(() => parsePackages("{}"), {
    message: "cargo metadata: falta la lista «packages»",
  });
  assert.throws(() => parsePackages('{"packages":[]}'), {
    message: "cargo metadata: falta la raíz del área de trabajo",
  });
  /** @param {Record<string, unknown>} overrides */
  const broken = (overrides) => () =>
    parsePackages(metadata("/repo", "/", overrides));
  assert.throws(broken({ targets: undefined }), /paquete sin nombre/);
  assert.throws(
    broken({ dependencies: [{ name: "y", kind: null, source: null }] }),
    /dependencia sin nombre o sin características/,
  );
  assert.throws(
    broken({ dependencies: [{ name: "y", source: null, features: [] }] }),
    /dependencia sin clase/,
  );
  assert.throws(
    broken({ dependencies: [{ name: "y", kind: null, features: [] }] }),
    /dependencia sin origen/,
  );
  assert.throws(
    broken({ targets: [{ name: "x", kind: ["lib"], src_path: "/repo/x.rs" }] }),
    /objetivo sin nombre, clase, pruebas o archivo/,
  );
});

test("los archivos de tests/ se listan por paquete, sin sus subcarpetas", async () => {
  await withRepository(
    {
      "crates/desktop/tests/ipc_golden.rs": "",
      "crates/desktop/tests/apoyo/mod.rs": "",
      "crates/desktop/tests/notas.txt": "",
      "crates/protocol/tests/contracts.rs": "",
      "crates/app/src/lib.rs": "",
    },
    async (root) => {
      const found = await readTestFiles(
        root,
        packages().filter((entry) =>
          [
            "sealedlines-app",
            "sealedlines-desktop",
            "sealedlines-protocol",
          ].includes(entry.name),
        ),
      );
      assert.deepEqual(found.sort(), [
        "crates/desktop/tests/ipc_golden.rs",
        "crates/protocol/tests/contracts.rs",
      ]);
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

test("las fuentes Swift de iOS se leen con su ruta, y sin la carpeta no hay ninguna", async () => {
  const base = "mobile/ios/SealedLinesVerify";
  await withRepository(
    {
      [`${base}/UI/RootView.swift`]: "struct RootView {}",
      [`${base}/Domain/Report.swift`]: "struct Report {}",
      [`${base}/Info.plist`]: "<plist/>",
      "mobile/ios/SealedLinesVerifyTests/Tests.swift": "struct Tests {}",
    },
    async (root) => {
      assert.deepEqual(await readSwiftSources(root), [
        { path: `${base}/Domain/Report.swift`, text: "struct Report {}" },
        { path: `${base}/UI/RootView.swift`, text: "struct RootView {}" },
      ]);
    },
  );
  await withRepository({ "README.md": "" }, async (root) => {
    assert.deepEqual(await readSwiftSources(root), []);
  });
});

// El orden del sistema de archivos cambia con la plataforma: APFS lista por punto de código y
// aquí se ordena por unidades de código, que solo difieren fuera del plano básico (U+1F600 se
// escribe con dos unidades que empiezan por D83D, menor que U+FF21).
test("lo leído del disco sale en orden de unidades de código, no en el del sistema de archivos", async () => {
  const [pair, wide] = ["\u{1F600}", "\uFF21"];
  const base = "mobile/ios/SealedLinesVerify/Domain";
  await withRepository(
    {
      [`examples/${wide}.slines`]: "a",
      [`examples/${pair}.slines`]: "b",
      "schemas/a.json": "{}",
      [MANIFEST]: "",
      [`crates/app/tests/${wide}.rs`]: "",
      [`crates/app/tests/${pair}.rs`]: "",
      [`${base}/${wide}.swift`]: "",
      [`${base}/${pair}.swift`]: "",
    },
    async (root) => {
      assert.deepEqual(
        [...(await readContracts(root)).actual.keys()],
        [
          `examples/${pair}.slines`,
          `examples/${wide}.slines`,
          "schemas/a.json",
        ],
      );
      assert.deepEqual(
        await readTestFiles(
          root,
          packages().filter(({ name }) => name === "sealedlines-app"),
        ),
        [`crates/app/tests/${pair}.rs`, `crates/app/tests/${wide}.rs`],
      );
      assert.deepEqual(
        (await readSwiftSources(root)).map(({ path }) => path),
        [`${base}/${pair}.swift`, `${base}/${wide}.swift`],
      );
    },
  );
});
