import assert from "node:assert/strict";
import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { main, readResults } from "./android-results.mjs";
import {
  CAMERA_CLASSES,
  objections,
  summarize,
  testCases,
} from "./android/results.mjs";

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

test("un informe se lee prueba a prueba, con su clase, y distingue pasar, omitir y fallar", () => {
  const cases = testCases(
    report([
      testCase("MainActivityTest", "opensAFile"),
      testCase("LabelsTest", "onlyBelowApi33", SKIP),
      testCase(
        "CoreContractTest",
        "rejects",
        '<failure message="a &gt; b">traza</failure>',
      ),
      testCase("CoreContractTest", "crashes", "<error>traza</error>"),
      // Un fallo manda sobre una omisión, en cualquier orden.
      testCase(
        "CoreContractTest",
        "both",
        "<skipped/><failure>traza</failure>",
      ),
    ]),
  );
  assert.deepEqual(cases, [
    { name: `${PACKAGE}.MainActivityTest.opensAFile`, outcome: "passed" },
    { name: `${PACKAGE}.LabelsTest.onlyBelowApi33`, outcome: "skipped" },
    { name: `${PACKAGE}.CoreContractTest.rejects`, outcome: "failed" },
    { name: `${PACKAGE}.CoreContractTest.crashes`, outcome: "failed" },
    { name: `${PACKAGE}.CoreContractTest.both`, outcome: "failed" },
  ]);
});

test("los atributos admiten comillas simples, «>» y entidades; lo que no es etiqueta no cuenta", () => {
  const xml = [
    "<testsuites><!-- <testcase name='no' classname='no'/> -->",
    "<testsuite tests='1'>",
    '<testcase name=\'a &lt;b&gt; &amp; &#233;&#xE9; &quot;c&quot; &apos;d&apos;\' classname="x.Y" note="1 > 0"/>',
    "<system-out><![CDATA[<testcase name='no' classname='no'/>]]></system-out>",
    "</testsuite></testsuites>",
  ].join("\n");
  assert.deepEqual(testCases(xml), [
    { name: "x.Y.a <b> & éé \"c\" 'd'", outcome: "passed" },
  ]);
});

test("un informe cortado, mal formado o que no es de pruebas se rechaza en lugar de contarse", () => {
  /** @type {[xml: string, message: string][]} */
  const broken = [
    ["", "no es un informe de pruebas"],
    ["texto suelto", "no es un informe de pruebas"],
    ["<html><body/></html>", "no es un informe de pruebas"],
    [
      "<testsuite tests='1'><testcase name='a' classname='B'>",
      "informe cortado",
    ],
    [
      "<testsuite><testcase name='a' classname='B'></testsuite>",
      "etiquetas mal anidadas",
    ],
    [
      "<testsuite><testcase name='a' classname=B/></testsuite>",
      "etiqueta mal formada",
    ],
    ["<testsuite><testcase name='a' classname='B'", "etiqueta mal formada"],
    [
      "<testsuite><testcase name='a'/></testsuite>",
      "prueba sin clase o sin nombre",
    ],
    [
      "<testsuite><testcase classname='B'/></testsuite>",
      "prueba sin clase o sin nombre",
    ],
    [
      "<testsuites><testcase name='a' classname='B'/></testsuites>",
      "prueba fuera de su conjunto",
    ],
    [
      "<testsuite><testcase name='&nbsp;' classname='B'/></testsuite>",
      "entidad desconocida &nbsp;",
    ],
    ["</testsuite>", "etiquetas mal anidadas"],
  ];
  for (const [xml, message] of broken)
    assert.throws(() => testCases(xml), { message }, xml);
});

test("una etiqueta `skipped` fuera de una prueba no omite ninguna", () => {
  const xml =
    "<testsuite><skipped/><testcase name='a' classname='B'><system-out><skipped/></system-out></testcase></testsuite>";
  assert.deepEqual(testCases(xml), [{ name: "B.a", outcome: "passed" }]);
});

