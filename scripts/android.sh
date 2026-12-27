#!/bin/sh
# Compila «SealedLines Verify» para Android: el núcleo Rust para cada ABI, la
# APK de depuración y la APK de las pruebas en dispositivo, que siempre se
# compilan y, con `--device`, se ejecutan en un emulador o un teléfono. Queda
# fuera de `scripts/check.sh` porque necesita el SDK y el NDK de Android. No
# firma para distribución ni publica nada.
#
#   sh scripts/android.sh            compila, prueba y comprueba la APK
#   sh scripts/android.sh --lint     además pasa Android Lint
#   sh scripts/android.sh --device   además ejecuta las pruebas en dispositivo
#
# Las dos opciones se pueden combinar. `--device` necesita un dispositivo con
# la depuración activada o un emulador ya arrancado, y falla si no lo hay, si
# hay varios sin elegir uno con ANDROID_SERIAL, si no se ejecuta ninguna prueba
# o si se omite una de cámara (se omiten en un dispositivo sin cámara trasera,
# y eso no es haberlas pasado). Necesita además Node, en la versión mayor de
# `.node-version` y sin dependencias instaladas, para leer los informes. Las pruebas instalan la
# aplicación, giran la pantalla y cambian el idioma de la aplicación en ese
# dispositivo.
#
# Variables: ANDROID_HOME (o ANDROID_SDK_ROOT) y, si el NDK no está en
# `$ANDROID_HOME/ndk/<versión>`, ANDROID_NDK_HOME. Las versiones del NDK, de la
# API mínima y de las build-tools se leen de `mobile/android/gradle.properties`.
set -eu

abis="arm64-v8a:aarch64-linux-android:aarch64-linux-android
armeabi-v7a:armv7-linux-androideabi:armv7a-linux-androideabi
x86_64:x86_64-linux-android:x86_64-linux-android"

lint=
device=
for option in "$@"; do
  case "$option" in
    --lint) lint=lintDebug ;;
    --device) device=connectedDebugAndroidTest ;;
    *)
      printf '%s\n' "Uso: sh scripts/android.sh [--lint] [--device]" >&2
      exit 2
      ;;
  esac
done

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
# El núcleo se compila para tres ABI y Gradle deja su caché en `target/android`.
sh scripts/disk-budget.sh
. scripts/cargo-jobs.sh
. scripts/file-limit.sh
ndk_version=$(sh scripts/version.sh android-ndk)
api=$(sh scripts/version.sh android-minSdk)
build_tools_version=$(sh scripts/version.sh android-buildTools)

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
# Las build-tools fijadas traen el `aapt2` con el que se leen los permisos de
# la APK: se comprueba que están antes de compilar nada.
aapt2=$sdk/build-tools/$build_tools_version/aapt2
[ -x "$aapt2" ] || {
  printf '%s\n' "Faltan las build-tools $build_tools_version. Instálalas con: sdkmanager \"build-tools;$build_tools_version\"" >&2
  exit 1
}
# Dispositivo de las pruebas: se comprueba antes de compilar nada, para no
# descubrir al final que no había dónde ejecutarlas ni con qué leer sus informes.
if [ -n "$device" ]; then
  # Los informes los lee un guion de Node. Se exige la versión mayor fijada: con
  # un Node anterior el guion no llegaría a ejecutarse y la comprobación pasaría
  # vacía.
  node_version=$(sh scripts/version.sh node)
  case "$(node --version 2>/dev/null || true)" in
    "v${node_version%%.*}".*) ;;
    *)
      printf '%s\n' "Las pruebas en dispositivo necesitan Node ${node_version%%.*} para leer sus informes (.node-version fija $node_version)." >&2
      exit 1
      ;;
  esac
  adb=$sdk/platform-tools/adb
  [ -x "$adb" ] || {
    printf '%s\n' "Falta adb. Instálalo con: sdkmanager \"platform-tools\"" >&2
    exit 1
  }
  # Líneas «<serie><tab>device»: las de un dispositivo sin autorizar o apagado
  # dicen `unauthorized` u `offline` y no cuentan.
  ready=$("$adb" devices | tr -d '\r' | awk -F '\t' '$2 == "device" { print $1 }')
  if [ -n "${ANDROID_SERIAL:-}" ]; then
    printf '%s\n' "$ready" | grep -qxF "$ANDROID_SERIAL" || {
      printf '%s\n' "El dispositivo de ANDROID_SERIAL no está conectado y listo (míralo con: adb devices)." >&2
      exit 1
    }
  else
    case "$(printf '%s' "$ready" | grep -c . || true)" in
      1) ;;
      0)
        printf '%s\n' "No hay ningún dispositivo ni emulador listo para las pruebas en dispositivo. Arranca un emulador o conecta un teléfono con la depuración activada (míralo con: adb devices)." >&2
        exit 1
        ;;
      *)
        printf '%s\n' "Hay varios dispositivos conectados. Elige uno con ANDROID_SERIAL=<serie> (míralos con: adb devices): las pruebas instalan la aplicación y giran la pantalla." >&2
        exit 1
        ;;
    esac
  fi
  # Quién tiene el foco en el dispositivo: se escribe antes de las pruebas y si
  # fallan.
  focus() {
    "$adb" shell dumpsys window 2>/dev/null | tr -d '\r' | grep -E 'mCurrentFocus|mFocusedApp' || true
  }
