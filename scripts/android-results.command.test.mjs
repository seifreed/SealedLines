// La orden `scripts/android-results.mjs` sobre carpetas de informes de ensayo.
import assert from "node:assert/strict";
import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { fileURLToPath } from "node:url";
import { main, readResults } from "./android-results.mjs";
import { CAMERA_CLASSES } from "./android/results.mjs";
import { run as launch } from "./lib/process.mjs";

const PACKAGE = "org.sealedlines.verify";

/**
 * Una prueba de un informe, como la escribe Gradle.
 * @param {string} className Clase, sin paquete.
 * @param {string} name
 * @param {string} [inside] Lo que lleva dentro: nada si pasó.
 */
const testCase = (className, name, inside = "") =>
  `  <testcase name="${name}" classname="${PACKAGE}.${className}" time="0.42">${inside}</testcase>`;

/**
 * Informe de un dispositivo con las pruebas indicadas.
 * @param {string[]} cases
 */
const report = (cases) =>
  [
    "<?xml version='1.0' encoding='UTF-8' ?>",
    `<testsuite name="${PACKAGE}" tests="${cases.length}" failures="0" errors="0" skipped="0" time="12.5" timestamp="2026-12-24T10:00:00" hostname="localhost">`,
    "  <properties>",
    '    <property name="device" value="Pixel 6 (AVD) - 15" />',
    "  </properties>",
    ...cases,
    "  <system-out><![CDATA[salida con <etiquetas> sueltas y un ]> casi cierre]]></system-out>",
    "</testsuite>",
    "",
  ].join("\n");

const CAMERA = [
  testCase("CameraReleaseTest", "releasesOnPause"),
  testCase("ScanScreenTest", "readsACode"),
];
const SKIP = "\n    <skipped />\n  ";

/** @type {string} */
let directory;
before(async () => {
  directory = await mkdtemp(join(tmpdir(), "sealedlines-android-results-"));
});
after(() => rm(directory, { recursive: true }));

/**
 * Carpeta de resultados con un informe por dispositivo.
 * @param {string} name
 * @param {Record<string, string>} files Contenido por nombre de archivo.
 */
async function results(name, files) {
  const path = join(directory, name, "connected", "debug");
  await mkdir(path, { recursive: true });
  for (const [file, content] of Object.entries(files))
    await writeFile(join(path, file), content);
  return join(directory, name);
}

/**
 * Ejecuta la orden y recoge lo que escribe.
 * @param {string[]} args
 */
async function run(args) {
  const { log, error } = console;
  /** @type {string[]} */
  const out = [];
  /** @type {string[]} */
  const err = [];
  console.log = (/** @type {unknown} */ line) => void out.push(String(line));
  console.error = (/** @type {unknown} */ line) => void err.push(String(line));
  try {
    return { status: await main(args), out, err };
  } finally {
    Object.assign(console, { log, error });
  }
}

test("la orden suma los informes de todos los dispositivos, con espacios en el nombre, e ignora otros archivos", async () => {
  const path = await results("varios", {
    "TEST-Pixel 6 (AVD) - 15-_app-.xml": report([CAMERA[0] ?? ""]),
    "TEST-otro dispositivo.xml": report([
      CAMERA[1] ?? "",
      testCase("LabelsTest", "onlyBelowApi33", SKIP),
    ]),
    "notas.xml": "esto no es un informe",
    "TEST-resumen.txt": "tampoco",
  });
  assert.equal((await readResults(path)).length, 3);
  assert.deepEqual(await run([path]), {
    status: 0,
    out: [
      "Pruebas en dispositivo ejecutadas: 2",
      "Omitidas en este dispositivo:",
      `  ${PACKAGE}.LabelsTest.onlyBelowApi33`,
    ],
    err: [],
  });
});

test("la orden termina con 1 sin resultados, con la carpeta ausente o con las pruebas de cámara omitidas", async () => {
  const none =
    "Las pruebas en dispositivo no dejaron ninguna prueba ejecutada.";
  assert.deepEqual(await run([join(directory, "no-existe")]), {
    status: 1,
    out: ["Pruebas en dispositivo ejecutadas: 0"],
    err: [none],
  });
  const empty = await results("vacia", { "TEST-a.xml": report([]) });
  assert.deepEqual((await run([empty])).err, [none]);
  assert.equal((await run([empty])).status, 1);

  const skipped = await results("sin-camara", {
    "TEST-a.xml": report([
      testCase("MainActivityTest", "opensAFile"),
      ...CAMERA_CLASSES.map((name) => testCase(name, "a", SKIP)),
    ]),
  });
  const result = await run([skipped]);
  assert.equal(result.status, 1);
  assert.deepEqual(result.out, [
    "Pruebas en dispositivo ejecutadas: 1",
    "Omitidas en este dispositivo:",
    `  ${PACKAGE}.CameraReleaseTest.a`,
    `  ${PACKAGE}.ScanScreenTest.a`,
  ]);
  assert.match(
    result.err.join("\n"),
    /^No se han ejecutado todas las pruebas de cámara/,
  );
});

test("la orden nombra el informe que no puede leer y no da nada por bueno", async () => {
  const path = await results("cortado", {
    "TEST-a.xml": report(CAMERA),
    "TEST-b.xml": report(CAMERA).slice(0, -30),
  });
  assert.deepEqual(await run([path]), {
    status: 1,
    out: [],
    err: [
      "No se puede leer el informe connected/debug/TEST-b.xml: etiqueta mal formada",
    ],
  });
});

test("el error de un informe ilegible conserva su causa", async () => {
  const path = await results("causa", { "TEST-a.xml": "<html/>" });
  await assert.rejects(readResults(path), (/** @type {Error} */ error) => {
    assert.equal(
      error.message,
      "No se puede leer el informe connected/debug/TEST-a.xml: no es un informe de pruebas",
    );
    assert.ok(error.cause instanceof Error);
    assert.equal(error.cause.message, "no es un informe de pruebas");
    return true;
  });
});

test("los informes se leen por orden de nombre, no en el del sistema de archivos", async () => {
  // Escritos en desorden: mayúsculas antes que minúsculas, como ordena la unidad de código.
  const names = ["m", "Z", "c", "x", "B", "q", "a", "T", "k", "D", "w", "e"];
  const path = await results(
    "orden",
    Object.fromEntries(
      names.map((name) => [
        `TEST-${name}.xml`,
        report([testCase("LabelsTest", name, SKIP)]),
      ]),
    ),
  );
  assert.deepEqual(
    (await readResults(path)).map(({ name }) => name.split(".").at(-1)),
    ["B", "D", "T", "Z", "a", "c", "e", "k", "m", "q", "w", "x"],
  );
});

test("lanzada como orden recibe la carpeta y termina con el estado de la revisión", async () => {
  const script = fileURLToPath(new URL("android-results.mjs", import.meta.url));
  const path = await results("orden-lanzada", { "TEST-a.xml": report(CAMERA) });
  const good = launch(process.execPath, [script, path]);
  assert.deepEqual(
    [good.status, good.stdout, good.stderr],
    [0, "Pruebas en dispositivo ejecutadas: 2\n", ""],
  );
  const none = launch(process.execPath, [script, join(directory, "no-existe")]);
  assert.equal(none.status, 1);
  assert.equal(launch(process.execPath, [script]).status, 2);
});

test("la orden exige exactamente una carpeta", async () => {
  for (const args of [[], ["a", "b"], ["--carpeta"]])
    assert.deepEqual(await run(args), {
      status: 2,
      out: [],
      err: ["Uso: android-results.mjs CARPETA"],
    });
});
