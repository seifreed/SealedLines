// Ayudas de las pruebas de `scripts/ios.sh`; ningún guion las importa. Un Mac sintético: Xcode,
// los simuladores, Rust y el cerrojo son órdenes sustitutas que anotan cómo las llaman y dejan
// los archivos que el guion espera. Nada se compila y ningún simulador real se toca.
import { mkdir, rm, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { run } from "./lib/process.mjs";
import {
  isolatedCommands,
  logged,
  recorded,
  stagedRepository,
} from "./testing.mjs";

const HEADER = `#include <stdint.h>
int32_t sealedlines_verify(const uint8_t *input, uintptr_t length);
void sealedlines_release(char *text);
static int interna(void);
`;
/** Identificador del simulador que «crea» el `simctl` sustituto. */
export const CREATED = "C0FFEE00-0000-4000-8000-000000000001";
export const MODEL = "com.apple.CoreSimulator.SimDeviceType.iPhone-99";
export const RUNTIME = "com.apple.CoreSimulator.SimRuntime.iOS-99-0";

/** @param {string} root Lo que lanza el guion para dejar el núcleo en el xcframework. */
export const CORE = (root) => [
  ...["aarch64-apple-ios", "aarch64-apple-ios-sim", "x86_64-apple-ios"].flatMap(
    (target) => [
      `rustup target add ${target}`,
      `cargo build --locked --release -p sealedlines-ios --target ${target}`,
    ],
  ),
  `xcodebuild -create-xcframework -library ${root}/target/ios/core/device/libSealedLinesCore.a -headers ${root}/target/ios/core/headers -library ${root}/target/ios/core/simulator/libSealedLinesCore.a -headers ${root}/target/ios/core/headers -output ${root}/target/ios/SealedLinesCore.xcframework`,
];

// `cargo build … --target T` deja la biblioteca de ese destino.
const CARGO = recorded(
  "cargo",
  `for target in "$@"; do :; done
mkdir -p "target/$target/release" && printf '%s' "$target" >"target/$target/release/libsealedlines_ios.a"`,
);
const LIPO = `case "$1" in
  -create)
    for output in "$@"; do :; done
    printf fusionado >"$output" ;;
  -archs)
    case "$2" in
      */ios-arm64/*) printf '%s\\n' "\${FAKE_DEVICE_ARCHS:-arm64}" ;;
      *) printf '%s\\n' "\${FAKE_SIMULATOR_ARCHS:-arm64 x86_64}" ;;
    esac ;;
  *) [ "$3" != "\${FAKE_MISSING_ARCH:-}" ] ;;
esac`;
const NM = `for name in \${FAKE_EXPORTS:-sealedlines_release sealedlines_verify}; do
  printf '0000000000000000 T _%s\\n' "$name"
done
printf '%s\\n' "0000000000000010 T _otra_cosa" "0000000000000020 t _sealedlines_privada"`;
const XCODEBUILD = `case "$1" in
  -version) [ -z "\${FAKE_XCODE-27.3}" ] && exit 1; printf 'Xcode %s\\nBuild version 27A1\\n' "\${FAKE_XCODE-27.3}"; exit 0 ;;
esac
${recorded(
  "xcodebuild",
  `case "$1" in
  -create-xcframework)
    for output in "$@"; do :; done
    for slice in ios-arm64 ios-arm64_x86_64-simulator; do
      mkdir -p "$output/$slice/Headers"
      printf lib >"$output/$slice/libSealedLinesCore.a"
      for header in sealedlines.h module.modulemap; do
        [ "$slice/$header" = "\${FAKE_MISSING_FILE:-}" ] || printf h >"$output/$slice/Headers/$header"
      done
    done ;;
  build-for-testing)
    mkdir -p target/ios/DerivedData/Build/Products/Debug-iphonesimulator/SealedLinesVerify.app ;;
  test-without-building)
    [ -z "\${FAKE_SIGNAL:-}" ] || kill -TERM "$PPID" ;;
esac`,
)}`;
// `simctl`: los dispositivos están en un archivo que `create` amplía y `boot` y `delete` cambian.
const XCRUN = `if [ "$1" = simctl ] && [ "$2" = list ]; then
  case "$3" in
    devices) cat "$FAKE_DEVICES" ;;
    devicetypes) printf '%s\\n' "== Device Types ==" \${FAKE_MODELS-"iPhone 99 (${MODEL})" "iPad 9 (com.apple.CoreSimulator.SimDeviceType.iPad-9)"} ;;
    runtimes) printf '%s\\n' "== Runtimes ==" "iOS 98.0 (98.0 - 22A1) - com.apple.CoreSimulator.SimRuntime.iOS-98-0" "iOS 99.0 (99.0 - 23A1) - ${RUNTIME}" "tvOS 99.0 (99.0 - 23A1) - com.apple.CoreSimulator.SimRuntime.tvOS-99-0" ;;
  esac
  exit 0
fi
if [ "$1" = simctl ] && [ "$2" = install ]; then
  count=$(cat "$FAKE_DEVICES.intentos" 2>/dev/null || printf 0)
  printf '%s' "$((count + 1))" >"$FAKE_DEVICES.intentos"
  [ "$count" -ge "\${FAKE_INSTALL_AFTER:-0}" ] || exit 1
fi
${recorded(
  "xcrun",
  `case "$2" in
  create)
    [ "$5" = "\${FAKE_USABLE_RUNTIME:-$5}" ] || exit 1
    printf '    %s (${CREATED}) (Shutdown)\\n' "$3" >>"$FAKE_DEVICES"
    printf '%s\\n' "${CREATED}" ;;
  boot) sed "s/($3) (Shutdown)/($3) (Booted)/" "$FAKE_DEVICES" >"$FAKE_DEVICES.new" && mv "$FAKE_DEVICES.new" "$FAKE_DEVICES" ;;
  get_app_container) [ -n "\${FAKE_REGISTERED:-}" ] ;;
  listapps) printf '%s\\n' 'CFBundleIdentifier = "a";' 'CFBundleIdentifier = "b";' ;;