fi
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
  # El bucle lee de una tubería: ninguna orden de dentro debe heredar esa entrada.
  rustup target add "$target" >/dev/null </dev/null
  variable=$(printf '%s' "$target" | tr 'a-z-' 'A-Z_')
  env "CARGO_TARGET_${variable}_LINKER=$bin/$clang$api-clang" \
    cargo build --locked --release -p sealedlines-mobile --target "$target" </dev/null
  mkdir -p "$libraries/$abi"
  cp "target/$target/release/libsealedlines_mobile.so" "$libraries/$abi/"
done

printf '%s\n' "Pruebas Java, APK de depuración y APK de pruebas en dispositivo"
# `assembleDebugAndroidTest` compila las pruebas en dispositivo aunque no se
# ejecuten: así no dejan de compilar sin que se note.
results=target/android/app/outputs/androidTest-results/connected
rm -rf "$results"
gradle() {
  (cd mobile/android && ANDROID_HOME=$sdk ./gradlew --no-daemon \
    --project-cache-dir "$root/target/android/gradle" "$@")
}
# shellcheck disable=SC2086 # $lint va vacío o con una sola tarea.
gradle testDebugUnitTest assembleDebug assembleDebugAndroidTest $lint
if [ -n "$device" ]; then
  # Varias pruebas necesitan que la ventana de la aplicación reciba el foco y la
  # tecla Atrás. Mientras se compila con el emulador arrancado en la misma
  # máquina, el sistema puede dejar encima un diálogo («… no responde») que se
  # lo quita. Se cierra aquí, con todo compilado y justo antes de la primera
  # prueba, en una segunda llamada a Gradle que ya solo instala y ejecuta en el
  # dispositivo comprobado arriba (el de ANDROID_SERIAL, si se dio). Las pruebas
  # lo vuelven a cerrar al abrir cada actividad (`Device`).
  printf '%s\n' "Foco del dispositivo antes de las pruebas:"
  focus
  "$adb" shell am broadcast -a android.intent.action.CLOSE_SYSTEM_DIALOGS >/dev/null
  gradle "$device" || {
    status=$?
    printf '%s\n' "Foco del dispositivo tras el fallo:" >&2
    focus >&2
    # Gradle solo dice que hubo fallos: los nombres están en los informes.
    node scripts/android-results.mjs "$results" >&2 || true
    exit "$status"
  }
  # Gradle ya ha fallado si alguna prueba falla. Falta lo que da por bueno: que
  # no haya ninguna ejecutada o que las de cámara se hayan omitido. Lo decide
  # `scripts/android-results.mjs`, que lee los informes y tiene sus pruebas.
  node scripts/android-results.mjs "$results"
fi

apk=target/android/app/outputs/apk/debug/app-debug.apk
test_apk=target/android/app/outputs/apk/androidTest/debug/app-debug-androidTest.apk
for built in "$apk" "$test_apk"; do
  [ -f "$built" ] || {
    printf '%s\n' "Gradle no produjo $built" >&2
    exit 1
  }
done
# Contrato del producto: la APK solo pide la cámara. Sin red.
permissions=$("$aapt2" dump permissions "$apk" | grep "uses-permission" || true)
expected="uses-permission: name='android.permission.CAMERA'"
[ "$permissions" = "$expected" ] || {
  printf '%s\n%s\n' "La APK declara permisos distintos de la cámara:" "$permissions" >&2
  exit 1
}
printf '%s\n' "Permisos de la APK: solo android.permission.CAMERA"
# Y lleva el núcleo para las tres arquitecturas: un bucle que se quedara corto
# dejaría una APK que arranca y no puede comprobar nada.
contents=$(unzip -Z1 "$apk")
for abi in $(printf '%s\n' "$abis" | cut -d: -f1); do
  printf '%s\n' "$contents" | grep -qxF "lib/$abi/libsealedlines_mobile.so" || {
    printf '%s\n' "La APK no lleva el núcleo para $abi" >&2
    exit 1
  }
done
printf '%s\n' "Núcleo en la APK: $(printf '%s\n' "$abis" | cut -d: -f1 | tr '\n' ' ')"
if command -v sha256sum >/dev/null 2>&1; then
  sha256sum "$apk"
else
  shasum -a 256 "$apk"
fi
