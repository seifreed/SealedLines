// Cada orden de `scripts/` termina con `if (import.meta.main) …`: solo se ejecuta cuando se
// lanza, no cuando otro módulo (una prueba, otra orden) la importa por sus funciones. Aquí se
// importa cada una desde un proceso aparte, en una carpeta vacía y con un argumento que ninguna
// admite: no debe hacer ni decir nada.
import assert from "node:assert/strict";
import { mkdtemp, readFile, readdir, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath, pathToFileURL } from "node:url";
import { run } from "./lib/process.mjs";

const SCRIPTS = fileURLToPath(new URL(".", import.meta.url));
// Escritas una a una: una orden nueva tiene que constar aquí.
const COMMANDS = [
  "accessibility.mjs",
  "android-results.mjs",
  "architecture.mjs",
  "contracts.mjs",
  "interop.mjs",
  "inventory.mjs",
  "ios-strings.mjs",
  "outdated.mjs",
  "package.mjs",
  "rebuild.mjs",
  "versions.mjs",
];
/** La construcción de la página de Verify tiene sus pruebas con `verify/`. */
const ELSEWHERE = ["verify-html.mjs"];

test("la lista de órdenes es la de los módulos de scripts/ que se ejecutan al lanzarlos", async () => {
  const found = [];
  for (const name of await readdir(SCRIPTS)) {
    if (!name.endsWith(".mjs") || name.endsWith(".test.mjs")) continue;
    const text = await readFile(join(SCRIPTS, name), "utf8");
    if (text.includes("import.meta.main")) found.push(name);
  }
  assert.deepEqual(found.sort(), [...COMMANDS, ...ELSEWHERE].sort());
});

test("importar una orden no la ejecuta", async () => {
  const directory = await mkdtemp(join(tmpdir(), "sealedlines-import-"));
  try {
    for (const name of COMMANDS) {
      const result = run(
        process.execPath,
        [
          "--input-type=module",
          "--eval",
          "await import(process.argv[1]);",
          pathToFileURL(join(SCRIPTS, name)).href,
          "--argumento-que-ninguna-admite",
        ],
        { cwd: directory },
      );
      assert.equal(result.status, 0, `${name}: ${result.stderr}`);
      assert.equal(result.stdout, "", name);
      assert.equal(result.stderr, "", name);
      assert.deepEqual(await readdir(directory), [], name);
    }
  } finally {
    await rm(directory, { recursive: true });
  }
});
