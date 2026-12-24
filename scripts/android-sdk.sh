#!/bin/sh
# SDK de Android fijado en el ejecutor de GitHub: NDK, plataforma y build-tools
# de `mobile/android/gradle.properties`, instalados en el SDK que trae el
# ejecutor (ANDROID_HOME), y JAVA_HOME apuntando al JDK de la versión fijada.
#
# Lo llama `.github/actions/android`; escribe JAVA_HOME en GITHUB_ENV.
set -eu
[ $# -eq 0 ] || {
  printf '%s\n' "Uso: sh scripts/android-sdk.sh" >&2
  exit 2
}
cd "$(dirname "$0")/.."
sdkmanager="$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager"
# `yes` termina por SIGPIPE al cerrarse la tubería; si queda una licencia sin
# aceptar, falla la instalación de la línea siguiente.
yes | "$sdkmanager" --licenses >/dev/null || true
"$sdkmanager" "ndk;$(sh scripts/version.sh android-ndk)" \
  "platforms;android-$(sh scripts/version.sh android-compileSdk).$(sh scripts/version.sh android-compileSdkMinor)" \
  "build-tools;$(sh scripts/version.sh android-buildTools)"

# El ejecutor trae varios JDK en JAVA_HOME_<versión>_X64; se elige el fijado.
java=$(sh scripts/version.sh android-java)
case "$java" in
  *[!0-9]* | "")
    printf '%s\n' "La versión de Java fijada no es un número." >&2
    exit 1
    ;;
esac
java_home=$(printenv "JAVA_HOME_${java}_X64" || true)
[ -n "$java_home" ] || {
  printf '%s\n' "El ejecutor no define JAVA_HOME_${java}_X64." >&2
  exit 1
}
# Ruta del propio ejecutor: nada de lo que escribe este guion viene de fuera.
printf '%s\n' "JAVA_HOME=$java_home" >>"$GITHUB_ENV"
