// Qué lleva el tope de tamaño por archivo de `scripts/file-limit.sh` y qué no. Un guion, un
// paso de un flujo o una receta nueva que compile o pruebe sin él pone esta prueba en rojo, y
// también uno que aquí no conste: hay que decidirlo, no olvidarlo.
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const ROOT = fileURLToPath(new URL("..", import.meta.url));
/** @param {string} path Ruta desde la raíz del repositorio. */
const read = (path) => readFileSync(join(ROOT, path), "utf8");

/** Guiones que no se ejecutan: los incluyen otros. */
const SOURCED = ["cargo-jobs.sh", "file-limit.sh"];
/** Guiones que se ejecutan sin el tope, cada uno con su motivo (los mismos de `BUILD.md`). */
const UNLIMITED = {
  "version.sh": "solo lee una versión fijada y la imprime",
  "disk-budget.sh": "solo mide con `du`; no escribe ningún archivo",
  "target-clean.sh": "solo borra",
  "android-sdk.sh":
    "instala el SDK de Android en un ejecutor de GitHub; no compila ni prueba",
  "recipe-tools.sh":
    "descarga ShellCheck y actionlint en un ejecutor de GitHub y comprueba su huella",
  "windows-perl.sh": "solo se ejecuta en Windows, donde el tope no existe",
};
/** Recetas de npm que los flujos lanzan sin el tope: ni compilan ni lanzan cargo. */
const LOOSE_RECIPES = {
  versions: "solo lee los manifiestos y los coteja",
  "build:verify-html": "escribe un único archivo, la página de Verify",
  "test:verify-html": "abre esa página y la compara; no compila",
};
/** Recetas de `BUILD.md` que compilan y se lanzan a mano con `npm run`. */
const COMPILING_RECIPES = ["check", "package", "rebuild"];

const INCLUDE =
  /^\. (?:scripts\/file-limit\.sh|"\$\(dirname "\$0"\)\/file-limit\.sh")$/m;
// Lo que compila, prueba o lanza un guion del repositorio. Pedir la versión no es lanzar.
const LAUNCH =
  /(?<![\w./-])(?:sh scripts\/([\w-]+\.sh)|npm run ([\w:-]+)|(?:cargo|node|npx|vitest|tauri|(?:\.\/)?gradlew?|xcodebuild|npm (?:--prefix \S+ )?(?:run|test|exec))(?! --?version))(?![\w.-])/g;
const WRAPPER = "sh scripts/limited.sh ";

const scripts = readdirSync(join(ROOT, "scripts")).filter((name) =>
  name.endsWith(".sh"),
);
const limited = scripts.filter(
  (name) => !SOURCED.includes(name) && !(name in UNLIMITED),
);
/** @type {Record<string, string>} */
const recipes = JSON.parse(read("package.json")).scripts;

/**
 * @param {string} recipe Nombre de una receta de `package.json`.
 * @returns {boolean} Si la lanza un guion que lleva el tope.
 */
const limitedRecipe = (recipe) =>
  limited.some((name) => recipes[recipe]?.startsWith(`sh scripts/${name}`));

/**
 * Si lo que casa con `LAUNCH` lleva el tope o consta que no lo necesita.
 * @param {string | undefined} script Guion de `scripts/`, si lo que se lanza es uno.
 * @param {string | undefined} recipe Receta de npm, si lo que se lanza es una.
 * @param {boolean} wrapped Si va detrás de `sh scripts/limited.sh`.
 */
function covered(script, recipe, wrapped) {
  if (script !== undefined)
    return limited.includes(script) || script in UNLIMITED;
  if (
    recipe !== undefined &&
    (limitedRecipe(recipe) || recipe in LOOSE_RECIPES)
  )
    return true;
  return wrapped;
}

/**
 * Lo que un texto lanza sin el tope: órdenes sueltas, guiones que no constan y recetas de npm
 * que ni lo llevan ni están entre las que no lo necesitan.
 * @param {string} text Una orden o varias líneas de ellas.
 * @returns {{ order: string, index: number }[]} Cada una, con su posición en el texto.
 */
