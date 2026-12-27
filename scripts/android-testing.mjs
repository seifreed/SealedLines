// Ayudas de las pruebas de `scripts/android.sh`; ningún guion las importa. Un equipo sintético:
// el SDK y el NDK de Android, Gradle, Rust y `adb` son órdenes sustitutas que anotan cómo las
// llaman y dejan los archivos que el guion espera. Nada se compila y ningún dispositivo se toca.
import { mkdir, rm, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { run } from "./lib/process.mjs";
import {
  fakeCommands,
  isolatedCommands,
  logged,
  recorded,
  stagedRepository,
} from "./testing.mjs";

const GRADLE_PROPERTIES =
  "sealedlines.ndk=1.2.3\nsealedlines.minSdk=29\nsealedlines.buildTools=9.9.9\n";
export const TARGETS = [
  "aarch64-linux-android",
  "armv7-linux-androideabi",
  "x86_64-linux-android",
];
export const CAMERA = "uses-permission: name='android.permission.CAMERA'";
export const LIBRARIES = ["arm64-v8a", "armeabi-v7a", "x86_64"].map(
  (abi) => `lib/${abi}/libsealedlines_mobile.so`,
);

// `cargo build … --target T` deja la biblioteca de ese destino y anota con qué enlazador.
const CARGO = recorded(
  "cargo",
  `for target in "$@"; do :; done
env | grep '^CARGO_TARGET_.*_LINKER=' | sort >>"$FAKE_SEEN"
printf 'jobs=%s tope=%s entrada=%s\\n' "\${CARGO_BUILD_JOBS:-}" "$(ulimit -f)" "$(cat)" >>"$FAKE_SEEN"
mkdir -p "target/$target/release" && printf so >"target/$target/release/libsealedlines_mobile.so"`,
);
const NODE = `case "$1" in
  --version) [ -n "\${FAKE_NODE-v26.0.0}" ] || exit 127; printf '%s\\n' "\${FAKE_NODE-v26.0.0}"; exit 0 ;;
esac
${recorded("node", '[ "node $*" != "${FAKE_ALSO_FAILS:-}" ] || exit 4\n[ "$1" != scripts/cargo-jobs.mjs ] || printf 3')}`;
// Gradle deja las dos APK, salvo la que se le diga, y anota el SDK que recibe.
const GRADLEW = `#!/bin/sh
${recorded(
  "gradlew",
  `printf 'sdk=%s en=%s\\n' "$ANDROID_HOME" "$(pwd -P)" >>"$FAKE_SEEN"
out=../../target/android/app/outputs/apk
mkdir -p "$out/debug" "$out/androidTest/debug"
[ "\${FAKE_NO_APK:-}" = app ] || printf apk >"$out/debug/app-debug.apk"
[ "\${FAKE_NO_APK:-}" = test ] || printf apk >"$out/androidTest/debug/app-debug-androidTest.apk"`,
)}
`;
const AAPT2 = `printf '%s\\n' "aapt2 $*" >>"$FAKE_LOG"
printf '%s\\n' "package: org.sealedlines.verify"
[ -z "\${FAKE_PERMISSIONS-${CAMERA}}" ] || printf '%s\\n' "\${FAKE_PERMISSIONS-${CAMERA}}"`;
const ADB = `case "$1" in
  devices) printf 'List of devices attached\\r\\n'; printf '%b' "\${FAKE_ATTACHED-emulator-5554\\tdevice\\r\\n}"; exit 0 ;;
esac
${recorded("adb", "case \"$2\" in dumpsys) [ -n \"${FAKE_NO_FOCUS:-}\" ] || printf '  mCurrentFocus=Window{1 u0 Launcher}\\r\\n'; printf '  otra línea\\r\\n'; [ -n \"${FAKE_NO_FOCUS:-}\" ] || printf '  mFocusedApp=ActivityRecord{2}\\r\\n' ;; esac")}`;
const FAKES = {
  uname: "printf '%s\\n' \"${FAKE_SYSTEM:-Darwin}\"",
  cargo: CARGO,
  rustup: recorded(
    "rustup",
    'printf \'entrada=%s\\n\' "$(cat)" >>"$FAKE_SEEN"',
  ),
  node: NODE,
  unzip: `printf '%s\\n' "unzip $*" >>"$FAKE_LOG"\nprintf '%s\\n' AndroidManifest.xml \${FAKE_LIBRARIES-${LIBRARIES.join(" ")}}`,
  // Solo vale con el algoritmo de 256 bits.
  shasum: "[ \"$1 $2\" = '-a 256' ] || exit 1; printf '%s  %s\\n' 0000 \"$3\"",
  sha256sum: "printf '%s  %s\\n' 0000 \"$1\"",
};
const SYSTEM = [
  "sh",
  "dirname",
  "sed",
  "sort",
  "wc",
  "tr",
  "awk",
  "grep",
  "mkdir",
  "cp",
  "rm",
  "cat",
  "du",
  "cut",
  "env",
];

/**
 * @typedef {object} AndroidRun
 * @property {number | null} status
 * @property {string} stdout
 * @property {string} stderr
 * @property {string} root Raíz del repositorio sintético.
 * @property {string} sdk Carpeta del SDK sintético.
 * @property {string[]} launched Lo que el guion lanzó, en orden.
 * @property {string[]} seen Lo que vieron Cargo y Gradle de su entorno.
 */
/**
 * @typedef {object} AndroidOptions
 * @property {Record<string, string>} [env]
 * @property {string[]} [missing] Rutas del SDK o del repositorio que se quitan antes de lanzar.
 * @property {string} [ndk] Versión que dice ser el NDK instalado.
 * @property {string} [sdkInHome] El SDK está en esa carpeta de la cuenta, sin variable.
 * @property {string} [without] Orden sustituta que este equipo no tiene.
 * @property {string[]} [emptyFolders] Carpetas vacías que además existen, desde la raíz.
 */

/**
 * PATH de una ejecución: el de siempre o, si falta una orden, uno propio sin ella.
 * @param {string} path
 * @param {string} root
 * @param {string | undefined} without
 */
const commandsWithout = (path, root, without) =>
  without === undefined
    ? path
    : isolatedCommands(
        join(root, "bin"),
        Object.fromEntries(
          Object.entries(FAKES).filter(([tool]) => tool !== without),
        ),
        SYSTEM,
      );

/**
 * Carpetas vacías que existen y rutas que faltan, antes de lanzar.
 * @param {string} root
 * @param {string[]} [present]
 * @param {string[]} [missing]
 */
async function arrange(root, present = [], missing = []) {
  for (const folder of ["cuenta", ...present])
    await mkdir(join(root, folder), { recursive: true });
  for (const file of missing)
    await rm(join(root, file), { recursive: true, force: true });
}

/**
 * SDK sintético: el NDK que dice ser de una versión, `aapt2` y `adb`.
 * @param {string} sdk
 * @param {string} ndk Versión que declara el NDK.
 */
async function installSdk(sdk, ndk) {
  await mkdir(join(sdk, "ndk/1.2.3"), { recursive: true });
  await writeFile(
    join(sdk, "ndk/1.2.3/source.properties"),
    `Pkg.Desc = Android NDK\nPkg.Revision = ${ndk}\n`,
  );
  await fakeCommands(join(sdk, "build-tools/9.9.9"), { aapt2: AAPT2 });
  await fakeCommands(join(sdk, "platform-tools"), { adb: ADB });
}

/**
 * Prepara las órdenes sustitutas, una vez por archivo de pruebas.
 * @param {string} directory Carpeta del archivo de pruebas.
 * @returns {Promise<(name: string, args?: string[], options?: AndroidOptions) => Promise<AndroidRun>>}
 */
export async function androidWorld(directory) {
  const path = await isolatedCommands(join(directory, "bin"), FAKES, SYSTEM);
  return async function android(name, args = [], options = {}) {
    const { env = {}, missing, ndk = "1.2.3" } = options;
    const root = join(directory, name);
    const home = join(root, "cuenta");
    await rm(root, { recursive: true, force: true });
    await stagedRepository(root, {
      "mobile/android/gradle.properties": GRADLE_PROPERTIES,
      ".node-version": "26.15.1\n",
      "mobile/android/gradlew": GRADLEW,
    });
    const sdk = options.sdkInHome
      ? join(home, options.sdkInHome)
      : join(root, "sdk");
    const bin = await commandsWithout(path, root, options.without);
    await installSdk(sdk, ndk);
    await arrange(root, options.emptyFolders, missing);
    const log = join(root, "lanzado.log");
    const seen = join(root, "visto.log");
    const result = run("sh", [`${root}/scripts/android.sh`, ...args], {
      cwd: directory,
      env: {
        PATH: bin,
        HOME: home,
        FAKE_LOG: log,
        FAKE_SEEN: seen,
        ...(options.sdkInHome ? {} : { ANDROID_HOME: sdk }),
        ...env,
      },
    });
    return {
      ...result,
      root,
      sdk,
      launched: await logged(log),
      seen: await logged(seen),
    };
  };
}

/**
 * Lo que lanza el guion hasta tener las APK, con las tareas de Gradle que se le pidan de más.
 * @param {string} root
 * @param {string} [tasks] Tareas añadidas, con su espacio delante.
 */
export const BUILD = (root, tasks = "") => [
  "node scripts/cargo-jobs.mjs",
  ...TARGETS.flatMap((target) => [
    `rustup target add ${target}`,
    `cargo build --locked --release -p sealedlines-mobile --target ${target}`,
  ]),
  `gradlew --no-daemon --project-cache-dir ${root}/target/android/gradle testDebugUnitTest assembleDebug assembleDebugAndroidTest${tasks}`,
];
/** Lo que lanza después para comprobar la APK. */
export const CHECKED = [
  "aapt2 dump permissions target/android/app/outputs/apk/debug/app-debug.apk",
  "unzip -Z1 target/android/app/outputs/apk/debug/app-debug.apk",
];
