// La evidencia que deja `scripts/package.mjs` y lo que pasa a Tauri, con un repositorio de
// ensayo por caso y `tauri`, `rustc`, `npm` y `codesign` sustituidos: no se compila nada.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import {
  cp,
  mkdir,
  mkdtemp,
  readFile,
  realpath,
  rm,
  writeFile,
} from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { run } from "./lib/process.mjs";
import { POSIX, fakeCommands, logged, recorded } from "./testing.mjs";

const ASSETS = ["a.css", "B.js", "c.png", "D.txt", "e.json", "F.md"];
const KEPT = [
  "SEALEDLINES_REVISION",
  "SOURCE_DATE_EPOCH",
  "TZ",
  "LC_ALL",
  "CARGO_INCREMENTAL",
  "CARGO_ENCODED_RUSTFLAGS",
  "CARGO_BUILD_JOBS",
  "SL_TEST_INHERITED",
];
/** Sustituto de Tauri: deja lo que la receta lee y anota cómo lo llamaron. */
const TAURI = `
const fs = require("node:fs");
const { spawnSync } = require("node:child_process");
const args = process.argv.slice(2);
const mode = process.env.SL_TEST_TAURI;
const target = process.env.CARGO_TARGET_DIR || "target";
fs.mkdirSync(target + "/release", { recursive: true });
fs.writeFileSync(target + "/release/sealedlines", "EJECUTABLE FICTICIO");
fs.mkdirSync("ui/dist/assets", { recursive: true });
fs.writeFileSync("ui/dist/index.html", "INTERFAZ FICTICIA");
for (const name of ${JSON.stringify(ASSETS)})
  fs.writeFileSync("ui/dist/assets/" + name, "RECURSO " + name);
if (args.includes("--bundles") && mode !== "unbundled") {
  const app = target + "/release/bundle/macos/SealedLines.app";
  fs.mkdirSync(app, { recursive: true });
  fs.writeFileSync(app + "/binario", "PAQUETE FICTICIO");
}
const env = Object.fromEntries(${JSON.stringify(KEPT)}.map((key) => [key, process.env[key] ?? null]));
fs.writeFileSync(process.env.SL_TEST_CALL, JSON.stringify({ args, cwd: process.cwd(), env }));
console.log("TAURI DICE");
if (mode === "stage") {
  fs.writeFileSync("seguido.txt", "cambiado al compilar");
  spawnSync("git", ["add", "seguido.txt"]);
}
if (mode === "commit")
  spawnSync("git", ["commit", "--quiet", "--allow-empty", "-m", "Durante la compilación"]);
`;
const CHANGED =
  "Cambió el código o la revisión durante la compilación. Repite desde un commit estable; este paquete no acredita esa revisión.\n";
const TAG = `${process.platform}-${process.arch}`;
const DONE = `Compilación ${TAG}: evidencia local en artifacts/build.json (sin firma de procedencia).\n`;
const hash = (/** @type {string} */ text) =>
  createHash("sha256").update(text).digest("hex");
const WEB = [
  ...ASSETS.map((name) => ({
    path: `assets/${name}`,
    sha256: hash(`RECURSO ${name}`),
  })),
  { path: "index.html", sha256: hash("INTERFAZ FICTICIA") },
];

/** @type {string} */
let base;
let count = 0;
before(async () => {
  base = await mkdtemp(join(tmpdir(), "sealedlines-package-report-"));
});
after(() => rm(base, { recursive: true, force: true }));

/**
 * Archivos del repositorio de ensayo: la receta, el sustituto de Tauri y un archivo seguido.
 * @param {string} home Carpeta del caso; el repositorio es su `repo`.
 */
async function staged(home) {
  const root = join(home, "repo");
  await mkdir(join(root, "node_modules/@tauri-apps/cli"), { recursive: true });
  await cp("scripts/package.mjs", join(root, "scripts/package.mjs"));
  await cp("scripts/lib", join(root, "scripts/lib"), { recursive: true });
  await writeFile(join(root, "node_modules/@tauri-apps/cli/tauri.js"), TAURI);
  await writeFile(
    join(root, ".gitignore"),
    "node_modules/\ntarget/\nui/dist/\nartifacts/\n",
  );
  await writeFile(join(root, "seguido.txt"), "confirmado");
  await writeFile(
    join(home, "npm-execpath.cjs"),
    'console.log(process.argv[2] === "--version" ? "9.9.9-execpath" : "?");\n',
  );
  return root;
}

