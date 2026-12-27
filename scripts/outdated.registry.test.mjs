// La consulta al registro de `scripts/outdated.mjs`, con `npm` sustituido: ninguna prueba de
// este archivo sale a la red ni lanza el npm real.
import assert from "node:assert/strict";
import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { fileURLToPath } from "node:url";
import { run } from "./lib/process.mjs";
import { controlled } from "./outdated.mjs";
import { HELD, TREES } from "./outdated/review.mjs";
import { POSIX, fakeCommands, logged, present } from "./testing.mjs";

const SCRIPT = fileURLToPath(new URL("outdated.mjs", import.meta.url));
/** `npm` sustituto: anota carpeta y argumentos y responde lo que la prueba dejó para esa carpeta. */
const NPM = [
  'name=$(basename "$PWD")',
  'printf \'%s\\n\' "$name: npm $*" >>"$FAKE_LOG"',
  '[ ! -f "$FAKE_ANSWERS/$name.json" ] || cat "$FAKE_ANSWERS/$name.json"',
  '[ ! -f "$FAKE_ANSWERS/$name.status" ] || exit "$(cat "$FAKE_ANSWERS/$name.status")"',
].join("\n");
const MANIFESTS = {
  ".": { dependencies: { ajv: "8.20.0" } },
  verify: { dependencies: { ajv: "8.20.0" } },
  lint: {
    devDependencies: {
      "@eslint/js": "~9.39.5",
      eslint: "~9.39.5",
      typescript: "~6.0.3",
    },
  },
};
const UP_TO_DATE = "Dependencias de npm: ninguna versión más nueva publicada.";
const OUTDATED = {
  ajv: { current: "8.19.0", wanted: "8.19.0", latest: "8.20.0" },
};
const HELD_BACK = {
  eslint: { current: "9.39.5", wanted: "9.39.5", latest: "10.0.0" },
};
const AJV = "verify: ajv: instalada 8.19.0, hay 8.20.0";
const ESLINT = `lint: eslint 9.39.5 retenido (última 10.0.0): ${HELD.get("eslint")}`;

/**
 * Lo que npm responde en cada carpeta (`repo`, `verify`, `lint`).
 * @typedef {Record<string, [status: number, stdout: unknown]>} Answers
 */

/** @type {string} */
let base;
let count = 0;
before(async () => {
  base = await mkdtemp(join(tmpdir(), "sealedlines-outdated-registry-"));
});
after(() => rm(base, { recursive: true, force: true }));

/**
 * Repositorio de ensayo con sus tres manifiestos.
 * @param {Record<string, unknown>} [manifests] Manifiesto de cada carpeta; texto si no es JSON.
 * @returns {Promise<string>} Su raíz, que se llama `repo`.
 */
async function repository(manifests = MANIFESTS) {
  count += 1;
  const root = join(base, String(count), "repo");
  for (const [directory, manifest] of Object.entries(manifests)) {
    await mkdir(join(root, directory), { recursive: true });
    await writeFile(
      join(root, directory, "package.json"),
      typeof manifest === "string" ? manifest : JSON.stringify(manifest),
    );
  }
  return root;
}

/**
 * Lanza la orden en un repositorio de ensayo con el `npm` sustituto.
 * @param {string[]} args
 * @param {object} [given]
 * @param {Answers} [given.answers] Nada y estado 0 donde no se dice.
 * @param {Record<string, unknown>} [given.manifests]
 * @param {string} [given.actions] Valor de `GITHUB_ACTIONS`.
 * @param {boolean} [given.installed] Si hay un `npm` que lanzar.
 */
