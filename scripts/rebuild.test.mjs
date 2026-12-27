import assert from "node:assert/strict";
import {
  mkdtemp,
  mkdir,
  writeFile,
  copyFile,
  cp,
  readFile,
  readdir,
  rm,
} from "node:fs/promises";
import { tmpdir } from "node:os";
import { basename, dirname, join } from "node:path";
import { spawnSync } from "node:child_process";
import { after, before, test } from "node:test";
import { POSIX, fakeCommands } from "./testing.mjs";

const INHERITED = [
  "SEALEDLINES_REVISION",
  "SEALEDLINES_SOURCE_DIRTY",
  "SOURCE_DATE_EPOCH",
];
/**
 * Sustituto de `scripts/package.mjs`: no compila; deja en su informe la revisión, un ejecutable
 * y una web ficticios y, bajo `test`, lo que vio del clon en el que se lanzó.
 */
const PACKAGE = `
import { mkdir, readFile, readdir, stat, writeFile } from "node:fs/promises";
import { spawnSync } from "node:child_process";
import { basename, join } from "node:path";
const rev = spawnSync("git", ["rev-parse", "HEAD"], { encoding: "utf8" }).stdout.trim();
const name = basename(process.cwd());
const b = name === "B";
const mode = process.env.SL_REBUILD_TEST;
console.log("PAQUETE DICE " + name);
if (b && mode === "absent") process.exit(0);
await mkdir("artifacts", { recursive: true });
if (mode === "unreadable") {
  await writeFile("artifacts/build.json", b ? "[]" : "{");
  process.exit(0);
}
let links = 0;
for (const entry of await readdir(".git/objects", { recursive: true, withFileTypes: true }))
  if (entry.isFile()) links = Math.max(links, (await stat(join(entry.parentPath, entry.name))).nlink);
const interim = b
  ? JSON.parse(await readFile(join(process.env.SL_REBUILD_ROOT, "artifacts/rebuild.json"), "utf8"))
  : null;
const test = {
  args: process.argv.slice(2),
  target: process.env.CARGO_TARGET_DIR,
  inherited: ${JSON.stringify(INHERITED)}.filter((key) => key in process.env),
  kept: process.env.SL_REBUILD_KEPT ?? null,
  cwd: process.cwd(),
  links,
  npm: await readFile("npm-llamada.txt", "utf8"),
  interim,
};
await writeFile("artifacts/build.json", JSON.stringify({
  revision: mode === "revision" ? "0".repeat(40) : rev,
  revisionAtEnd: rev,
  dirty: false,
  sourceChangedDuringBuild: false,
  platform: process.platform + "-" + process.arch,
  executable: { sha256: (b && mode === "different" ? "b" : "a").repeat(64) },
  web: [{ path: "index.html", sha256: "c".repeat(64) }],
  test,
}));
if (b && mode === "failed") process.exit(1);
`;
/** Sustituto de npm: anota en el clon cómo lo llamaron. */
const NPM = `
import { writeFileSync } from "node:fs";
import { basename } from "node:path";
writeFileSync("npm-llamada.txt", process.argv.slice(2).join(" "));
if (process.env.SL_REBUILD_TEST === "npm" && basename(process.cwd()) === "B") process.exit(1);
`;
const FAILED = "Reconstrucción fallida: consulta artifacts/rebuild.json.";
const DONE =
  "Dos clones de la revisión prevista: ejecutable y web coinciden; no se comparan instaladores.";
const TAG = `${process.platform}-${process.arch}`;

const root = await mkdtemp(join(tmpdir(), "sealedlines-rebuild-test-"));
// Temporal propio de la receta: lo que deje en él tras terminar es una fuga.
const temporary = await mkdtemp(join(tmpdir(), "sealedlines-rebuild-tmp-"));
const TEMPORARY = { TMPDIR: temporary, TMP: temporary, TEMP: temporary };
/**
 * @param {[command: string, ...args: string[]]} command
 * @param {NodeJS.ProcessEnv} [env]
 * @param {string} [cwd]
 */
const run = ([command, ...args], env = {}, cwd = root) =>
  spawnSync(command, args, {
    cwd,
    env: { ...process.env, ...env },
    encoding: "utf8",
  });
/**
 * Ejecuta la receta con los sustitutos en el modo indicado.
 * @param {string} mode
 * @param {NodeJS.ProcessEnv} [env]
 */