/**
 * Un repositorio de ensayo recién confirmado y cómo lanzar en él la receta.
 * @returns {Promise<{ root: string, launch: (args: string[], extra?: NodeJS.ProcessEnv) => ReturnType<typeof run>, git: (...args: string[]) => string, call: () => Promise<any>, report: () => Promise<string>, calls: () => Promise<string[]> }>}
 */
async function repository() {
  count += 1;
  const home = join(base, String(count));
  const root = await staged(home);
  const path = await fakeCommands(join(home, "sustitutos"), {
    rustc: recorded(
      "rustc",
      "printf 'rustc 0.0.0 (ensayo)\\nhost: ficticio\\n\\n'",
    ),
    npm: recorded("npm", "echo 0.0.0-npm"),
    codesign: recorded("codesign", "echo CODESIGN DICE"),
  });
  /** @type {NodeJS.ProcessEnv} */
  const env = {
    ...process.env,
    PATH: path,
    CI: "",
    CARGO_HOME: "/ensayo/cargo",
    FAKE_LOG: join(home, "llamadas.log"),
    SL_TEST_CALL: join(home, "tauri.json"),
    SL_TEST_INHERITED: "sí",
  };
  for (const key of [
    ...KEPT.slice(0, -1),
    "SEALEDLINES_SOURCE_DIRTY",
    "CARGO_TARGET_DIR",
    "npm_execpath",
  ])
    delete env[key];
  const git = (/** @type {string[]} */ ...args) => {
    const result = run("git", args, { cwd: root, env });
    assert.equal(result.status, 0, result.stderr);
    return result.stdout.trim();
  };
  git("init", "--quiet");
  git("config", "user.name", "Ensayo sintético");
  git("config", "user.email", "ensayo@example.invalid");
  git("add", ".");
  git("commit", "--quiet", "-m", "Snapshot de ensayo");
  return {
    root,
    git,
    launch: (args, extra = {}) =>
      run(process.execPath, ["scripts/package.mjs", ...args], {
        cwd: root,
        env: { ...env, ...extra },
      }),
    call: async () =>
      JSON.parse(await readFile(env.SL_TEST_CALL ?? "", "utf8")),
    report: () => readFile(join(root, "artifacts/build.json"), "utf8"),
    calls: () => logged(env.FAKE_LOG ?? ""),
  };
}

test(
  "un snapshot limpio deja la evidencia completa y Tauri recibe un entorno repetible",
  { skip: !POSIX },
  async () => {
    const { launch, git, call, report, calls } = await repository();
    const head = git("rev-parse", "HEAD");
    const epoch = git("show", "-s", "--format=%ct", "HEAD");
    const built = launch(["--no-bundle"]);
    assert.deepEqual(
      [built.status, built.stdout, built.stderr],
      [0, `TAURI DICE\n${DONE}`, ""],
    );
    const { args, cwd, env } = await call();
    assert.deepEqual(args, ["build", "--no-bundle", "--", "--locked"]);
    assert.deepEqual(env, {
      SEALEDLINES_REVISION: head,
      SOURCE_DATE_EPOCH: epoch,
      TZ: "UTC",
      LC_ALL: "C",
      CARGO_INCREMENTAL: "0",
      CARGO_ENCODED_RUSTFLAGS: `--remap-path-prefix=${cwd}=/sealedlines\x1f--remap-path-prefix=/ensayo/cargo=/cargo`,
      CARGO_BUILD_JOBS: "4",
      SL_TEST_INHERITED: "sí",
    });
    const expected = {
      revision: head,
      revisionAtEnd: head,
      sourceChangedDuringBuild: false,
      dirty: false,
      platform: TAG,
      sourceDateEpoch: epoch,
      rust: "rustc 0.0.0 (ensayo)\nhost: ficticio",
      node: process.version,
      npm: "0.0.0-npm",
      executable: { sha256: hash("EJECUTABLE FICTICIO") },
      web: WEB,
      bundles: [],
    };
    assert.equal(await report(), `${JSON.stringify(expected, null, 2)}\n`);
    assert.deepEqual(await calls(), ["rustc -vV", "npm --version"]);
    // Otra vez, con `artifacts/` ya creada y variables declaradas vacías: nada cambia.
    const again = launch(["--no-bundle"], {
      SEALEDLINES_REVISION: "",
      SOURCE_DATE_EPOCH: "",
      CARGO_TARGET_DIR: "",
    });
    assert.deepEqual([again.status, again.stderr], [0, ""]);
    assert.equal(await report(), `${JSON.stringify(expected, null, 2)}\n`);
    assert.deepEqual((await call()).env, env);
  },
);

