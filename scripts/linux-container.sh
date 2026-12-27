#!/bin/sh
# Etapa funcional (`scripts/functional.sh`) y paquete Debian en un contenedor Linux aislado;
# solo se monta código y evidencia sintética. El superusuario del contenedor solo instala
# paquetes del sistema y Node: compilar, probar y empaquetar lo hace un usuario sin privilegios,
# porque las pruebas que provocan fallos quitando permisos no comprueban nada como superusuario.
set -eu
# El tope de tamaño por archivo de este equipo: el archivo de fuentes y lo que
# escriba el cliente de Docker. Dentro del contenedor lo pone `unprivileged`.
# shellcheck source=scripts/file-limit.sh
. "$(dirname "$0")/file-limit.sh"
if ! git diff --quiet || ! git diff --cached --quiet; then
  echo 'Confirma los cambios antes de probar el snapshot del commit.' >&2
  exit 1
fi
# La evidencia de una ejecución anterior no puede pasar por la de esta.
rm -rf artifacts/linux
mkdir -p artifacts/linux
snapshot=$(mktemp -d)
trap 'rm -rf "$snapshot"' EXIT
# Una señal detiene el guion: sin `exit`, la trampa la absorbe y se sigue.
trap 'exit 1' HUP INT TERM
git archive HEAD > "$snapshot/source.tar"
docker run -i --rm --name "sealedlines-linux-$$" --memory=6g --cpus=4 \
  -v "$snapshot:/snapshot:ro" -v "$PWD/artifacts/linux:/evidence" \
  -v sealedlines-linux-cargo:/cargo -v sealedlines-linux-target:/work/target \
  -e SEALEDLINES_HOST_UID="$(id -u)" \
  -e SEALEDLINES_REVISION="$(git rev-parse HEAD)" -e SOURCE_DATE_EPOCH="$(git show -s --format=%ct HEAD)" \
  -e SEALEDLINES_SOURCE_DIRTY=false \
  -e CARGO_BUILD_JOBS=2 -e CI=true ubuntu:26.04 bash -se <<'CONTAINER'
# bash -se no propaga el fallo del primer eslabón de una tubería.
set -o pipefail
# El guion llega por la entrada estándar: una orden que la leyera se tragaría
# el resto y el contenedor saldría con 0 sin haberlo ejecutado. Va entero en una
# función que se llama con la entrada cerrada.
#
# Lo que hace el usuario sin privilegios: Rust, dependencias, etapa funcional, paquete y evidencia.
unprivileged() {
if [ "$(id -u)" -eq 0 ]; then
  echo 'La etapa funcional no se ejecuta como superusuario.' >&2
  exit 1
fi
cd /work
# El contenedor no hereda el tope del equipo: vale desde aquí para Rust, las
# dependencias, la etapa funcional, el paquete y la evidencia.
. scripts/file-limit.sh
"$downloads/rustup-init" -y --profile minimal --default-toolchain "$rust_version"
rustup component add clippy rustfmt
npm ci
npm --prefix verify ci
npm --prefix lint ci
# La misma etapa funcional que `scripts/check.sh`, sin la consulta de dependencias.
sh scripts/functional.sh
npm run package -- --bundles deb
mkdir -p /evidence/interop
cargo run --locked -p sealedlines-protocol --example interop_generate -- /evidence/interop
cp target/release/bundle/deb/*.deb /evidence/
cp artifacts/build.json artifacts/SBOM.cdx.json artifacts/THIRD_PARTY_LICENSES.txt artifacts/license-review.json /evidence/
(cd /evidence && sha256sum ./*.deb > SHA256SUMS)
rustc -vV > /evidence/rustc.txt
node --version > /evidence/node.txt
cat /etc/os-release > /evidence/os-release.txt
}
main() {
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -y --no-install-recommends ca-certificates curl git xz-utils build-essential perl pkg-config libwebkit2gtk-4.1-dev libxdo-dev libssl-dev librsvg2-dev patchelf libdbus-1-dev libwayland-dev xvfb xauth
mkdir -p /work
tar -C /work -xf /snapshot/source.tar
cd /work
# Las versiones y las huellas salen de su única fuente en el propio snapshot. Nada de lo que se
# descarga se ejecuta ni se extrae sin comprobar antes su SHA-256 contra la fijada en el
# repositorio: ni el instalador de Rust ni Node se dan por buenos por venir de su origen.
rust_version=$(sh scripts/version.sh rust)
node_version=$(sh scripts/version.sh node)
npm_version=$(sh scripts/version.sh npm)
rustup_version=$(sh scripts/version.sh rustup)
case "$(dpkg --print-architecture)" in
  arm64) node_arch=arm64; rust_target=aarch64-unknown-linux-gnu;;
  amd64) node_arch=x64; rust_target=x86_64-unknown-linux-gnu;;
  *) echo "Arquitectura no admitida: $(dpkg --print-architecture)" >&2; exit 1;;
esac
rustup_sum=$(sh scripts/version.sh "rustup-init-$rust_target-sha256")
node_sum=$(sh scripts/version.sh "node-v$node_version-linux-$node_arch-sha256")
downloads=$(mktemp -d)
curl --proto '=https' --tlsv1.2 -fsSL -o "$downloads/rustup-init" "https://static.rust-lang.org/rustup/archive/$rustup_version/$rust_target/rustup-init"
echo "$rustup_sum  $downloads/rustup-init" | sha256sum --check --strict
chmod +x "$downloads/rustup-init"
node_archive="node-v$node_version-linux-$node_arch.tar.xz"
curl --proto '=https' --tlsv1.2 -fsSL -o "$downloads/$node_archive" "https://nodejs.org/dist/v$node_version/$node_archive"
echo "$node_sum  $downloads/$node_archive" | sha256sum --check --strict
tar -xJf "$downloads/$node_archive" -C /usr/local --strip-components=1
npm install --global "npm@$npm_version"
# El usuario sin privilegios lleva el identificador de quien lanza el guion, para que la
# evidencia que deja en la carpeta montada sea suya; si lo lanza el superusuario, uno cualquiera.
builder_uid=$SEALEDLINES_HOST_UID
if [ "$builder_uid" -eq 0 ]; then builder_uid=1000; fi
useradd --non-unique --uid "$builder_uid" --create-home --shell /bin/bash builder
# Los volúmenes de cargo y de `target` pueden venir de una ejecución anterior con otro dueño.
chown -R builder: /work /cargo "$downloads"
chown builder: /evidence
export downloads rust_version
export HOME=/home/builder CARGO_HOME=/cargo RUSTUP_HOME=/home/builder/.rustup
export PATH="/cargo/bin:$PATH"
runuser -u builder -- bash -c "$(declare -f unprivileged); set -euo pipefail; unprivileged"
rm -rf "$downloads"
}
main </dev/null
exit
CONTAINER
# Salir con 0 no basta: la evidencia tiene que estar y cuadrar con su suma.
if command -v sha256sum >/dev/null 2>&1; then
  (cd artifacts/linux && sha256sum --check --strict SHA256SUMS)
else
  (cd artifacts/linux && shasum -a 256 --check --strict SHA256SUMS)
fi
