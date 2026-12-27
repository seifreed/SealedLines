// `scripts/android.sh --device`: qué exige antes de compilar (Node para leer los informes, `adb`
// y un solo dispositivo listo), qué le pide a Gradle y qué hace con los resultados. Con el SDK,
// Gradle y `adb` sustituidos (`android-testing.mjs`): ningún dispositivo ni emulador se toca.
import assert from "node:assert/strict";
import { mkdtemp, realpath, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { BUILD, CHECKED, androidWorld } from "./android-testing.mjs";
import { POSIX } from "./testing.mjs";

/** @type {string} */
let directory;
/** @type {Awaited<ReturnType<typeof androidWorld>>} */
let android;
before(async () => {
  if (!POSIX) return;
  directory = await realpath(await mkdtemp(join(tmpdir(), "sealedlines-adb-")));
  android = await androidWorld(directory);
});
after(async () => {
  if (POSIX) await rm(directory, { recursive: true });
});

const FOCUS = "adb shell dumpsys window";
const DIALOGS =
  "adb shell am broadcast -a android.intent.action.CLOSE_SYSTEM_DIALOGS";
const RESULTS =
  "node scripts/android-results.mjs target/android/app/outputs/androidTest-results/connected";
const SHOWN =
  "  mCurrentFocus=Window{1 u0 Launcher}\n  mFocusedApp=ActivityRecord{2}\n";
/** @param {string} root Segunda llamada a Gradle: solo instala y ejecuta en el dispositivo. */
const CONNECTED = (root) =>
  `gradlew --no-daemon --project-cache-dir ${root}/target/android/gradle connectedDebugAndroidTest`;
/**
 * Con todo compilado, y justo antes de la primera prueba, se cierran los diálogos del sistema.
 * @param {string} root
 * @param {string} [tasks] Tareas añadidas a la compilación.
 */
const DEVICE = (root, tasks = "") => [
  ...BUILD(root, tasks),
  FOCUS,
  DIALOGS,
  CONNECTED(root),
  RESULTS,
  ...CHECKED,
];

test(
  "con --device cierra los diálogos del sistema, ejecuta las pruebas y lee sus informes",
  { skip: !POSIX },
  async () => {
    const result = await android("dispositivo", ["--device"]);
    assert.equal(result.status, 0, result.stderr);
    assert.deepEqual(result.launched, DEVICE(result.root));
    assert.match(
      result.stdout,
      new RegExp(
        `\nPruebas Java, APK de depuración y APK de pruebas en dispositivo\nFoco del dispositivo antes de las pruebas:\n${SHOWN.replaceAll(/[{}]/g, "\\$&")}Permisos de la APK: `,
      ),
    );
    const both = await android("dispositivo", ["--device", "--lint"]);
    assert.equal(both.status, 0, both.stderr);
    assert.deepEqual(both.launched, DEVICE(both.root, " lintDebug"));
    // Un dispositivo que no dice quién tiene el foco no detiene nada.
    const silent = await android("dispositivo", ["--device"], {
      env: { FAKE_NO_FOCUS: "1" },
    });
    assert.equal(silent.status, 0, silent.stderr);
    assert.deepEqual(silent.launched, DEVICE(silent.root));
    assert.match(
      silent.stdout,
      /\nFoco del dispositivo antes de las pruebas:\nPermisos de la APK: /,
    );
    // Sin --device no se toca `adb` ni se leen informes.
    const plain = await android("dispositivo", [], {
      env: { FAKE_ATTACHED: "", FAKE_NODE: "v1.0.0" },
      missing: ["sdk/platform-tools"],
    });
    assert.equal(plain.status, 0, plain.stderr);
  },
);

test(
  "exige un solo dispositivo listo, o el de ANDROID_SERIAL, antes de compilar nada",
  { skip: !POSIX },
  async () => {
    const NONE =
      "No hay ningún dispositivo ni emulador listo para las pruebas en dispositivo. Arranca un emulador o conecta un teléfono con la depuración activada (míralo con: adb devices).\n";
    const SEVERAL =
      "Hay varios dispositivos conectados. Elige uno con ANDROID_SERIAL=<serie> (míralos con: adb devices): las pruebas instalan la aplicación y giran la pantalla.\n";
    const SERIAL =
      "El dispositivo de ANDROID_SERIAL no está conectado y listo (míralo con: adb devices).\n";
    const two = "emulator-5554\\tdevice\\r\\nR58M\\tdevice\\r\\n";
    /** @type {[Record<string, string>, string][]} */
    const refused = [
      [{ FAKE_ATTACHED: "" }, NONE],
      // Sin autorizar o apagado no cuenta.
      [{ FAKE_ATTACHED: "R58M\\tunauthorized\\r\\nX1\\toffline\\r\\n" }, NONE],
      [{ FAKE_ATTACHED: two }, SEVERAL],
      [{ FAKE_ATTACHED: two, ANDROID_SERIAL: "R58" }, SERIAL],
      [{ FAKE_ATTACHED: two, ANDROID_SERIAL: "emulator-5554x" }, SERIAL],
      [
        { FAKE_ATTACHED: "R58M\\toffline\\r\\n", ANDROID_SERIAL: "R58M" },
        SERIAL,
      ],
      [{ FAKE_ATTACHED: "", ANDROID_SERIAL: "R58M" }, SERIAL],
    ];
    for (const [env, message] of refused) {
      const result = await android("serie", ["--device"], { env });
      assert.equal(result.status, 1, JSON.stringify(env));
      assert.equal(result.stderr, message);
      assert.deepEqual(result.launched, ["node scripts/cargo-jobs.mjs"]);
    }
    for (const env of [
      { FAKE_ATTACHED: two, ANDROID_SERIAL: "R58M" },
      { FAKE_ATTACHED: "X1\\toffline\\r\\nR58M\\tdevice\\r\\n" },
    ]) {
      const result = await android("serie", ["--device"], { env });
      assert.equal(result.status, 0, result.stderr);
      assert.deepEqual(result.launched, DEVICE(result.root));
    }
  },
);

test(
  "sin el Node fijado o sin adb no hay con qué leer los informes ni dónde ejecutar",
  { skip: !POSIX },
  async () => {
    const node =
      "Las pruebas en dispositivo necesitan Node 26 para leer sus informes (.node-version fija 26.15.1).\n";
    for (const version of ["v25.9.0", "v260.1.0", "26.1.0", "v2.6.0", ""]) {
      const result = await android("node", ["--device"], {
        env: { FAKE_NODE: version },
      });
      assert.equal(result.status, 1, version);
      assert.equal(result.stderr, node);
      assert.equal(result.launched.includes(FOCUS), false);
    }
    const adb = await android("node", ["--device"], {
      missing: ["sdk/platform-tools/adb"],
    });
    assert.equal(adb.status, 1);
    assert.equal(
      adb.stderr,
      'Falta adb. Instálalo con: sdkmanager "platform-tools"\n',
    );
    assert.deepEqual(adb.launched, ["node scripts/cargo-jobs.mjs"]);
  },
);

test(
  "si Gradle falla con --device se dice quién tiene el foco, y unos informes que no valen detienen el guion",
  { skip: !POSIX },
  async () => {
    const usual = await android("fallos", ["--device"]);
    const gradle = CONNECTED(usual.root);
    const failed = await android("fallos", ["--device"], {
      env: { FAKE_FAILS: gradle, FAKE_STATUS: "5" },
    });
    assert.equal(failed.status, 5);
    assert.equal(
      failed.stderr,
      `Foco del dispositivo tras el fallo:\n${SHOWN}`,
    );
    // Gradle solo dice que hubo fallos: los nombres los da el guion de los informes, cuyo
    // estado no sustituye al de Gradle.
    assert.deepEqual(failed.launched.slice(-3), [gradle, FOCUS, RESULTS]);
    const both = await android("fallos", ["--device"], {
      env: { FAKE_FAILS: gradle, FAKE_STATUS: "5", FAKE_ALSO_FAILS: RESULTS },
    });
    assert.equal(both.status, 5);
    // Si lo que falla es la compilación, no se llega al dispositivo.
    const build = await android("fallos", ["--device"], {
      env: { FAKE_FAILS: BUILD(usual.root).at(-1) ?? "", FAKE_STATUS: "6" },
    });
    assert.equal(build.status, 6);
    assert.equal(build.stderr, "");
    assert.equal(build.launched.includes(FOCUS), false);

    // Sin --device no hay dispositivo al que preguntar.
    const plain = await android("fallos", []);
    const assemble =
      plain.launched.find((line) => line.startsWith("gradlew ")) ?? "";
    const quiet = await android("fallos", [], {
      env: { FAKE_FAILS: assemble, FAKE_STATUS: "5" },
    });
    assert.equal(quiet.status, 5);
    assert.equal(quiet.stderr, "");
    assert.equal(quiet.launched.at(-1), assemble);

    // Ninguna prueba ejecutada o una de cámara omitida: lo decide el guion de los informes.
    const empty = await android("fallos", ["--device"], {
      env: { FAKE_FAILS: RESULTS, FAKE_STATUS: "3" },
    });
    assert.equal(empty.status, 3);
    assert.equal(empty.launched.at(-1), RESULTS);
    assert.doesNotMatch(empty.stdout, /Permisos de la APK/);
  },
);