const rebuild = (mode, env = {}) =>
  run([process.execPath, "scripts/rebuild.mjs"], {
    ...TEMPORARY,
    npm_execpath: join(root, "npm-fixture.mjs"),
    CARGO_TARGET_DIR: join(root, "target-heredado"),
    SEALEDLINES_REVISION: "revisión heredada incorrecta",
    SEALEDLINES_SOURCE_DIRTY: "true",
    SOURCE_DATE_EPOCH: "1",
    SL_REBUILD_KEPT: "se conserva",
    SL_REBUILD_ROOT: root,
    SL_REBUILD_TEST: mode,
    ...env,
  });
/** @param {string} name */
const read = async (name) =>
  JSON.parse(await readFile(join(root, "artifacts", name), "utf8"));
/** Revisión del repositorio de ensayo, que cada informe debe citar. */
let revision = "";

/**
 * Deja en una carpeta la receta y sus sustitutos, con Git iniciado.
 * @param {string} directory
 */
async function stage(directory) {
  await mkdir(join(directory, "scripts"));
  await copyFile("scripts/rebuild.mjs", join(directory, "scripts/rebuild.mjs"));
  await cp("scripts/lib", join(directory, "scripts/lib"), { recursive: true });
  await writeFile(join(directory, ".gitignore"), "artifacts/\n");
  await writeFile(join(directory, "scripts/package.mjs"), PACKAGE);
  await writeFile(join(directory, "npm-fixture.mjs"), NPM);
  for (const args of [
    ["init", "--quiet"],
    ["config", "user.name", "Ensayo sintético"],
    ["config", "user.email", "ensayo@example.invalid"],
    ["add", "."],
  ])
    assert.equal(run(["git", ...args], {}, directory).status, 0);
}

before(async () => {
  await stage(root);
  assert.equal(
    run(["git", "commit", "--quiet", "-m", "Receta sintética"]).status,
    0,
  );
  revision = run(["git", "rev-parse", "HEAD"]).stdout.trim();
});
after(async () => {
  await rm(root, { recursive: true });
  await rm(temporary, { recursive: true });
});

/**
 * Lo que debe quedar de un intento, además de su nombre.
 * @typedef {{ status: string, valid: boolean, step?: string, reason?: string, evidence?: string }} Expected
 */
/** @type {Expected} */
const OK = { status: "completed", valid: true };
const ABSENT = "artifacts/build.json: ENOENT";
const REVISION = "revision distinta de la prevista";
/**
 * Por modo de los sustitutos: qué se comprueba, cómo queda cada intento, si coinciden ejecutable
 * y web, y cuántos informes se recogen.
 * @type {Record<string, { title: string, attempts: [Expected, Expected], equal: [boolean, boolean], builds: number }>}
 */
const CASES = {
  good: {
    title:
      "dos reconstrucciones iguales validan, aisladas y sin heredar revisión ni destino",
    attempts: [OK, OK],
    equal: [true, true],
    builds: 2,
  },
  different: {
    title: "dos ejecutables distintos no validan",
    attempts: [OK, OK],
    equal: [false, true],
    builds: 2,
  },
  revision: {
    title:
      "una revisión distinta de la prevista queda como evidencia de los dos intentos",
    attempts: [
      { status: "completed", valid: false, evidence: REVISION },
      { status: "completed", valid: false, evidence: REVISION },
    ],
    equal: [true, true],
    builds: 2,
  },
  failed: {
    title: "un empaquetado que falla anota el paso y el motivo",
    attempts: [
      OK,
      { status: "failed", step: "package", reason: "estado 1", valid: true },
    ],
    equal: [true, true],
    builds: 2,
  },
  absent: {
    title: "un informe ausente se anota sin rutas",
    attempts: [OK, { status: "completed", valid: false, evidence: ABSENT }],
    equal: [false, false],
    builds: 1,
  },
  unreadable: {
    title: "un informe que no es JSON, o no es un objeto, no se recoge",
    attempts: [
      {
        status: "completed",
        valid: false,
        evidence: "artifacts/build.json: JSON no válido",
      },
      {
        status: "completed",
        valid: false,
        evidence: "artifacts/build.json: no es un objeto",
      },
    ],
    equal: [false, false],
    builds: 0,
  },
  npm: {
    title: "una instalación que falla detiene ese clon antes de empaquetar",
    attempts: [
      OK,
      {
        status: "failed",
        step: "npm ci",
        reason: "estado 1",
        valid: false,
        evidence: ABSENT,
      },
    ],
    equal: [false, false],
    builds: 1,
  },
};

