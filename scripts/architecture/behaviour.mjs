// C10: el comportamiento sigue intacto. Las pruebas se ejecutan y no dejan de existir.
import { filesMatching, measure, tableOf, textOf, toPosix } from "./scan.mjs";

/** @import { Measure, Modules, TestRun, Tree } from "./types.mjs" */

/**
 * Objetivo de prueba que cargo anuncia con `Running` y su resultado, si llegó a darlo.
 * @typedef {object} Target
 * @property {boolean} unit Pruebas unitarias del crate (`unittests`) o un archivo de `tests/`.
 * @property {string} source Archivo raíz, con `/`.
 * @property {string} binary Nombre del ejecutable sin sufijo, con `_`.
 * @property {{ ok: boolean, passed: number, failed: number } | undefined} result
 */

const RUNNING = /^\s*Running (unittests )?(\S+) \((.+?)\)\s*$/;
const RESULT = /^test result: (\S+)\. (\d+) passed; (\d+) failed;/;
const FAILED = /^test .* FAILED\s*$/;
const ERROR = /^error(\[E\d+\])?:/;
const INTEGRATION = /^(?:crates\/[^/]+|src-tauri)\/tests\/([^/]+\.rs)$/;

/**
 * @param {string} path Ruta del ejecutable tal como la imprime cargo.
 * @returns {string}
 */
const binaryOf = (path) =>
  (toPosix(path).split("/").at(-1) ?? "")
    .replace(/\.exe$/, "")
    .replace(/-[0-9a-f]+$/, "")
    .replaceAll("-", "_");

/**
 * @param {RegExpExecArray} running Línea `Running` ya reconocida.
 * @returns {Target}
 */
function targetOf(running) {
  const [, unit, source = "", path = ""] = running;
  return {
    unit: unit !== undefined,
    source: toPosix(source),
    binary: binaryOf(path),
    result: undefined,
  };
}

/**
 * @param {RegExpExecArray} result Línea `test result` ya reconocida.
 * @returns {{ ok: boolean, passed: number, failed: number }}
 */
function resultOf(result) {
  const [, status, passed = "0", failed = "0"] = result;
  return {
    ok: status === "ok",
    passed: Number(passed),
    failed: Number(failed),
  };
}

/**
 * Lee la salida de `cargo test`. Las pruebas de documentación no anuncian un objetivo con
 * `Running`: sus resultados solo suman al total.
 * @param {string} log
 * @returns {{ targets: Target[], passed: number, failures: string[], errors: string[] }}
 */
export function readTestLog(log) {
  /** @type {Target[]} */
  const targets = [];
  /** @type {Target | undefined} */
  let open;
  let passed = 0;
  const lines = log.split("\n");
  for (const line of lines) {
    const running = RUNNING.exec(line);
    const result = RESULT.exec(line);
    if (running) {
      open = targetOf(running);
      targets.push(open);
    } else if (result) {
      const read = resultOf(result);
      passed += read.passed;
      if (open) open.result = read;
      open = undefined;
    }
  }
  return {
    targets,
    passed,
    failures: lines
      .filter((line) => FAILED.test(line))
      .map((line) => line.trim()),
    errors: lines.filter((line) => ERROR.test(line)).map((line) => line.trim()),
  };
}

/**
 * @param {Target} target
 * @returns {string}
 */
const label = (target) =>
  target.unit ? `${target.binary} (${target.source})` : target.source;

/**
 * @param {Target} target
 * @returns {boolean} Si el objetivo terminó en verde y ejecutó al menos una prueba.
 */
const green = (target) =>
  target.result?.ok === true && target.result.passed > 0;

/**
 * Crates que declaran módulos de prueba y cuyo ejecutable de pruebas unitarias no consta en
 * verde: una prueba que deja de compilarse o de ejecutarse no pasa inadvertida.
 * @param {Tree} tree
 * @param {Modules} modules
 * @param {Target[]} targets
 * @returns {string[]}
 */
function silentCrates(tree, modules, targets) {
  const roots = new Set(
    modules.gated.map((file) => file.split("/src/")[0] ?? ""),
  );
  return [...roots].sort().flatMap((root) => {
    const name = tableOf(textOf(tree, `${root}/Cargo.toml`), "package")
      .flatMap((row) => /^name = "([^"]+)"$/.exec(row)?.[1] ?? [])
      .at(0);
    const binary = (name ?? "").replaceAll("-", "_");
    return targets.some((t) => t.unit && t.binary === binary && green(t))
      ? []
      : [`${root}: sus pruebas unitarias no constan en verde`];
  });
}

