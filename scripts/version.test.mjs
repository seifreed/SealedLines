import assert from "node:assert/strict";
import { copyFile, mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { run } from "./lib/process.mjs";

/** @type {string} */
let root;
// Un repositorio sintético: el guion lee las fuentes de la carpeta que lo contiene.
before(async () => {
  root = await mkdtemp(join(tmpdir(), "sealedlines-version-"));
  await mkdir(join(root, "scripts"));
  await mkdir(join(root, "mobile/android"), { recursive: true });
  await copyFile("scripts/version.sh", join(root, "scripts/version.sh"));
  await writeFile(
    join(root, "scripts/tools.properties"),
    [
      "# Las versiones de ensayo.",
      "unica=1.2.3",
      "repetida=1.0.0",
      "repetida=2.0.0",
      "vacia=",
      "con.punto=4.5.6",
      "conxpunto=no",
      "windows=7.8.9\r",
      "",
    ].join("\n"),
  );
  await writeFile(
    join(root, "rust-toolchain.toml"),
    '[toolchain]\nchannel = "1.99.0"\nprofile = "minimal"\n',
  );
  await writeFile(join(root, ".node-version"), "26.1.0\n");
  await writeFile(
    join(root, "mobile/android/gradle.properties"),
    "org.gradle.jvmargs=-Xmx2g\nsealedlines.ndk=30.0.1\n",
  );
});
after(() => rm(root, { recursive: true }));

/** @param {string[]} args */
const version = (...args) =>
  run("sh", ["scripts/version.sh", ...args], { cwd: root });

/**
 * @param {string} tool
 * @param {string} expected
 */
function prints(tool, expected) {
  const result = version(tool);
  assert.equal(result.status, 0, result.stderr);
  assert.equal(result.stdout, `${expected}\n`);
  assert.equal(result.stderr, "");
}

/** @param {string} tool */
function refuses(tool) {
  const result = version(tool);
  assert.equal(result.status, 1, tool);
  assert.equal(result.stdout, "", tool);
  assert.equal(result.stderr, `No hay una versión fijada para «${tool}».\n`);
}

test("cada herramienta se lee de su única fuente", () => {
  prints("unica", "1.2.3");
  prints("rust", "1.99.0");
  prints("node", "26.1.0");
  prints("android-ndk", "30.0.1");
});

test("la clave casa entera y literal, y el retorno de carro no llega al valor", () => {
  // El punto de la clave no es un comodín: «conxpunto» es otra clave.
  prints("con.punto", "4.5.6");
  prints("windows", "7.8.9");
  // El prefijo de una clave no es la clave.
  refuses("unic");
});

test("una herramienta ausente, sin valor o repetida no tiene versión", () => {
  refuses("ausente");
  refuses("vacia");
  refuses("android-ausente");
  // Dos líneas con la misma clave: ninguna de las dos es «la» versión fijada.
  refuses("repetida");
});

test("sin una herramienta, o con más de una, es un error de uso", () => {
  for (const args of [[], ["unica", "rust"]]) {
    const result = version(...args);
    assert.equal(result.status, 2);
    assert.equal(result.stdout, "");
    assert.match(
      result.stderr,
      /^Uso: sh scripts\/version\.sh <herramienta>\n$/,
    );
  }
});
