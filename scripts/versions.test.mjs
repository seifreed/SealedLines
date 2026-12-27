import assert from "node:assert/strict";
import { cp, mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { run } from "./lib/process.mjs";
import {
  androidVersionName,
  cargoMembers,
  cargoVersion,
  disagreements,
  main,
  objections,
  readVersions,
} from "./versions.mjs";

const ROOT = fileURLToPath(new URL("..", import.meta.url));
const SCRIPT = fileURLToPath(new URL("versions.mjs", import.meta.url));

/**
 * Copia en un temporal los archivos que declaran la versión, deja cambiarlos y lo borra.
 * @param {(root: string, edit: (file: string, from: string | RegExp, to: string) => Promise<void>) => Promise<void>} check
 */
async function withCopy(check) {
  const root = await mkdtemp(join(tmpdir(), "sealedlines-versions-test-"));
  try {
    for (const { file } of await readVersions(ROOT)) {
      await mkdir(dirname(join(root, file)), { recursive: true });
      await cp(join(ROOT, file), join(root, file));
    }
    await cp(join(ROOT, "Cargo.toml"), join(root, "Cargo.toml"));
    await check(root, async (file, from, to) => {
      const text = await readFile(join(root, file), "utf8");
      assert.notEqual(text.replace(from, to), text, `${file} no cambia`);
      await writeFile(join(root, file), text.replace(from, to));
    });
  } finally {
    await rm(root, { recursive: true });
  }
}

/**
 * Ejecuta `main` y recoge lo que escribe.
 * @param {string[]} args
 * @param {string} root
 */
async function recorded(args, root) {
  const { log, error } = console;
  /** @type {string[]} */
  const lines = [];
  const record = (/** @type {unknown} */ line) => void lines.push(String(line));
  Object.assign(console, { log: record, error: record });
  try {
    return { status: await main(args, root), lines };
  } finally {
    Object.assign(console, { log, error });
  }
}

test("el repositorio declara una sola versión en todos sus manifiestos", async () => {
  const versions = await readVersions(ROOT);
  assert.deepEqual(disagreements(versions), []);
  const files = versions.map(({ file }) => file);
  for (const file of [
    "package.json",
    "package-lock.json",
    "verify/package.json",
    "verify/package-lock.json",
    "src-tauri/tauri.conf.json",
    "src-tauri/Cargo.toml",
    "crates/protocol/Cargo.toml",
    "mobile/android/app/build.gradle",
  ])
    assert.ok(files.includes(file), file);
  assert.equal(new Set(files).size, files.length);
});

test("la orden cumple en el repositorio, también con la etiqueta de su versión", () => {
  const plain = run(process.execPath, [SCRIPT], { cwd: ROOT });
  assert.equal(plain.status, 0, plain.stderr);
  assert.match(plain.stdout, /^Versión \d+\.\d+\.\d+ en \d+ archivos\.\n$/);
  const declared = /^Versión (\S+) /.exec(plain.stdout)?.[1] ?? "";
  const tagged = run(process.execPath, [SCRIPT, "--tag", `v${declared}`], {
    cwd: ROOT,
  });
  assert.equal(tagged.status, 0, tagged.stderr);
  const other = run(process.execPath, [SCRIPT, "--tag", "v99.0.0"], {
    cwd: ROOT,
  });
  assert.equal(other.status, 1);
  assert.equal(
    other.stderr,
    `La etiqueta v99.0.0 no corresponde a la versión ${declared} (se esperaba v${declared}).\n`,
  );
});

test("un manifiesto con otra versión detiene la orden y se nombra", () =>
  withCopy(async (root, edit) => {
    assert.equal((await recorded([], root)).status, 0);
    await edit(
      "src-tauri/tauri.conf.json",
      /"version": "[^"]+"/,
      '"version": "9.9.9"',
    );
    const { status, lines } = await recorded([], root);
    assert.equal(status, 1);
    assert.equal(lines.length, 2);
    assert.match(
      lines[0] ?? "",
      /^src-tauri\/tauri\.conf\.json declara 9\.9\.9 y package\.json, \d+\.\d+\.\d+\.$/,
    );
    assert.equal(
      lines[1],
      "Versiones: 1 archivo no coincide con la versión del proyecto.",
    );
  }));