async function outdated(
  args,
  { answers = {}, manifests, actions = "", installed = true } = {},
) {
  const root = await repository(manifests);
  const fakes = join(root, "..", "sustitutos");
  const path = await fakeCommands(fakes, { npm: NPM });
  for (const [name, [status, stdout]] of Object.entries(answers)) {
    await writeFile(join(fakes, `${name}.status`), String(status));
    if (stdout !== undefined)
      await writeFile(
        join(fakes, `${name}.json`),
        typeof stdout === "string" ? stdout : JSON.stringify(stdout),
      );
  }
  const log = join(fakes, "llamadas.log");
  const result = run(process.execPath, [SCRIPT, ...args], {
    cwd: root,
    env: {
      ...process.env,
      PATH: installed ? path : join(fakes, "vacía"),
      FAKE_LOG: log,
      FAKE_ANSWERS: fakes,
      GITHUB_ACTIONS: actions,
    },
  });
  return {
    status: result.status,
    out: result.stdout.split("\n").filter(Boolean),
    err: result.stderr.split("\n").filter(Boolean),
    calls: await logged(log),
  };
}

test(
  "con todo al día la orden lo dice tras consultar los tres árboles, en su carpeta",
  { skip: !POSIX },
  async () => {
    const calls = [
      "repo: npm outdated --json",
      "verify: npm outdated --json",
      "lint: npm outdated --json",
    ];
    assert.deepEqual(await outdated([]), {
      status: 0,
      out: [UP_TO_DATE],
      err: [],
      calls,
    });
    assert.deepEqual(await outdated(["--report"], { actions: "true" }), {
      status: 0,
      out: [UP_TO_DATE],
      err: [],
      calls,
    });
    // Un listado vacío con estado 1 es un listado: no hay nada atrasado.
    const empty = await outdated([], { answers: { verify: [1, "{}\n"] } });
    assert.deepEqual(
      [empty.status, empty.out, empty.err],
      [0, [UP_TO_DATE], []],
    );
  },
);

test(
  "una versión más nueva detiene la orden; una retención solo se anota",
  { skip: !POSIX },
  async () => {
    /** @type {Answers} */
    const answers = { verify: [1, OUTDATED], lint: [1, HELD_BACK] };
    const stopped = await outdated([], { answers, actions: "true" });
    assert.deepEqual(
      [stopped.status, stopped.out, stopped.err],
      [1, [ESLINT], [AJV]],
    );
    // Las retenciones son de cada árbol: lo retenido en `lint` no lo está en `verify`.
    const elsewhere = await outdated([], {
      answers: { verify: [1, HELD_BACK] },
    });
    assert.deepEqual(
      [elsewhere.status, elsewhere.out, elsewhere.err],
      [1, [], ["verify: eslint: instalada 9.39.5, hay 10.0.0"]],
    );
    // Solo retenciones: nada atrasado.
    const held = await outdated([], { answers: { lint: [1, HELD_BACK] } });
    assert.deepEqual(
      [held.status, held.out, held.err],
      [0, [ESLINT, UP_TO_DATE], []],
    );
  },
);

test(
  "con --report lo atrasado se escribe como aviso y no detiene la orden",
  { skip: !POSIX },
  async () => {
    /** @type {Answers} */
    const answers = { verify: [1, OUTDATED], lint: [1, HELD_BACK] };
    const summary =
      "Dependencias de npm: 1 avisos del registro; no detienen este control.";
    const plain = await outdated(["--report"], { answers });
    assert.deepEqual(
      [plain.status, plain.out, plain.err],
      [0, [ESLINT, AJV, summary], []],
    );
    const annotated = await outdated(["--report"], {
      answers,
      actions: "true",
    });
    assert.deepEqual(
      [annotated.status, annotated.out, annotated.err],
      [0, [ESLINT, `::warning::${AJV}`, summary], []],
    );
  },
);

