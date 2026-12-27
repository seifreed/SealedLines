#!/bin/sh
# Compila «SealedLines Verify» para iOS: el núcleo Rust para el iPhone y para
# el simulador, empaquetado en `target/ios/SealedLinesCore.xcframework`, y
# después la aplicación, con sus pruebas, en un simulador y sin firmar. Queda
# fuera de `scripts/check.sh` porque necesita macOS y Xcode. No firma, no
# instala en ningún teléfono y no publica nada.
#
#   sh scripts/ios.sh          núcleo, aplicación y pruebas en un simulador
#   sh scripts/ios.sh --core   solo el núcleo: se queda en el xcframework
#
# Sin `--core` comprueba antes el formato y el estilo de las fuentes Swift
# (`swift format lint --strict`, que viene con Xcode, con `mobile/ios/.swift-format`),
# crea un simulador propio, lo arranca, espera a que termine de arrancar, lo usa
# por su identificador y lo borra al terminar; no toca ningún otro. Con
# IOS_SIMULATOR_UDID=<identificador> usa ese simulador y no lo borra; si lo
# encuentra apagado lo arranca y lo vuelve a apagar al acabar.
#
# Un simulador arrancado ocupa mucha memoria (unos 19 GB medidos con Xcode 27),
# y varios a la vez dejan la máquina sin ella. Por eso, sin `--core`:
#
# - Solo hay una ejecución a la vez en la máquina. La segunda espera a que la
#   primera termine, hasta IOS_LOCK_WAIT segundos (3600 si no se dice; con 0
#   no espera), y si no le llega el turno termina con error sin haber creado
#   nada. Espera en vez de fallar porque quien la lanza quiere el resultado,
#   y repetirla a mano es lo que acaba con dos a la vez. El cerrojo es del
#   sistema (`lockf`) sobre `/tmp/sealedlines-ios.lock`: se suelta solo cuando
#   el guion termina, también si lo matan, y nunca queda uno viejo que retirar
#   (el archivo que queda no es un cerrojo: nadie lo tiene). El guion crea ese
#   archivo solo si no existe, nunca escribe en él y no lo abre si es un enlace
#   o no es un archivo corriente: está en una carpeta donde escribe cualquier
#   cuenta de la máquina. SEALEDLINES_IOS_LOCK cambia la ruta (la usan las pruebas).
# - Al empezar borra los simuladores que dejó una ejecución que murió sin
#   poder borrar el suyo: los que se llaman exactamente `SealedLinesVerify-<pid>`
#   y cuyo proceso `<pid>` ya no existe. Ningún otro: ni los que tienen su
#   proceso vivo ni los de otro nombre.
#
# La versión mayor mínima de Xcode se lee de `scripts/tools.properties` y la de
# Rust de `rust-toolchain.toml`. El núcleo se compila con el destino de
# despliegue por omisión de Rust, el más bajo que admite: así sirve para
# cualquier versión mínima de iOS que fije el proyecto de Xcode.
set -eu

# Destinos de Rust. El primero es el iPhone; los otros dos son el simulador en
# un Mac con Apple Silicon y en uno con Intel, que van juntos en un binario.
device_target=aarch64-apple-ios
simulator_targets="aarch64-apple-ios-sim x86_64-apple-ios"
package=sealedlines-ios
built=libsealedlines_ios.a
library=libSealedLinesCore.a
scheme=SealedLinesVerify

core_only=
for option in "$@"; do
  case "$option" in
    --core) core_only=1 ;;
    *)
      printf '%s\n' "Uso: sh scripts/ios.sh [--core]" >&2
      exit 2
      ;;
  esac
done

fail() {
  printf '%s\n' "$1" >&2
  exit 1
}

[ "$(uname -s)" = Darwin ] ||
  fail "El verificador de iOS solo se compila en macOS con Xcode (este sistema es $(uname -s))."

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
for tool in xcodebuild xcrun lipo nm rustup cargo lockf; do
  command -v "$tool" >/dev/null 2>&1 ||
    fail "Falta $tool. Hacen falta Xcode (con sus herramientas de línea de órdenes) y rustup."
done
# Tope de tamaño por archivo para todo lo que se lanza desde aquí. El de los
# demás controles (4 GiB) no sirve: con un tope de 32 GiB o menos el sistema de
# compilación de Xcode se cae al empezar («The Xcode build system has
# crashed»; medido con Xcode 27.3: falla con 4, 16, 24 y 32 GiB, compila con
# 48 y 64). Aquí es de 64 GiB si el entorno no dice otro.
SEALEDLINES_FILE_LIMIT_KB=${SEALEDLINES_FILE_LIMIT_KB:-67108864}
. scripts/file-limit.sh
file_limit=$(ulimit -f)
[ -n "$core_only" ] || [ "$file_limit" = unlimited ] || [ "$file_limit" -ge 50331648 ] ||
  fail "Con un tope de tamaño por archivo menor de 48 GiB (hay $file_limit KiB) Xcode no compila. Quita SEALEDLINES_FILE_LIMIT_KB o súbelo."