function withoutLimit(text) {
  const found = [];
  for (const match of text.matchAll(LAUNCH)) {
    const [order, script, recipe] = match;
    const wrapped = text.slice(0, match.index).endsWith(WRAPPER);
    if (!covered(script, recipe, wrapped))
      found.push({ order, index: match.index });
  }
  return found;
}

/** @param {string} text */
const unlimited = (text) => withoutLimit(text).map(({ order }) => order);

/**
 * Líneas de un guion de shell que empiezan lanzando algo sin el tope; las que solo nombran una
 * herramienta (un comentario, una lista, un mensaje) no cuentan.
 * @param {string} text
 * @returns {string[]}
 */
const launching = (text) =>
  text
    .split("\n")
    .filter((line) => withoutLimit(line)[0]?.index === line.search(/\S/));

/**
 * Líneas de un bloque `|` de YAML: las que siguen sangradas más que su clave, sin las vacías
 * ni las de comentario.
 * @param {string[]} following Líneas que siguen a la clave.
 * @param {number} indent Sangría de la clave.
 * @returns {string[]}
 */
function block(following, indent) {
  const end = following.findIndex(
    (line) => line.trim() !== "" && line.search(/\S/) <= indent,
  );
  return following
    .slice(0, end === -1 ? following.length : end)
    .map((line) => line.trim())
    .filter((line) => line !== "" && !line.startsWith("#"));
}

/**
 * Órdenes de los pasos `run` de un flujo o de una acción compuesta, y de las entradas `script`
 * de una acción ajena.
 * @param {string} yaml
 * @returns {string[]}
 */
function orders(yaml) {
  const lines = yaml.split("\n");
  return lines.flatMap((line, index) => {
    const key = /^(\s*)(?:- )?(?:run|script):\s*(.*)$/.exec(line);
    if (!key) return [];
    const [, indent = "", value = ""] = key;
    if (/^[|>]/.test(value))
      return block(lines.slice(index + 1), indent.length);
    // Sin valor es el mapa `defaults: run:`, no un paso.
    return value === "" ? [] : [value];
  });
}

test("la prueba reconoce una orden sin tope y lee los pasos de un flujo", () => {
  assert.deepEqual(unlimited("cargo test --locked"), ["cargo"]);
  assert.deepEqual(unlimited("mkdir -p a && cargo run -p x"), ["cargo"]);
  assert.deepEqual(unlimited("npm run interop"), ["npm run interop"]);
  assert.deepEqual(unlimited("npm test"), ["npm test"]);
  assert.deepEqual(unlimited("npm --prefix verify run test:core"), [
    "npm --prefix verify run",
  ]);
  assert.deepEqual(unlimited("node scripts/package.mjs"), ["node"]);
  assert.deepEqual(unlimited("./gradlew assemble"), ["./gradlew"]);
  assert.deepEqual(unlimited("xcodebuild test"), ["xcodebuild"]);
  assert.deepEqual(unlimited("sh scripts/nuevo.sh"), ["sh scripts/nuevo.sh"]);
  assert.deepEqual(unlimited("sh scripts/file-limit.sh"), [
    "sh scripts/file-limit.sh",
  ]);
  for (const fine of [
    "sh scripts/limited.sh cargo run -p x",
    "sh scripts/limited.sh npm run interop",
    "sh scripts/check.sh",
    "npm run package -- --bundles deb",
    'npm install --global "npm@$(sh scripts/version.sh npm)"',
    "xcodebuild -version",
    "node --version > /evidence/node.txt",
    "npm ci",
    'sh scripts/cargo-tools.sh "$TOOLS"',
  ])
    assert.deepEqual(unlimited(fine), [], fine);
  assert.deepEqual(launching("# cargo test\n  cargo build\nfor t in cargo"), [
    "  cargo build",
  ]);
  assert.deepEqual(
    orders(
      [
        "defaults:",
        "  run:",
        "    shell: bash",
        "steps:",
        "  - run: uno",
        "  - name: Dos",
        "    run: |",
        "      # comentario",
        "      dos",
        "",
        "      tres",
        "    env:",
        "      A: b",
        "  - uses: x",
        "    with:",
        "      script: cuatro",
      ].join("\n"),
    ),
    ["uno", "dos", "tres", "cuatro"],
  );
});

