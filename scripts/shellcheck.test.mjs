import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import {
  copyFile,
  mkdir,
  mkdtemp,
  readFile,
  rm,
  writeFile,
} from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { run } from "./lib/process.mjs";
import { POSIX, fakeCommands } from "./testing.mjs";

// El ShellCheck sustituto dice la versión que se le indique, anota cada análisis y guarda una
// copia del guion de las acciones compuestas; si se le pide, envía TERM a quien lo lanzó.
const SHELLCHECK = `
if [ "$1" = --version ]; then
  printf 'ShellCheck - shell script analysis tool\\nversion: %s\\n' "\${FAKE_VERSION:-9.9.9}"
  exit 0
fi
printf '%s\\n' "$*" >>"$FAKE_LOG"
case "$1" in scripts/*) exit 0 ;; esac
cp "$1" "$FAKE_COPY"
[ -z "\${FAKE_SIGNAL:-}" ] || kill -TERM "$PPID"
exit "\${FAKE_STATUS:-0}"`;
const TWO_RUNS = `runs:
  using: composite
  steps:
    - shell: bash
      run: npm ci
    - name: Otra
      shell: bash
      env:
        TOOLS: \${{ inputs.tools }}
      run: sh scripts/cargo-tools.sh "$TOOLS"
`;

/** @type {string} */
let directory;
/** @type {string} */
let path;
before(async () => {
  directory = await mkdtemp(join(tmpdir(), "sealedlines-shellcheck-"));
  path = await fakeCommands(join(directory, "bin"), { shellcheck: SHELLCHECK });
});
after(() => rm(directory, { recursive: true }));

/**
 * Repositorio sintético con el guion real y una acción compuesta, y lo que pasa al analizarlo.
 * @param {string} name
 * @param {string} action Contenido de su `action.yml`.
 * @param {Record<string, string>} [extra]
 */
async function analyse(name, action, extra = {}) {
  const root = join(directory, name);
  await mkdir(join(root, "scripts"), { recursive: true });
  await mkdir(join(root, ".github/actions/una"), { recursive: true });
  for (const script of ["shellcheck.sh", "version.sh", "file-limit.sh"])
    await copyFile(`scripts/${script}`, join(root, "scripts", script));
  await writeFile(join(root, "scripts/tools.properties"), "shellcheck=9.9.9\n");
  await writeFile(join(root, ".github/actions/una/action.yml"), action);
  const log = join(root, "analizado.log");
  const copy = join(root, "acciones.sh");
  await writeFile(log, "");
  const result = run("sh", [join(root, "scripts/shellcheck.sh")], {
    env: {
      ...process.env,
      PATH: path,
      FAKE_LOG: log,
      FAKE_COPY: copy,
      ...extra,
    },
  });
  const analysed = (await readFile(log, "utf8")).split("\n").filter(Boolean);
  return { ...result, analysed, copy };
}

test(
  "analiza los guiones y, como un guion de bash, cada paso run de las acciones",
  { skip: !POSIX },
  async () => {
    const result = await analyse("dos", TWO_RUNS);
    assert.equal(result.status, 0, result.stderr);
    assert.equal(
      result.stdout,
      "ShellCheck 9.9.9: guiones de shell y 2 pasos run de las acciones compuestas sin avisos\n",
    );
    const [scripts, actions, ...rest] = result.analysed;
    assert.equal(
      scripts,
      "scripts/file-limit.sh scripts/shellcheck.sh scripts/version.sh",
    );
    assert.deepEqual(rest, []);
    assert.equal(
      await readFile(result.copy, "utf8"),
      [
        "#!/bin/bash",
        "# .github/actions/una/action.yml:5",
        "npm ci",
        "# .github/actions/una/action.yml:10",
        'sh scripts/cargo-tools.sh "$TOOLS"',
        "",
      ].join("\n"),
    );
    // El guion intermedio es un temporal y no queda.
    assert.equal(existsSync(String(actions)), false);
  },
);

test(
  "sin ningún paso run leído falla: no habría analizado nada",
  { skip: !POSIX },
  async () => {
    const result = await analyse(
      "ninguno",
      "runs:\n  using: composite\n  steps: []\n",
    );
    assert.equal(result.status, 1);
    assert.equal(
      result.stderr,
      "No se leyó ningún paso run de las acciones compuestas.\n",
    );
    assert.equal(result.stdout, "");
    // Solo se analizaron los guiones: el de las acciones, vacío, no llegó a ShellCheck.
    assert.equal(result.analysed.length, 1);
  },
);

test(
  "un paso run de varias líneas o con una expresión se rechaza con su línea",
  { skip: !POSIX },
  async () => {
    const block = await analyse(
      "bloque",
      "runs:\n  steps:\n    - run: |\n        npm ci\n",
    );
    assert.equal(block.status, 1);
    assert.match(
      block.stderr,
      /^\.github\/actions\/una\/action\.yml:3: el paso run ocupa varias líneas/,
    );
    const expression = await analyse(
      "expresion",
      "runs:\n  steps:\n    - run: echo ${{ inputs.tools }}\n",
    );
    assert.equal(expression.status, 1);
    assert.match(
      expression.stderr,
      /^\.github\/actions\/una\/action\.yml:3: el paso run lleva una expresión/,
    );
    for (const result of [block, expression])
      assert.equal(result.analysed.length, 1);
    // Con otros pasos bien escritos al lado, el que no vale sigue deteniendo el análisis.
    for (const wrong of ["|\n        npm ci", "echo ${{ inputs.tools }}"]) {
      const mixed = await analyse(
        "mezcla",
        `runs:\n  steps:\n    - run: npm ci\n    - run: ${wrong}\n    - run: npm test\n`,
      );
      assert.equal(mixed.status, 1, wrong);
      assert.equal(mixed.stdout, "");
      assert.equal(mixed.analysed.length, 1, wrong);
    }
    // Un solo paso leído basta para analizar.
    const single = await analyse("uno", "runs:\n  steps:\n    - run: npm ci\n");
    assert.equal(single.status, 0, single.stderr);
    assert.match(single.stdout, / y 1 pasos run /);
  },
);

test(
  "con otra versión de ShellCheck no analiza nada",
  { skip: !POSIX },
  async () => {
    const result = await analyse("version", TWO_RUNS, {
      FAKE_VERSION: "9.9.8",
    });
    assert.equal(result.status, 1);
    assert.equal(
      result.stderr,
      "Hace falta ShellCheck 9.9.9 (instalado: 9.9.8).\n",
    );
    assert.deepEqual(result.analysed, []);
  },
);

test(
  "un aviso de ShellCheck en las acciones es el estado del guion",
  { skip: !POSIX },
  async () => {
    const result = await analyse("aviso", TWO_RUNS, { FAKE_STATUS: "1" });
    assert.equal(result.status, 1);
    assert.equal(result.stdout, "");
  },
);

test(
  "una señal detiene el guion, que no da el análisis por bueno, y borra su temporal",
  { skip: !POSIX },
  async () => {
    const result = await analyse("senal", TWO_RUNS, { FAKE_SIGNAL: "1" });
    assert.equal(result.status, 1);
    assert.equal(result.stdout, "");
    assert.equal(result.analysed.length, 2);
    assert.equal(existsSync(String(result.analysed[1])), false);
  },
);