test(
  "lo que declara el entorno manda sobre Git, el destino de Cargo y el npm de la ruta",
  { skip: !POSIX },
  async () => {
    const { root, launch, git, call, report, calls } = await repository();
    await writeFile(join(root, "seguido.txt"), "cambiado");
    git("add", "seguido.txt");
    const target = join(root, "..", "otro-destino");
    const built = launch(["--no-bundle"], {
      SEALEDLINES_REVISION: "f".repeat(40),
      SEALEDLINES_SOURCE_DIRTY: "false",
      SOURCE_DATE_EPOCH: "12345",
      CARGO_ENCODED_RUSTFLAGS: "-Cdebuginfo=0",
      CARGO_HOME: "",
      HOME: "/ensayo/casa",
      CARGO_TARGET_DIR: target,
      npm_execpath: join(root, "..", "npm-execpath.cjs"),
    });
    assert.deepEqual([built.status, built.stderr], [0, ""]);
    const { cwd, env } = await call();
    assert.equal(env.SEALEDLINES_REVISION, "f".repeat(40));
    assert.equal(env.SOURCE_DATE_EPOCH, "12345");
    assert.equal(
      env.CARGO_ENCODED_RUSTFLAGS,
      `-Cdebuginfo=0\x1f--remap-path-prefix=${cwd}=/sealedlines\x1f--remap-path-prefix=/ensayo/casa/.cargo=/cargo`,
    );
    const evidence = JSON.parse(await report());
    assert.deepEqual(
      [
        evidence.revision,
        evidence.revisionAtEnd,
        evidence.dirty,
        evidence.sourceChangedDuringBuild,
        evidence.sourceDateEpoch,
        evidence.npm,
        evidence.executable.sha256,
      ],
      [
        "f".repeat(40),
        "f".repeat(40),
        false,
        false,
        "12345",
        "9.9.9-execpath",
        hash("EJECUTABLE FICTICIO"),
      ],
    );
    assert.deepEqual(await calls(), ["rustc -vV"]);
    await assert.rejects(readFile(join(root, "target/release/sealedlines")));
  },
);

test(
  "el estado declarado del código solo es limpio si está vacío o dice «false»",
  { skip: !POSIX },
  async () => {
    const { root, launch, git, report } = await repository();
    const dirty = async (/** @type {string} */ declared) => {
      const built = launch(["--no-bundle"], {
        SEALEDLINES_SOURCE_DIRTY: declared,
      });
      assert.deepEqual([built.status, built.stderr], [0, ""], declared);
      const { dirty, sourceChangedDuringBuild } = JSON.parse(await report());
      assert.equal(sourceChangedDuringBuild, false);
      return dirty;
    };
    assert.equal(await dirty("true"), true);
    assert.equal(await dirty("M seguido.txt"), true);
    await writeFile(join(root, "seguido.txt"), "cambiado");
    git("add", "seguido.txt");
    assert.equal(await dirty(""), false);
    assert.equal(await dirty("false"), false);
  },
);

test(
  "un cambio preparado o un commit durante la compilación detienen la receta, con su aviso",
  { skip: !POSIX },
  async () => {
    const { launch, git, report } = await repository();
    const head = git("rev-parse", "HEAD");
    const staged = launch(["--no-bundle"], { SL_TEST_TAURI: "stage" });
    assert.deepEqual(
      [staged.status, staged.stdout, staged.stderr],
      [1, `TAURI DICE\n${DONE}`, CHANGED],
    );
    const first = JSON.parse(await report());
    assert.deepEqual(
      [
        first.revision,
        first.revisionAtEnd,
        first.sourceChangedDuringBuild,
        first.dirty,
      ],
      [head, head, true, true],
    );
    git("commit", "--quiet", "-m", "Lo preparado");
    const before = git("rev-parse", "HEAD");
    const committed = launch(["--no-bundle"], { SL_TEST_TAURI: "commit" });
    assert.deepEqual([committed.status, committed.stderr], [1, CHANGED]);
    const second = JSON.parse(await report());
    assert.deepEqual(
      [
        second.revision,
        second.revisionAtEnd,
        second.sourceChangedDuringBuild,
        second.dirty,
      ],
      [before, git("rev-parse", "HEAD"), true, true],
    );
    assert.notEqual(second.revisionAtEnd, before);
  },
);