/**
 * Líneas que la receta escribe por un intento que no quedó bien.
 * @param {string} name
 * @param {Expected} attempt
 */
const complaints = (name, { step, reason, evidence }) => [
  ...(step === undefined
    ? []
    : [`Reconstrucción ${name}: falló el paso «${step}» (${reason}).`]),
  ...(evidence === undefined
    ? []
    : [`Reconstrucción ${name}: evidencia no válida (${evidence}).`]),
];

/**
 * Comprueba lo que un clon vio: aislado del entorno heredado y preparado como dice la receta.
 * @param {any} build Informe de un clon.
 * @param {string} name
 */
function assertIsolated(build, name) {
  const { test: seen } = build;
  assert.deepEqual(seen.args, ["--no-bundle"]);
  assert.equal(seen.npm, "ci");
  assert.deepEqual(seen.inherited, []);
  assert.equal(seen.kept, "se conserva");
  assert.equal(basename(seen.cwd), name);
  assert.match(basename(dirname(seen.cwd)), /^sealedlines-rebuild-/);
  assert.equal(basename(dirname(dirname(seen.cwd))), basename(temporary));
  // El destino de Cargo es el del clon, no el heredado (la ruta puede diferir en un enlace).
  assert.deepEqual(seen.target.split(/[\\/]/).slice(-3), [
    basename(dirname(seen.cwd)),
    name,
    "target",
  ]);
  // Con enlaces duros el clon compartiría objetos con el repositorio de origen.
  assert.equal(seen.links, 1);
}

for (const [mode, expected] of Object.entries(CASES))
  test(`reconstrucción: ${expected.title}`, async () => {
    const p = rebuild(mode);
    const good = mode === "good";
    const attempts = expected.attempts.map((attempt, index) => ({
      name: ["A", "B"][index],
      ...attempt,
    }));
    assert.equal(p.status, good ? 0 : 1, p.stderr);
    assert.deepEqual(
      p.stderr.split("\n").filter(Boolean),
      good
        ? []
        : [
            ...attempts.flatMap((attempt) =>
              complaints(String(attempt.name), attempt),
            ),
            FAILED,
          ],
    );
    assert.deepEqual(p.stdout.split("\n").filter(Boolean), [
      "PAQUETE DICE A",
      ...(mode === "npm" ? [] : ["PAQUETE DICE B"]),
      ...(good ? [DONE] : []),
    ]);
    const text = await readFile(join(root, "artifacts/rebuild.json"), "utf8");
    const report = JSON.parse(text);
    assert.equal(text, `${JSON.stringify(report, null, 2)}\n`);
    const evidence = [];
    for (const name of ["A", "B"].slice(0, expected.builds)) {
      const file = join(root, `artifacts/rebuild-${name}.json`);
      const saved = await readFile(file, "utf8");
      evidence.push(JSON.parse(saved));
      assert.equal(saved, `${JSON.stringify(evidence.at(-1), null, 2)}\n`);
      assertIsolated(evidence.at(-1), name);
    }
    // La evidencia de una ejecución anterior no se queda como si fuera de esta.
    for (const name of ["A", "B"].slice(expected.builds))
      await assert.rejects(read(`rebuild-${name}.json`), { code: "ENOENT" });
    assert.deepEqual(report, {
      platform: TAG,
      revision,
      executableEqual: expected.equal[0],
      webEqual: expected.equal[1],
      valid: good,
      attempts,
      builds: evidence,
    });
    // Ningún motivo lleva rutas del temporal ni del ensayo.
    const recorded = JSON.stringify(report.attempts);
    assert.ok(!recorded.includes(root));
    assert.ok(!recorded.includes("sealedlines-rebuild-"));
    // Los clones y sus `target` no quedan en el temporal, tampoco si la reconstrucción falla.
    assert.deepEqual(await readdir(temporary), []);
  });

