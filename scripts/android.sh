#!/bin/sh
# Compila «SealedLines Verify» para Android: el núcleo Rust para cada ABI y la
# APK de depuración. Queda fuera de `scripts/check.sh` porque necesita el SDK
# y el NDK de Android. No firma para distribución ni publica nada.
#
#   sh scripts/android.sh            compila y comprueba la APK
#   sh scripts/android.sh --lint     además pasa Android Lint
#
# Variables: ANDROID_HOME (o ANDROID_SDK_ROOT) y, si el NDK no está en
# `$ANDROID_HOME/ndk/<versión>`, ANDROID_NDK_HOME. Las versiones del NDK y de
# la API mínima se leen de `mobile/android/gradle.properties`.
set -eu

abis="arm64-v8a:aarch64-linux-android:aarch64-linux-android
armeabi-v7a:armv7-linux-androideabi:armv7a-linux-androideabi
x86_64:x86_64-linux-android:x86_64-linux-android"

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
ndk_version=$(sh scripts/version.sh android-ndk)
api=$(sh scripts/version.sh android-minSdk)

sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}
if [ -z "$sdk" ]; then
  for candidate in "$HOME/Library/Android/sdk" "$HOME/Android/Sdk"; do
    [ -d "$candidate" ] && sdk=$candidate && break
  done
fi
[ -n "$sdk" ] && [ -d "$sdk" ] || {
  printf '%s\n' "No se encuentra el SDK de Android. Define ANDROID_HOME." >&2
  exit 1
}
# Manda el NDK fijado si está instalado en el SDK: los ejecutores de integración
# continua traen otro en ANDROID_NDK_HOME, que solo sirve de alternativa.
ndk=$sdk/ndk/$ndk_version
[ -d "$ndk" ] || ndk=${ANDROID_NDK_HOME:-$ndk}
[ -d "$ndk" ] || {
  printf '%s\n' "Falta el NDK $ndk_version. Instálalo con: sdkmanager \"ndk;$ndk_version\"" >&2
  exit 1
}
grep -q "^Pkg.Revision = $ndk_version\$" "$ndk/source.properties" || {
  printf '%s\n' "El NDK de $ndk no es la versión fijada ($ndk_version)." >&2
  exit 1
}
case "$(uname -s)" in
  Darwin) host=darwin-x86_64 ;;
  Linux) host=linux-x86_64 ;;
  *)
    printf '%s\n' "Sistema no admitido para compilar la APK." >&2
    exit 1
    ;;
esac
bin=$ndk/toolchains/llvm/prebuilt/$host/bin

printf '%s\n' "Núcleo Rust para Android"
libraries=$root/target/android/jniLibs
rm -rf "$libraries"
printf '%s\n' "$abis" | while IFS=: read -r abi target clang; do
  rustup target add "$target" >/dev/null
  variable=$(printf '%s' "$target" | tr 'a-z-' 'A-Z_')
  env "CARGO_TARGET_${variable}_LINKER=$bin/$clang$api-clang" \
    cargo build --locked --release -p sealedlines-mobile --target "$target"
  mkdir -p "$libraries/$abi"
  cp "target/$target/release/libsealedlines_mobile.so" "$libraries/$abi/"
done

printf '%s\n' "Pruebas Java y APK de depuración"
tasks="testDebugUnitTest assembleDebug"
[ "${1:-}" = "--lint" ] && tasks="$tasks lintDebug"
# shellcheck disable=SC2086
(cd mobile/android && ANDROID_HOME=$sdk ./gradlew --no-daemon \
  --project-cache-dir "$root/target/android/gradle" $tasks)

apk=target/android/app/outputs/apk/debug/app-debug.apk
[ -f "$apk" ] || {
  printf '%s\n' "Gradle no produjo $apk" >&2
  exit 1
}
# Contrato del producto: la APK solo pide la cámara. Sin red.
build_tools=$(find "$sdk/build-tools" -mindepth 1 -maxdepth 1 -type d | sort | tail -1)
permissions=$("$build_tools/aapt2" dump permissions "$apk" | grep "uses-permission" || true)
expected="uses-permission: name='android.permission.CAMERA'"
[ "$permissions" = "$expected" ] || {
  printf '%s\n%s\n' "La APK declara permisos distintos de la cámara:" "$permissions" >&2
  exit 1
}
printf '%s\n' "Permisos de la APK: solo android.permission.CAMERA"
if command -v sha256sum >/dev/null 2>&1; then
  sha256sum "$apk"
else
  shasum -a 256 "$apk"
fi