test("cada fuente se coteja: instalador, crate, Android, verify y archivos de bloqueo", () =>
  withCopy(async (root, edit) => {
    /** @type {[file: string, from: RegExp, to: string][]} */
    const changes = [
      ["src-tauri/Cargo.toml", /^version = "[^"]+"/m, 'version = "9.9.9"'],
      ["crates/qr/Cargo.toml", /^version = "[^"]+"/m, 'version = "9.9.9"'],
      [
        "mobile/android/app/build.gradle",
        /versionName = '[^']+'/,
        "versionName = '9.9.9'",
      ],
      ["verify/package.json", /"version": "[^"]+"/, '"version": "9.9.9"'],
      ["package-lock.json", /"version": "[^"]+"/, '"version": "9.9.9"'],
    ];
    for (const [file, from, to] of changes) await edit(file, from, to);
    const { status, lines } = await recorded([], root);
    assert.equal(status, 1);
    assert.deepEqual(
      lines.slice(0, -1).map((line) => line.split(" declara ")[0]),
      [
        "package-lock.json",
        "verify/package.json",
        "src-tauri/Cargo.toml",
        "crates/qr/Cargo.toml",
        "mobile/android/app/build.gradle",
      ],
    );
  }));

test("una versión que no se puede leer falla diciendo dónde, sin darla por buena", () =>
  withCopy(async (root, edit) => {
    await edit(
      "mobile/android/app/build.gradle",
      /versionName = '[^']+'/,
      "versionName = pinned('version')",
    );
    await assert.rejects(readVersions(root), {
      message:
        "mobile/android/app/build.gradle: no declara un versionName literal",
    });
    assert.deepEqual(await recorded([], root), {
      status: 1,
      lines: [
        "mobile/android/app/build.gradle: no declara un versionName literal",
      ],
    });
  }));

test("la versión de un crate sale de su sección [package], o de la del espacio de trabajo", () => {
  const own =
    '[package]\nname = "a"\nversion = "1.2.3" # fija\n[dependencies]\nb = { version = "=9.0.0" }\n';
  assert.equal(cargoVersion(own, "", "a/Cargo.toml"), "1.2.3");
  const inherited = '[package]\nname = "a"\nversion.workspace = true\n';
  const workspace =
    '[workspace]\nmembers = [\n  "a", # uno\n  "b",\n]\n[workspace.package]\nversion = "4.5.6"\n[workspace.dependencies]\nc = { version = "=1.0.0" }\n';
  assert.equal(cargoVersion(inherited, workspace, "a/Cargo.toml"), "4.5.6");
  assert.deepEqual(cargoMembers(workspace), ["a", "b"]);
  assert.throws(() => cargoVersion(inherited, "", "a/Cargo.toml"), {
    message:
      "a/Cargo.toml: hereda la versión y el espacio de trabajo no la declara",
  });
  assert.throws(
    () =>
      cargoVersion('[dependencies]\nversion = "1.0.0"\n', "", "a/Cargo.toml"),
    { message: "a/Cargo.toml: [package] no declara una versión" },
  );
  assert.throws(() => cargoMembers("[workspace]\n"), {
    message: "Cargo.toml: [workspace] no declara sus miembros",
  });
});

test("el versionName de Android es un literal del bloque de configuración", () => {
  assert.equal(
    androidVersionName("  versionCode = 3\n  versionName = '1.2.3'\n"),
    "1.2.3",
  );
  assert.equal(androidVersionName('versionName "1.2.3"\n'), "1.2.3");
  assert.equal(androidVersionName("versionCode = 3\n"), undefined);
});

test("la etiqueta se coteja con la versión y una opción desconocida se rechaza", () =>
  withCopy(async (root) => {
    const { version } = (await readVersions(root))[0] ?? { version: "" };
    assert.equal((await recorded(["--tag", `v${version}`], root)).status, 0);
    for (const tag of [version, `v${version}-rc.1`, "v", `V${version}`])
      assert.equal((await recorded(["--tag", tag], root)).status, 1, tag);
    assert.deepEqual(await recorded(["--etiqueta", "v1"], root), {
      status: 2,
      lines: ["Uso: versions.mjs [--tag vX.Y.Z]"],
    });
    assert.equal((await recorded(["--tag"], root)).status, 2);
  }));