test(
  "una consulta sin listado no es un atraso ni deja decir «al día»",
  { skip: !POSIX },
  async () => {
    /** @type {Answers} */
    const answers = { repo: [1, undefined], verify: [1, OUTDATED] };
    const none = "raíz: npm outdated no dio un listado";
    const summary =
      "Dependencias de npm: 1 consultas al registro no se pudieron hacer; no se da nada por al día.";
    const stopped = await outdated([], { answers });
    assert.deepEqual(
      [stopped.status, stopped.out, stopped.err],
      [1, [], [AJV, none, summary]],
    );
    const reported = await outdated(["--report"], { answers, actions: "true" });
    assert.deepEqual(
      [reported.status, reported.out, reported.err],
      [
        0,
        [`::warning::${AJV}`, `::warning::${none}`, `::warning::${summary}`],
        [],
      ],
    );
    // Solo espacios con estado 1 tampoco es un listado.
    const blank = await outdated([], { answers: { repo: [1, " \n"] } });
    assert.deepEqual(blank.err, [none, summary]);
    // Sin npm instalado no hay salida que leer.
    const missing = await outdated([], { installed: false });
    assert.deepEqual(missing.err, [
      none,
      "verify: npm outdated no dio un listado",
      "lint: npm outdated no dio un listado",
      summary.replace("1 consultas", "3 consultas"),
    ]);
    // Lo que no es JSON se anota como consulta fallida, con el árbol.
    const garbled = await outdated([], { answers: { lint: [0, "<html>"] } });
    assert.equal(garbled.status, 1);
    assert.match(present(garbled.err[0]), /^lint: \S/);
    assert.doesNotMatch(present(garbled.err[0]), /^lint: \w*Error: /);
    assert.equal(garbled.err[1], summary);
  },
);

test(
  "sin registro la orden falla, o avisa con --report, citando solo el código de npm",
  { skip: !POSIX },
  async () => {
    // Lo que npm escribe, con estado 1, cuando el registro rechaza la conexión.
    const refused = {
      error: {
        code: "ECONNREFUSED",
        summary: "request to http://127.0.0.1:9/ajv failed, reason: ",
        detail: "This is a problem related to network connectivity.",
      },
    };
    /** @type {Answers} */
    const answers = {
      repo: [1, refused],
      verify: [1, refused],
      lint: [1, refused],
    };
    const unchecked = [
      "raíz: npm outdated no pudo consultar el registro (ECONNREFUSED)",
      "verify: npm outdated no pudo consultar el registro (ECONNREFUSED)",
      "lint: npm outdated no pudo consultar el registro (ECONNREFUSED)",
      "Dependencias de npm: 3 consultas al registro no se pudieron hacer; no se da nada por al día.",
    ];
    const stopped = await outdated([], { answers });
    assert.deepEqual(
      [stopped.status, stopped.out, stopped.err],
      [1, [], unchecked],
    );
    const reported = await outdated(["--report"], { answers });
    assert.deepEqual(
      [reported.status, reported.out, reported.err],
      [0, unchecked, []],
    );
  },
);

test(
  "lo que el repositorio controla detiene la orden también con --report, y se consulta igual",
  { skip: !POSIX },
  async () => {
    const manifests = {
      ...MANIFESTS,
      ".": { dependencies: { ajv: "^8.20.0" } },
    };
    const result = await outdated(["--report"], { manifests });
    assert.deepEqual(result, {
      status: 1,
      out: [UP_TO_DATE],
      err: [
        "raíz: ajv: ^8.20.0 no es una versión exacta",
        "raíz y verify: ajv: ^8.20.0 y 8.20.0",
      ],
      calls: [
        "repo: npm outdated --json",
        "verify: npm outdated --json",
        "lint: npm outdated --json",
      ],
    });
  },
);

test("los árboles que comparten versiones solo se cotejan si se revisan los dos", async () => {
  const [rootTree, verifyTree, lintTree] = TREES.map(present);
  const root = await repository({
    ...MANIFESTS,
    verify: { dependencies: { ajv: "8.19.0" } },
  });
  assert.deepEqual(await controlled(root, [present(lintTree)]), []);
  assert.deepEqual(await controlled(root, [present(rootTree)]), []);
  assert.deepEqual(await controlled(root, [present(verifyTree)]), []);
  assert.deepEqual(await controlled(root, TREES.slice(0, 2)), [
    "raíz y verify: ajv: 8.20.0 y 8.19.0",
  ]);
});

test("un manifiesto que no es JSON se nombra sin su ruta", async () => {
  const root = await repository({ ...MANIFESTS, verify: "{" });
  await assert.rejects(controlled(root), {
    message: "package.json: JSON no válido",
  });
});