xcode_minimum=$(sh scripts/version.sh xcode)
# `xcodebuild -version` falla si solo están las herramientas de línea de
# órdenes, sin Xcode: no hay SDK de iOS con el que compilar.
xcode=$(xcodebuild -version 2>/dev/null | sed -n 's/^Xcode //p' || true)
[ -n "$xcode" ] ||
  fail "No hay un Xcode activo. Instálalo y elígelo con: sudo xcode-select -s /Applications/Xcode.app"
[ "${xcode%%.*}" -ge "$xcode_minimum" ] ||
  fail "Hace falta Xcode $xcode_minimum o posterior (instalado: $xcode)."
project=mobile/ios/$scheme.xcodeproj
[ -n "$core_only" ] || [ -d "$project" ] ||
  fail "No existe $project. Para compilar solo el núcleo: sh scripts/ios.sh --core"

# Turno único en la máquina. El cerrojo va con el descriptor 9 de este
# proceso: el sistema lo suelta cuando termina, sea como sea.
take_turn() {
  lock=${SEALEDLINES_IOS_LOCK:-/tmp/sealedlines-ios.lock}
  wait=${IOS_LOCK_WAIT:-3600}
  case "$wait" in
    '' | *[!0-9]*) fail "IOS_LOCK_WAIT debe ser un número de segundos (es «${wait}»)." ;;
  esac
  # Lo crea quien llega primero, vacío y para que lo lea cualquier cuenta: el
  # turno es de todas. Con `set -C` la creación falla, sin tocar nada, si ya
  # hay algo con ese nombre, también un enlace: no se crea ni se vacía nada a
  # través de él. Que ya exista es lo normal y no es un error.
  (umask 022 && set -C && : >"$lock") 2>/dev/null || true
  # Y solo se abre, para leer, un archivo corriente: por un enlace se llegaría
  # a un archivo ajeno, y abrir una tubería dejaría el guion esperando.
  [ ! -L "$lock" ] && [ -f "$lock" ] && [ -r "$lock" ] ||
    fail "El cerrojo $lock no es un archivo corriente que se pueda leer (¿un enlace?). Bórralo y repite."
  exec 9<"$lock"
  if ! lockf -s -t 0 9; then
    [ "$wait" -gt 0 ] ||
      fail "Otra ejecución de scripts/ios.sh está usando el simulador. Espera a que termine."
    printf '%s\n' "Otra ejecución de scripts/ios.sh está usando el simulador: se espera su final, hasta $wait s"
    lockf -s -t "$wait" 9 ||
      fail "La otra ejecución de scripts/ios.sh no ha terminado en $wait s. No se ha creado ningún simulador."
  fi
}

# Borra los simuladores `SealedLinesVerify-<pid>` cuyo proceso ya no existe:
# los dejó una ejecución que murió antes de borrar el suyo.
sweep_orphans() {
  xcrun simctl list devices |
    sed -n 's/^ *SealedLinesVerify-\([0-9][0-9]*\) (\([0-9A-Fa-f-]*\)) (.*$/\1 \2/p' |
    while read -r owner orphan; do
      if ! ps -p "$owner" >/dev/null 2>&1; then
        xcrun simctl shutdown "$orphan" >/dev/null 2>&1 || true
        xcrun simctl delete "$orphan" >/dev/null 2>&1 || true
        printf '%s\n' "Simulador huérfano borrado: SealedLinesVerify-$owner ($orphan)"
      fi
    done
}

if [ -z "$core_only" ]; then
  take_turn
  sweep_orphans
  # Lo primero, porque es lo más rápido: sin Rust ni simulador.
  xcrun swift-format lint --strict --recursive mobile/ios ||
    fail "Las fuentes Swift no pasan el control de formato y estilo. Para formatearlas: xcrun swift-format format --in-place --recursive mobile/ios"
  printf '%s\n' "Formato y estilo de las fuentes Swift: sin avisos"
fi

# Un destino de despliegue heredado (por ejemplo, de una fase de Xcode) no
# decide el del núcleo.
unset IPHONEOS_DEPLOYMENT_TARGET

printf '%s\n' "Núcleo Rust para iOS (Xcode $xcode)"
for target in $device_target $simulator_targets; do
  rustup target add "$target" >/dev/null
  cargo build --locked --release -p "$package" --target "$target"
