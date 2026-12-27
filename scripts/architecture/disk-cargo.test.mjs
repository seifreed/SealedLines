// `cargo metadata`, campo a campo: cada dato que la medida usa se exige por separado, y la orden
// se lanza en la raíz pedida y con sitio para una salida grande.
import assert from "node:assert/strict";
import { mkdir, mkdtemp, realpath, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { pathToFileURL, fileURLToPath } from "node:url";
import { run } from "../lib/process.mjs";
import { POSIX, fakeCommands, logged } from "../testing.mjs";
import { parsePackages } from "./disk.mjs";

const DEPENDENCY = {
  name: "tempfile",
  kind: "dev",
  source: null,
  features: [],
};
const TARGET = {
  name: "sealedlines_app",
  kind: ["lib"],
  test: true,
  src_path: "/repo/crates/app/src/lib.rs",
};
const PACKAGE = {
  name: "sealedlines-app",
  manifest_path: "/repo/crates/app/Cargo.toml",
  dependencies: [DEPENDENCY],
  targets: [TARGET],
};

/**
 * @param {Record<string, unknown>} entry Un paquete.
 * @returns {() => unknown} Lectura de un área de trabajo con ese único paquete.
 */
const reading = (entry) => () =>
  parsePackages(JSON.stringify({ workspace_root: "/repo", packages: [entry] }));

/**
 * Lecturas del paquete de ejemplo en las que una clave de una de sus partes cambia.
 * @param {Record<string, unknown>} part Paquete, dependencia u objetivo.
 * @param {(changed: Record<string, unknown>) => Record<string, unknown>} place Paquete con esa parte.
 * @param {[string, unknown][]} changes Clave y el valor que no vale.
 */
const breaking = (part, place, changes) =>
  changes.map(([key, value]) => reading(place({ ...part, [key]: value })));

test("un paquete sin características por omisión no tiene ninguna", () => {
  assert.deepEqual(reading(PACKAGE)(), [
    {
      name: "sealedlines-app",
      directory: "crates/app",
      dependencies: [
        { name: "tempfile", kind: "dev", source: null, features: [] },
      ],
      defaults: [],
      targets: [
        {
          name: "sealedlines_app",
          kinds: ["lib"],
          test: true,
          source: "crates/app/src/lib.rs",
        },
      ],
    },
  ]);
  assert.deepEqual(
    parsePackages(
      JSON.stringify({
        workspace_root: "/repo",
        packages: [{ ...PACKAGE, features: { default: "std" } }],
      }),
    )[0]?.defaults,
    [],
  );
});

test("a un paquete se le exige cada dato: nombre, manifiesto, dependencias y objetivos", () => {
  for (const broken of breaking(PACKAGE, (changed) => changed, [
    ["name", 7],
    ["manifest_path", null],
    ["dependencies", {}],
    ["targets", "lib"],
  ]))
    assert.throws(broken, {
      message:
        "cargo metadata: paquete sin nombre, manifiesto, dependencias u objetivos",
    });
});

test("a una dependencia se le exige cada dato: nombre, características, clase y origen", () => {
  const place = (/** @type {Record<string, unknown>} */ changed) => ({
    ...PACKAGE,
    dependencies: [changed],
  });
  for (const broken of breaking(DEPENDENCY, place, [
    ["name", null],
    ["features", "std"],
  ]))
    assert.throws(broken, {
      message: "cargo metadata: dependencia sin nombre o sin características",
    });
  for (const broken of breaking(DEPENDENCY, place, [
    ["kind", 1],
    ["kind", undefined],
  ]))
    assert.throws(broken, {
      message: "cargo metadata: dependencia sin clase",
    });
  for (const broken of breaking(DEPENDENCY, place, [
    ["source", 1],
    ["source", undefined],
  ]))
    assert.throws(broken, {
      message: "cargo metadata: dependencia sin origen",
    });
});

test("a un objetivo se le exige cada dato: nombre, clase, pruebas y archivo", () => {
  const place = (/** @type {Record<string, unknown>} */ changed) => ({
    ...PACKAGE,
    targets: [changed],
  });
  for (const broken of breaking(TARGET, place, [
    ["name", undefined],
    ["kind", "lib"],
    ["test", "true"],
    ["src_path", 3],
  ]))
    assert.throws(broken, {
      message: "cargo metadata: objetivo sin nombre, clase, pruebas o archivo",
    });
  assert.throws(
    reading(place({ ...TARGET, src_path: "/otro/crates/app/src/lib.rs" })),
    { message: "cargo metadata: una ruta queda fuera del área de trabajo" },
  );
});

// Dos mebibytes de espacios dentro de la lista de paquetes: más que el tope por omisión de Node.
const CARGO = `printf '%s\\n' "$PWD: $*" >>"$FAKE_LOG"
printf '{"workspace_root":"%s","packages":[' "$PWD"
head -c 2097152 /dev/zero | tr '\\0' ' '
printf ']}'`;
const READ =
  "const { readPackages } = await import(process.argv[1]); console.log(JSON.stringify(readPackages(process.argv[2])));";

test(
  "cargo metadata se lanza en la raíz pedida, sin red ni dependencias, y su salida puede ser grande",
  { skip: !POSIX },
  async () => {
    const scratch = await mkdtemp(join(tmpdir(), "sealedlines-cargo-test-"));
    try {
      const root = join(scratch, "repo");
      const elsewhere = join(scratch, "otra");
      await mkdir(root);
      await mkdir(elsewhere);
      const log = join(scratch, "cargo.log");
      const path = await fakeCommands(join(scratch, "bin"), { cargo: CARGO });
      const disk = fileURLToPath(new URL("disk.mjs", import.meta.url));
      const result = run(
        process.execPath,
        ["--input-type=module", "--eval", READ, pathToFileURL(disk).href, root],
        { cwd: elsewhere, env: { ...process.env, PATH: path, FAKE_LOG: log } },
      );
      assert.equal(result.status, 0, result.stderr);
      assert.equal(result.stdout, "[]\n");
      assert.deepEqual(await logged(log), [
        `${await realpath(root)}: metadata --format-version 1 --no-deps --locked`,
      ]);
    } finally {
      await rm(scratch, { recursive: true });
    }
  },
);