test("la ejecución cuenta si hay pruebas ejecutadas y las de cámara están todas", () => {
  const summary = summarize(
    testCases(
      report([...CAMERA, testCase("LabelsTest", "onlyBelowApi33", SKIP)]),
    ),
  );
  assert.deepEqual(summary, {
    executed: 2,
    skipped: [`${PACKAGE}.LabelsTest.onlyBelowApi33`],
    failed: [],
    cameraSkipped: [],
    cameraMissing: [],
  });
  assert.deepEqual(objections(summary), []);
});

test("sin pruebas ejecutadas la ejecución no cuenta, aunque haya informes", () => {
  assert.deepEqual(objections(summarize([])), [
    "Las pruebas en dispositivo no dejaron ninguna prueba ejecutada.",
  ]);
  // Todas omitidas: hay informe y hay pruebas, pero ninguna se ejecutó.
  const skipped = testCases(
    report(CAMERA_CLASSES.map((name) => testCase(name, "a", SKIP))),
  );
  assert.equal(summarize(skipped).executed, 0);
  assert.deepEqual(objections(summarize(skipped)), [
    "Las pruebas en dispositivo no dejaron ninguna prueba ejecutada.",
  ]);
});

test("una prueba de cámara omitida, o una clase de cámara que no aparece, impide dar la ejecución por buena", () => {
  const camera =
    "No se han ejecutado todas las pruebas de cámara: hace falta un dispositivo con cámara trasera (en el emulador, -camera-back emulated).";
  const oneSkipped = summarize(
    testCases(
      report([...CAMERA, testCase("ScanScreenTest", "keepsTheFrame", SKIP)]),
    ),
  );
  assert.deepEqual(oneSkipped.cameraSkipped, [
    `${PACKAGE}.ScanScreenTest.keepsTheFrame`,
  ]);
  assert.deepEqual(oneSkipped.cameraMissing, []);
  assert.deepEqual(objections(oneSkipped), [camera]);

  const absent = summarize(
    testCases(
      report([testCase("MainActivityTest", "opensAFile"), CAMERA[0] ?? ""]),
    ),
  );
  assert.deepEqual(absent.cameraSkipped, []);
  assert.deepEqual(absent.cameraMissing, ["ScanScreenTest"]);
  assert.deepEqual(objections(absent), [camera]);

  // Otra clase cuyo nombre termina igual no es la de cámara.
  const lookalike = summarize(
    testCases(report([CAMERA[0] ?? "", testCase("NotScanScreenTest", "a")])),
  );
  assert.deepEqual(lookalike.cameraMissing, ["ScanScreenTest"]);
});

test("una prueba fallida se nombra, aunque Gradle no hubiera detenido la ejecución", () => {
  const summary = summarize(
    testCases(
      report([
        ...CAMERA,
        testCase("CoreContractTest", "rejects", "<failure/>"),
      ]),
    ),
  );
  assert.deepEqual(objections(summary), [
    `Han fallado pruebas en dispositivo: ${PACKAGE}.CoreContractTest.rejects`,
  ]);
});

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

test("la orden ordena informes por unidades de código aunque el disco use orden Unicode", async () => {
  const privateUse = "\uE000";
  const astral = "\u{10000}";
  const path = await results("orden-unicode", {
    [`TEST-${privateUse}.xml`]: report([testCase("LabelsTest", "privateUse")]),
    [`TEST-${astral}.xml`]: report([testCase("LabelsTest", "astral")]),
  });

  assert.deepEqual(
    (await readResults(path)).map(({ name }) => name),
    [`${PACKAGE}.LabelsTest.astral`, `${PACKAGE}.LabelsTest.privateUse`],
  );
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

test("la orden exige exactamente una carpeta", async () => {
  for (const args of [[], ["a", "b"], ["--carpeta"]])
    assert.deepEqual(await run(args), {
      status: 2,
      out: [],
      err: ["Uso: android-results.mjs CARPETA"],
    });
});