esac`,
)}`;
const LOCKF = recorded(
  "lockf",
  `[ "$3" != 0 ] || exit "\${FAKE_TURN_TAKEN:-0}"
exit "\${FAKE_TURN_NEVER:-0}"`,
);
const FAKES = {
  uname: "printf '%s\\n' \"${FAKE_SYSTEM:-Darwin}\"",
  cargo: CARGO,
  rustup: recorded("rustup"),
  lipo: LIPO,
  nm: NM,
  xcodebuild: XCODEBUILD,
  xcrun: XCRUN,
  lockf: LOCKF,
  ps: 'case " ${FAKE_ALIVE:-} " in *" $2 "*) exit 0 ;; esac\nexit 1',
  sleep: recorded("sleep"),
  codesign:
    "printf '%s\\n' 'CodeDirectory v=20400 size=1 flags=0x2(adhoc) hashes=1' 'Sealed Resources=none' >&2",
  shasum:
    '[ "$1 $2" = "-a 256" ] || exit 1; shift 2; for file in "$@"; do printf \'%s  %s\\n\' 0000 "$file"; done',
  sha256sum: 'for file in "$@"; do printf \'%s  %s\\n\' 0000 "$file"; done',
};
const SYSTEM = [
  "sh",
  "dirname",
  "sed",
  "sort",
  "wc",
  "tr",
  "head",
  "awk",
  "grep",
  "mkdir",
  "cp",
  "rm",
  "cat",
  "mv",
];

/**
 * @typedef {object} IosRun
 * @property {number | null} status
 * @property {string} stdout
 * @property {string} stderr
 * @property {string} root Raíz del repositorio sintético.
 * @property {string[]} launched Lo que el guion lanzó, en orden.
 * @property {string} lock Ruta del cerrojo de esa ejecución.
 */

/**
 * Prepara las órdenes sustitutas, una vez por archivo de pruebas.
 * @param {string} directory Carpeta del archivo de pruebas.
 * @returns {Promise<(name: string, args?: string[], options?: { env?: Record<string, string>, devices?: string[], limit?: string, files?: Record<string, string | null>, without?: string }) => Promise<IosRun>>}
 */
export async function iosWorld(directory) {
  const path = await isolatedCommands(join(directory, "bin"), FAKES, SYSTEM);
  return async function ios(name, args = [], options = {}) {
    const { env = {}, devices = [], limit = "unlimited", files = {} } = options;
    const root = join(directory, name);
    await rm(root, { recursive: true, force: true });
    await stagedRepository(root, {
      "scripts/tools.properties": "xcode=27\n",
      "mobile/ios/Core/sealedlines.h": HEADER,
      "mobile/ios/Core/module.modulemap": "module SealedLinesCore {}\n",
      "mobile/ios/SealedLinesVerify.xcodeproj/project.pbxproj": "",
    });
    for (const [file, content] of Object.entries(files))
      if (content === null) await rm(join(root, file), { recursive: true });
      else await writeFile(join(root, file), content);
    await mkdir(join(root, "estado"));
    const log = join(root, "estado/lanzado.log");
    const list = join(root, "estado/dispositivos");
    const lock = join(root, "estado/cerrojo");
    await writeFile(
      list,
      ["== Devices ==", "-- iOS 99.0 --", ...devices, ""].join("\n"),
    );
    let bin = path;
    if (options.without !== undefined) {
      const rest = Object.fromEntries(
        Object.entries(FAKES).filter(([tool]) => tool !== options.without),
      );
      bin = await isolatedCommands(join(root, "bin"), rest, SYSTEM);
    }
    // `ulimit` es del shell: se sustituye con una función para que el tope que ve el guion no
    // dependa del que traigan las pruebas, que no pueden subirlo.
    const shell = `ulimit() { if [ "$#" -eq 1 ]; then printf '%s\\n' ${limit}; fi; }\n. "$0"`;
    const result = run("sh", ["-c", shell, `${root}/scripts/ios.sh`, ...args], {
      cwd: directory,
      env: {
        PATH: bin,
        FAKE_LOG: log,
        FAKE_DEVICES: list,
        SEALEDLINES_IOS_LOCK: lock,
        ...env,
      },
    });
    return { ...result, root, launched: await logged(log), lock };
  };
}