test("reconstrucción: cada intento se anota al terminar, antes de empezar el siguiente", async () => {
  assert.equal(rebuild("good").status, 0);
  const a = await read("rebuild-A.json");
  const b = await read("rebuild-B.json");
  assert.equal(a.test.interim, null);
  // Lo que había en `artifacts/rebuild.json` mientras se compilaba el segundo clon.
  assert.deepEqual(b.test.interim, {
    platform: TAG,
    revision,
    executableEqual: false,
    webEqual: false,
    valid: false,
    attempts: [{ name: "A", ...OK }],
    builds: [a],
  });
});

test("reconstrucción: si algo lanza a medias, el temporal tampoco queda", async () => {
  // Un resumen que no se puede escribir: `artifacts/rebuild.json` es una carpeta.
  const summary = join(root, "artifacts/rebuild.json");
  await rm(summary, { force: true });
  await mkdir(summary, { recursive: true });
  try {
    const p = rebuild("good");
    assert.notEqual(p.status, 0);
    assert.match(p.stderr, /EISDIR|EPERM|EACCES/);
    assert.deepEqual(await readdir(temporary), []);
  } finally {
    await rm(summary, { recursive: true });
  }
});

for (const [step, command] of /** @type {[string, string][]} */ ([
  ["git clone", "clone"],
  ["git checkout", "checkout"],
]))
  test(
    `reconstrucción: si falla «${step}», se anota ese paso en los dos intentos y no se sigue`,
    { skip: !POSIX },
    async () => {
      const git = run(["sh", "-c", "command -v git"]).stdout.trim();
      const path = await fakeCommands(
        join(root, "..", basename(root) + "-git"),
        {
          git: `[ "$1" != "${command}" ] || exit 7\nexec "${git}" "$@"`,
        },
      );
      try {
        const p = rebuild("good", { PATH: path });
        assert.equal(p.status, 1);
        assert.equal(p.stdout, "");
        const failure = { status: "failed", step, reason: "estado 7" };
        const lines = p.stderr.split("\n").filter(Boolean);
        assert.deepEqual(lines.slice(-5), [
          ...complaints("A", { ...failure, valid: false, evidence: ABSENT }),
          ...complaints("B", { ...failure, valid: false, evidence: ABSENT }),
          FAILED,
        ]);
        assert.deepEqual((await read("rebuild.json")).attempts, [
          { name: "A", ...failure, valid: false, evidence: ABSENT },
          { name: "B", ...failure, valid: false, evidence: ABSENT },
        ]);
        assert.deepEqual(await readdir(temporary), []);
      } finally {
        await rm(join(root, "..", basename(root) + "-git"), {
          recursive: true,
        });
      }
    },
  );

test("reconstrucción: no admite argumentos y, sin commit o sin npm, no prepara nada", async () => {
  const empty = await mkdtemp(join(tmpdir(), "sealedlines-rebuild-vacio-"));
  try {
    await stage(empty);
    const launch = (
      /** @type {string[]} */ args,
      /** @type {NodeJS.ProcessEnv} */ env,
    ) => {
      /** @type {NodeJS.ProcessEnv} */
      const all = { ...process.env, ...TEMPORARY, ...env };
      if (env["npm_execpath"] === undefined) delete all["npm_execpath"];
      return spawnSync(process.execPath, ["scripts/rebuild.mjs", ...args], {
        cwd: empty,
        env: all,
        encoding: "utf8",
      });
    };
    const npm = join(empty, "npm-fixture.mjs");
    const unknown = launch(["--otra"], { npm_execpath: npm });
    assert.deepEqual(
      [unknown.status, unknown.stdout, unknown.stderr],
      [2, "", "Opción desconocida: --otra. Uso: rebuild.mjs\n"],
    );
    // Sin commit y sin npm: lo primero que falta es el commit.
    const uncommitted = launch([], {});
    assert.equal(uncommitted.status, 1);
    assert.match(
      uncommitted.stderr,
      /AssertionError.*: Se necesita un commit local\n/,
    );
    assert.equal(
      run(["git", "commit", "--quiet", "-m", "Receta"], {}, empty).status,
      0,
    );
    const direct = launch([], {});
    assert.equal(direct.status, 1);
    assert.match(direct.stderr, /AssertionError.*: Ejecuta npm run rebuild\n/);
    assert.ok(!(await readdir(empty)).includes("artifacts"));
    assert.deepEqual(await readdir(temporary), []);
  } finally {
    await rm(empty, { recursive: true });
  }
});