/**
 * Archivos de `tests/` que no constan ejecutados en verde. cargo no dice de qué crate es cada
 * uno: se exige al menos un objetivo en verde por cada archivo con ese nombre.
 * @param {Tree} tree
 * @param {Target[]} targets
 * @returns {string[]}
 */
function silentFiles(tree, targets) {
  const files = filesMatching(tree, INTEGRATION);
  return files.filter((file) => {
    const source = `tests/${INTEGRATION.exec(file)?.[1]}`;
    const same = files.filter((other) => other.endsWith(`/${source}`)).length;
    return (
      targets.filter((t) => !t.unit && t.source === source && green(t)).length <
      same
    );
  });
}

/**
 * @param {TestRun} run
 * @param {Tree} tree
 * @param {Modules} modules
 * @returns {{ measures: Measure[], passed: number }} Las medidas y el total de pruebas en verde,
 *   que se informa sin compararlo con ninguna cifra.
 */
export function testMeasures(run, tree, modules) {
  const { targets, passed, failures, errors } = readTestLog(run.log);
  const broken = [
    ...(run.failed ? ["cargo test termina con error o no dejó registro"] : []),
    ...errors,
    ...(targets.length === 0 ? ["ningún objetivo de prueba ejecutado"] : []),
    ...targets
      .filter((t) => !t.result)
      .map((t) => `${label(t)}: sin resultado`),
  ];
  const failing = [
    ...failures,
    ...targets
      .filter((t) => t.result && !t.result.ok)
      .map((t) => `${label(t)}: ${t.result?.failed} pruebas fallan`),
  ];
  const measures = [
    measure("C10", "La ejecución de las pruebas falla", broken),
    measure("C10", "Pruebas que fallan", failing),
    measure(
      "C10",
      "Objetivos de prueba que no ejecutan ninguna prueba",
      targets.filter((t) => t.result?.passed === 0).map(label),
    ),
    measure(
      "C10",
      "Crates con pruebas declaradas que no se ejecutan",
      silentCrates(tree, modules, targets),
    ),
    measure(
      "C10",
      "Pruebas de integración que no se ejecutan",
      silentFiles(tree, targets),
    ),
  ];
  return { measures, passed };
}

// La dorada del contrato IPC: las acciones en un archivo y las pantallas en otro.
const GOLDEN_ACTIONS = "crates/desktop/tests/ipc_golden.rs";
const GOLDEN_VIEWS = "crates/desktop/tests/ipc_golden_views.rs";
const ACTION = "crates/desktop/src/action.rs";
const VIEW = "crates/desktop/src/view/mod.rs";

/**
 * La dorada del contrato IPC nombra cada acción y cada pantalla que el núcleo define.
 * @param {Tree} tree
 * @returns {Measure}
 */
export function goldenMeasure(tree) {
  const name = "Acciones o pantallas que la dorada no cubre";
  const missing = [GOLDEN_ACTIONS, GOLDEN_VIEWS].filter(
    (file) => tree.get(file) === undefined,
  );
  if (missing.length > 0)
    return measure(
      "C10",
      name,
      missing.map((file) => `falta ${file}`),
    );
  const goldenActions = textOf(tree, GOLDEN_ACTIONS);
  const goldenViews = textOf(tree, GOLDEN_VIEWS);
  // Nombre de cada acción: las ramas de `Action::name`.
  const actions = [
    ...textOf(tree, ACTION).matchAll(
      /Self::[A-Za-z]+(?:\(_\)| \{\}) => "([a-z_]+)"/g,
    ),
  ].flatMap((match) => match[1] ?? []);
  // Pantallas: variantes de `Screen`, serializadas en snake_case.
  const view = textOf(tree, VIEW);
  const body = view.slice(view.indexOf("pub enum Screen {"));
  const screens = [
    ...body
      .slice(0, body.indexOf("\n}\n"))
      .matchAll(/^ {4}([A-Z][A-Za-z]+) \{/gm),
  ]
    .flatMap((match) => match[1] ?? [])
    .map((screen) =>
      screen.replace(
        /[A-Z]/g,
        (letter, at) => (at ? "_" : "") + letter.toLowerCase(),
      ),
    );
  /**
   * @param {string} golden
   * @param {string} tag
   */
  const covered = (golden, tag) => golden.includes(`"type":"${tag}"`);
  return measure("C10", name, [
    ...(actions.length === 0 ? ["Action::name no tiene ramas legibles"] : []),
    ...(screens.length === 0 ? ["Screen no tiene variantes legibles"] : []),
    ...actions
      .filter((a) => !covered(goldenActions, a))
      .map((a) => `acción sin caso en la dorada: ${a}`),
    ...screens
      .filter((s) => !covered(goldenViews, s))
      .map((s) => `pantalla sin caso en la dorada: ${s}`),
  ]);
}