test("cada guion que se ejecuta incluye el tope antes de lanzar nada, o consta por qué no", () => {
  assert.ok(limited.includes("limited.sh") && limited.includes("check.sh"));
  for (const name of limited) {
    const text = read(`scripts/${name}`);
    const include = INCLUDE.exec(text);
    assert.ok(include, `scripts/${name} no incluye scripts/file-limit.sh`);
    // Antes del tope solo cabe lanzar lo que consta que no lo necesita.
    assert.deepEqual(
      launching(text.slice(0, include.index)),
      [],
      `scripts/${name}, antes del tope`,
    );
  }
  for (const name of [...SOURCED, ...Object.keys(UNLIMITED)]) {
    assert.ok(scripts.includes(name), `scripts/${name} ya no existe`);
    assert.doesNotMatch(read(`scripts/${name}`), INCLUDE, name);
  }
});

test("cada paso de los flujos y de las acciones compuestas que lanza algo lleva el tope", () => {
  const files = [
    ...readdirSync(join(ROOT, ".github/workflows")).map(
      (name) => `.github/workflows/${name}`,
    ),
    ...readdirSync(join(ROOT, ".github/actions")).map(
      (name) => `.github/actions/${name}/action.yml`,
    ),
  ];
  const launched = [];
  for (const file of files)
    for (const order of orders(read(file))) {
      assert.deepEqual(unlimited(order), [], `${file}: ${order}`);
      launched.push(order);
    }
  // Los pasos se leen de verdad: están el control completo y los dos que eran órdenes sueltas.
  assert.ok(launched.includes("sh scripts/check.sh"));
  assert.ok(
    launched.includes(
      "mkdir -p artifacts/interop && sh scripts/limited.sh cargo run --locked -p sealedlines-protocol --example interop_generate -- artifacts/interop",
    ),
  );
  assert.ok(
    launched.includes(
      "sh scripts/ignored-test.sh sealedlines-protocol interop_cross_platform",
    ),
  );
  // Ninguna salvedad sobra: cada receta suelta la lanza algún paso, tal cual.
  for (const recipe of Object.keys(LOOSE_RECIPES)) {
    assert.ok(
      launched.some((order) => order.startsWith(`npm run ${recipe}`)),
      `Ningún flujo lanza npm run ${recipe}`,
    );
    assert.equal(limitedRecipe(recipe), false, recipe);
  }
});

test("las recetas de npm que compilan se lanzan desde un guion con el tope", () => {
  for (const recipe of COMPILING_RECIPES)
    assert.ok(limitedRecipe(recipe), `npm run ${recipe}: ${recipes[recipe]}`);
});

test("dentro del contenedor Linux, el usuario que compila pone el tope antes de lanzar nada", () => {
  const text = read("scripts/linux-container.sh");
  // El tope del equipo es otro: va antes de lanzar el contenedor y no llega dentro.
  assert.match(text.slice(0, text.indexOf("<<'CONTAINER'")), INCLUDE);
  const container = text.slice(
    text.indexOf("<<'CONTAINER'"),
    text.indexOf("\nCONTAINER\n"),
  );
  const body = /\nunprivileged\(\) \{\n([\s\S]*?)\n\}\n/.exec(container)?.[1];
  assert.ok(body, "Falta la función unprivileged");
  const include = INCLUDE.exec(body);
  assert.ok(include, "unprivileged no incluye scripts/file-limit.sh");
  assert.deepEqual(launching(body.slice(0, include.index)), []);
  // Es ahí donde se compila: fuera de esa función el contenedor solo se prepara.
  assert.ok(body.slice(include.index).includes("sh scripts/functional.sh"));
  assert.deepEqual(launching(container.replace(body, "")), []);
});
