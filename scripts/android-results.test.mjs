// Lectura de los informes JUnit y resumen de una ejecución en dispositivo: funciones puras.
// La orden que los lee del disco se prueba en `android-results.command.test.mjs`.
import assert from "node:assert/strict";
import { test } from "node:test";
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
      testCase("CoreContractTest", "reverse", "<error/><skipped/>"),
    ]),
  );
  assert.deepEqual(cases, [
    { name: `${PACKAGE}.MainActivityTest.opensAFile`, outcome: "passed" },
    { name: `${PACKAGE}.LabelsTest.onlyBelowApi33`, outcome: "skipped" },
    { name: `${PACKAGE}.CoreContractTest.rejects`, outcome: "failed" },
    { name: `${PACKAGE}.CoreContractTest.crashes`, outcome: "failed" },
    { name: `${PACKAGE}.CoreContractTest.both`, outcome: "failed" },
    { name: `${PACKAGE}.CoreContractTest.reverse`, outcome: "failed" },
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
    ["<testsuite>", "informe cortado"],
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
    // Una prueba suelta no es un informe, y fuera de sitio se rechaza antes de mirar su nombre.
    ["<testcase name='a' classname='B'/>", "no es un informe de pruebas"],
    ["<testsuites><testcase/></testsuites>", "prueba fuera de su conjunto"],
  ];
  for (const [xml, message] of broken)
    assert.throws(() => testCases(xml), { message }, xml);
  // Un conjunto vacío sí es un informe: no tiene pruebas.
  assert.deepEqual(testCases("<testsuite/>"), []);
});

test("una etiqueta `skipped` fuera de una prueba no omite ninguna", () => {
  const xml =
    "<testsuite><skipped/><testcase name='a' classname='B'><system-out><skipped/></system-out></testcase></testsuite>";
  assert.deepEqual(testCases(xml), [{ name: "B.a", outcome: "passed" }]);
});

test("lo que no es etiqueta se retira sin dejar nada en su lugar", () => {
  const xml =
    "<testsuite><testcase name='a' classname='B'<!-- nota --><?pi?>/></testsuite>";
  assert.deepEqual(testCases(xml), [{ name: "B.a", outcome: "passed" }]);
});

test("con fallos y ninguna prueba ejecutada, la objeción son los fallos", () => {
  const summary = summarize(
    testCases(
      report([
        testCase("CoreContractTest", "rejects", "<failure/>"),
        testCase("ScanScreenTest", "readsACode", "<error/>"),
        testCase("LabelsTest", "onlyBelowApi33", SKIP),
      ]),
    ),
  );
  assert.deepEqual(summary, {
    executed: 0,
    skipped: [`${PACKAGE}.LabelsTest.onlyBelowApi33`],
    failed: [
      `${PACKAGE}.CoreContractTest.rejects`,
      `${PACKAGE}.ScanScreenTest.readsACode`,
    ],
    cameraSkipped: [],
    cameraMissing: CAMERA_CLASSES,
  });
  assert.deepEqual(objections(summary), [
    `Han fallado pruebas en dispositivo: ${PACKAGE}.CoreContractTest.rejects, ${PACKAGE}.ScanScreenTest.readsACode`,
  ]);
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
  const longer = summarize(
    testCases(report([CAMERA[0] ?? "", testCase("ScanScreenTestExtra", "a")])),
  );
  assert.deepEqual(longer.cameraMissing, ["ScanScreenTest"]);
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