done

output=$root/target/ios
framework=$output/SealedLinesCore.xcframework
rm -rf "$output/core" "$framework"
mkdir -p "$output/core/device" "$output/core/simulator" "$output/core/headers"
cp mobile/ios/Core/sealedlines.h mobile/ios/Core/module.modulemap "$output/core/headers/"
cp "target/$device_target/release/$built" "$output/core/device/$library"
simulator_slices=
for target in $simulator_targets; do
  simulator_slices="$simulator_slices target/$target/release/$built"
done
# shellcheck disable=SC2086 # Una ruta por destino, sin espacios.
lipo -create $simulator_slices -output "$output/core/simulator/$library"
xcodebuild -create-xcframework \
  -library "$output/core/device/$library" -headers "$output/core/headers" \
  -library "$output/core/simulator/$library" -headers "$output/core/headers" \
  -output "$framework"

# Lo que declara la cabecera es lo que debe exportar cada segmento, ni más ni
# menos: un símbolo `sealedlines_` de más o de menos es un fallo.
declared=$(sed -n 's/^[a-z].*[ *]\(sealedlines_[a-z_]*\)(.*;$/\1/p' mobile/ios/Core/sealedlines.h | sort)
[ -n "$declared" ] || fail "No se leyó ninguna función de mobile/ios/Core/sealedlines.h."
# check_slice <carpeta del xcframework> <arquitectura>...
check_slice() {
  slice=$framework/$1
  shift
  for file in "$library" Headers/sealedlines.h Headers/module.modulemap; do
    [ -f "$slice/$file" ] || fail "El xcframework no lleva ${slice##*/}/$file."
  done
  [ "$(lipo -archs "$slice/$library" | wc -w | tr -d ' ')" -eq $# ] ||
    fail "${slice##*/} lleva otras arquitecturas: $(lipo -archs "$slice/$library")"
  for architecture in "$@"; do
    lipo "$slice/$library" -verify_arch "$architecture" ||
      fail "${slice##*/} no lleva la arquitectura $architecture."
    exported=$(nm -gU -arch "$architecture" "$slice/$library" 2>/dev/null |
      sed -n 's/^.* T _\(sealedlines_.*\)$/\1/p' | sort)
    [ "$exported" = "$declared" ] || {
      printf '%s\n' "${slice##*/} ($architecture) no exporta lo que declara la cabecera:" >&2
      printf '%s\n' "$exported" >&2
      exit 1
    }
  done
}
check_slice ios-arm64 arm64
check_slice ios-arm64_x86_64-simulator arm64 x86_64
printf '%s\n' "SealedLinesCore.xcframework: iPhone (arm64) y simulador (arm64, x86_64), con $(printf '%s\n' "$declared" | wc -l | tr -d ' ') funciones cada uno"
if command -v sha256sum >/dev/null 2>&1; then
  (cd "$framework" && sha256sum "ios-arm64/$library" "ios-arm64_x86_64-simulator/$library")
else
  (cd "$framework" && shasum -a 256 "ios-arm64/$library" "ios-arm64_x86_64-simulator/$library")
fi
[ -z "$core_only" ] || exit 0

printf '%s\n' "Aplicación y pruebas en un simulador, sin firmar"
simulator=${IOS_SIMULATOR_UDID:-}
created=
booted=
# Estado del simulador según `simctl`: `Booted`, `Shutdown`… o nada si no existe.
simulator_state() {
  xcrun simctl list devices | sed -n "s/^.*($simulator) (\([A-Za-z ]*\)).*$/\1/p" | head -n 1
}
release_simulator() {
  [ -z "$booted" ] || xcrun simctl shutdown "$simulator" >/dev/null 2>&1 || true
  [ -z "$created" ] || xcrun simctl delete "$created" >/dev/null 2>&1 || true
}
trap release_simulator EXIT
trap 'exit 1' HUP INT TERM
if [ -z "$simulator" ]; then
  # El sistema de iOS más reciente que deje crear un simulador, con el modelo
  # de iPhone más reciente que ese sistema admita. Un sistema puede figurar
  # instalado y no dejar crear ninguno (su imagen no está montada), y un
  # modelo nuevo no existe en un sistema anterior: se prueban en orden.
  models=$(xcrun simctl list devicetypes | sed -n 's/^iPhone.*(\(com\.apple\.CoreSimulator\.SimDeviceType\.[^)]*\))$/\1/p')
  [ -n "$models" ] || fail "Este Xcode no ofrece ningún modelo de iPhone para el simulador."
  runtimes=$(xcrun simctl list runtimes | sed -n 's/^iOS .* - \(com\.apple\.CoreSimulator\.SimRuntime\.iOS-[^ ]*\).*$/\1/p' | sort -r)
  for runtime in $runtimes; do
    for model in $models; do
      created=$(xcrun simctl create "SealedLinesVerify-$$" "$model" "$runtime" 2>/dev/null) && break 2
      created=
    done
  done
  [ -n "$created" ] ||
    fail "No se pudo crear el simulador. Instala un sistema de iOS en Xcode > Settings > Components."
  simulator=$created
fi
state=$(simulator_state)
[ -n "$state" ] || fail "No existe el simulador $simulator."
# `xcodebuild test` arranca por su cuenta un simulador apagado, pero instala y
# lanza la aplicación en cuanto el dispositivo contesta. En el primer arranque
# de un simulador recién creado eso ocurre antes de que el sistema termine de
# prepararse, y el lanzamiento falla porque todavía no conoce la aplicación
# («unknown to FrontBoard»). Aquí se arranca y se espera a que `simctl` dé el
# arranque por terminado.
if [ "$state" != Booted ]; then
  xcrun simctl boot "$simulator" || fail "No se pudo arrancar el simulador $simulator (estado: $state)."
  booted=1
fi
xcrun simctl bootstatus "$simulator" >/dev/null ||
  fail "El simulador $simulator no terminó de arrancar."
printf '%s\n' "Simulador $simulator arrancado: $(xcrun simctl list devices | sed -n "s/^ *\(.*\) ($simulator).*$/\1/p" | head -n 1)"

# Lo que sirve para entender en la integración continua un fallo de las
# pruebas: el estado del simulador, si el sistema llegó a registrar la
# aplicación y cómo quedó firmado lo compilado. Sin contenido de nadie.
diagnose() {
  app=$output/DerivedData/Build/Products/Debug-iphonesimulator/$scheme.app
  {
    printf '%s\n' "Diagnóstico del fallo en el simulador $simulator"
    printf '%s\n' "  estado: $(simulator_state)"
    printf '%s\n' "  sistema: $(xcrun simctl list devices | awk -v id="$simulator" '/^-- /{runtime=$0} index($0, id){print runtime; exit}')"
    printf '%s\n' "  aplicaciones registradas: $(xcrun simctl listapps "$simulator" 2>/dev/null | grep -c 'CFBundleIdentifier' || true)"
    if xcrun simctl get_app_container "$simulator" org.sealedlines.verify app >/dev/null 2>&1; then
      printf '%s\n' "  org.sealedlines.verify: instalada y registrada"
    else
      printf '%s\n' "  org.sealedlines.verify: el sistema no la conoce"
    fi
    if [ -d "$app" ]; then
      printf '%s\n' "  compilada: sí ($(codesign -dv "$app" 2>&1 | sed -n 's/^CodeDirectory.*flags=\([^ ]*\).*$/\1/p'), $(codesign -dv "$app" 2>&1 | sed -n 's/^\(Sealed Resources[^=]*=[a-z]*\).*$/\1/p'))"
    else
      printf '%s\n' "  compilada: no"
    fi
  } >&2
}
# Compilar, instalar y probar, por separado. Un simulador recién creado da su
# arranque por terminado antes de poder instalar nada: durante unos segundos
# rechaza la instalación («Failed to locate promise»), y `xcodebuild test`,
# que instala en cuanto ha compilado, falla sin haber ejecutado una prueba si
# la compilación fue corta. Aquí se espera a que el sistema instale la
# aplicación, que es la condición, y después se prueba lo ya compilado.
xcodebuild build-for-testing \
  -project "$project" -scheme "$scheme" \
  -destination "platform=iOS Simulator,id=$simulator" \
  -derivedDataPath "$output/DerivedData" \
  CODE_SIGNING_ALLOWED=NO ||
  fail "La aplicación o sus pruebas no compilan."
waited=0
until xcrun simctl install "$simulator" "$output/DerivedData/Build/Products/Debug-iphonesimulator/$scheme.app" >/dev/null 2>&1; do
  [ "$waited" -lt 180 ] || {
    diagnose
    fail "El simulador $simulator no instala la aplicación tras $waited s."
  }
  sleep 5
  waited=$((waited + 5))
done
[ "$waited" -eq 0 ] || printf '%s\n' "El simulador tardó $waited s en poder instalar la aplicación"
xcodebuild test-without-building \
  -project "$project" -scheme "$scheme" \
  -destination "platform=iOS Simulator,id=$simulator" \
  -derivedDataPath "$output/DerivedData" || {
  diagnose
  fail "Las pruebas de la aplicación no han pasado en el simulador $simulator."
}
printf '%s\n' "SealedLines Verify para iOS: compilada y probada en el simulador $simulator"