/** Versión del paquete raíz de un archivo de bloqueo: la de `packages[""]`. */
const LOCK_ROOT = /("packages": \{\s*"": \{[^}]*?"version": )"[^"]+"/;

test("los archivos se leen en un orden fijo: manifiestos, instalador, crates y Android", async () => {
  const workspace = await readFile(join(ROOT, "Cargo.toml"), "utf8");
  const crates = cargoMembers(workspace).filter((name) => name !== "src-tauri");
  assert.ok(crates.length > 1);
  const versions = await readVersions(ROOT);
  assert.deepEqual(
    versions.map(({ file }) => file),
    [
      "package.json",
      "package-lock.json",
      "verify/package.json",
      "verify/package-lock.json",
      "src-tauri/tauri.conf.json",
      "src-tauri/Cargo.toml",
      ...crates.map((name) => `${name}/Cargo.toml`),
      "mobile/android/app/build.gradle",
    ],
  );
  const { status, lines } = await recorded([], ROOT);
  assert.equal(status, 0);
  assert.deepEqual(lines, [
    `Versión ${versions[0]?.version} en ${versions.length} archivos.`,
  ]);
});

test("el paquete raíz de cada archivo de bloqueo se coteja aparte de su cabecera", () =>
  withCopy(async (root, edit) => {
    const { version } = (await readVersions(root))[0] ?? { version: "" };
    await edit("package-lock.json", LOCK_ROOT, '$1"9.9.9"');
    await edit(
      "verify/package-lock.json",
      /"version": "[^"]+"/,
      '"version": "8.8.8"',
    );
    await edit("verify/package-lock.json", LOCK_ROOT, '$1"7.7.7"');
    assert.deepEqual(await recorded([], root), {
      status: 1,
      lines: [
        `package-lock.json declara 9.9.9 y package.json, ${version}.`,
        `verify/package-lock.json declara 8.8.8 y package.json, ${version}.`,
        `verify/package-lock.json declara 7.7.7 y package.json, ${version}.`,
        "Versiones: 3 archivos no coinciden con la versión del proyecto.",
      ],
    });
  }));

test("un manifiesto JSON sin su versión, o con una que no es texto, se nombra con su camino", () =>
  withCopy(async (root, edit) => {
    await edit("verify/package-lock.json", LOCK_ROOT, "$1 7");
    await assert.rejects(readVersions(root), {
      message: "verify/package-lock.json: no declara «packages..version»",
    });
    await edit("package.json", /"version": "[^"]+"/, '"versión": "1.0.0"');
    assert.deepEqual(await recorded([], root), {
      status: 1,
      lines: ["package.json: no declara «version»"],
    });
  }));

test("las objeciones dicen cuántos archivos discrepan y, si coinciden, cotejan la etiqueta", () => {
  const same = [
    { file: "a.json", version: "1.2.3" },
    { file: "b.toml", version: "1.2.3" },
  ];
  assert.deepEqual(objections(same), []);
  assert.deepEqual(objections(same, "v1.2.3"), []);
  assert.deepEqual(objections(same, "v1.2.4"), [
    "La etiqueta v1.2.4 no corresponde a la versión 1.2.3 (se esperaba v1.2.3).",
  ]);
  // Las discrepancias mandan sobre la etiqueta: no se coteja con una versión dudosa.
  assert.deepEqual(
    objections([...same, { file: "c.gradle", version: "1.2.4" }], "v9"),
    [
      "c.gradle declara 1.2.4 y a.json, 1.2.3.",
      "Versiones: 1 archivo no coincide con la versión del proyecto.",
    ],
  );
  // Sin ninguna versión leída no hay nada que discrepe y la versión es el texto vacío.
  assert.deepEqual(disagreements([]), []);
  assert.deepEqual(objections([]), []);
  assert.deepEqual(objections([], "v"), []);
  assert.deepEqual(objections([], "v1"), [
    "La etiqueta v1 no corresponde a la versión  (se esperaba v).",
  ]);
});