test(
  "con paquete, la evidencia lo lista y en macOS se comprueba antes su sellado",
  { skip: !POSIX },
  async () => {
    const { launch, call, report, calls } = await repository();
    const usual = { darwin: "app", linux: "deb" }[String(process.platform)];
    const built = launch([]);
    assert.equal(built.stderr, "");
    assert.equal(built.status, 0);
    const { args, cwd } = await call();
    assert.deepEqual(args, ["build", "--bundles", usual, "--", "--locked"]);
    const bundles = [
      {
        path: "macos/SealedLines.app/binario",
        sha256: hash("PAQUETE FICTICIO"),
      },
    ];
    assert.deepEqual(JSON.parse(await report()).bundles, bundles);
    const mac = process.platform === "darwin";
    const sealed = `codesign --verify --deep --strict ${cwd}/target/release/bundle/macos/SealedLines.app`;
    assert.deepEqual(await calls(), [
      ...(mac ? [sealed] : []),
      "rustc -vV",
      "npm --version",
    ]);
    assert.equal(
      built.stdout,
      `TAURI DICE\n${mac ? "CODESIGN DICE\n" : ""}${DONE}`,
    );
    // Sin empaquetar no hay sellado que comprobar, pero lo que queda de antes se sigue listando.
    const plain = launch(["--no-bundle"]);
    assert.equal(plain.stdout, `TAURI DICE\n${DONE}`);
    assert.deepEqual(JSON.parse(await report()).bundles, bundles);
    assert.equal(
      (await calls()).filter((line) => line === sealed).length,
      mac ? 1 : 0,
    );
  },
);

test(
  "un sellado que no es válido detiene la receta antes de escribir la evidencia",
  { skip: process.platform !== "darwin" },
  async () => {
    const { root, launch, report } = await repository();
    const cwd = await realpath(root);
    const broken = launch(["--bundles", "app"], {
      FAKE_FAILS: `codesign --verify --deep --strict ${cwd}/target/release/bundle/macos/SealedLines.app`,
    });
    assert.equal(broken.status, 1);
    assert.match(
      broken.stderr,
      /Error: El sellado técnico de la aplicación no es válido\n/,
    );
    assert.equal(broken.stdout, "TAURI DICE\n");
    await assert.rejects(report(), { code: "ENOENT" });
  },
);

test(
  "sin la carpeta de paquetes la receta solo sigue si se pidió no empaquetar y es que falta",
  { skip: !POSIX },
  async () => {
    const { root, launch, report } = await repository();
    const missing = launch(["--bundles", "app"], {
      SL_TEST_TAURI: "unbundled",
    });
    assert.notEqual(missing.status, 0);
    assert.match(missing.stderr, /ENOENT/);
    await assert.rejects(report(), { code: "ENOENT" });
    // Una carpeta de paquetes que no se puede recorrer no es una carpeta ausente.
    await writeFile(join(root, "target/release/bundle"), "no es una carpeta");
    const unreadable = launch(["--no-bundle"]);
    assert.notEqual(unreadable.status, 0);
    assert.match(unreadable.stderr, /ENOTDIR/);
    await assert.rejects(report(), { code: "ENOENT" });
  },
);

test(
  "si la evidencia no se puede escribir, la receta no la anuncia",
  { skip: !POSIX },
  async () => {
    const { root, launch } = await repository();
    await mkdir(join(root, "artifacts/build.json"), { recursive: true });
    const built = launch(["--no-bundle"]);
    assert.notEqual(built.status, 0);
    assert.equal(built.stdout, "TAURI DICE\n");
    assert.match(built.stderr, /EISDIR/);
  },
);
