#!/bin/sh
# Compilación y pruebas Linux aisladas; solo se monta código y evidencia sintética.
set -eu
mkdir -p artifacts/linux
if ! git diff --quiet || ! git diff --cached --quiet; then
  echo 'Confirma los cambios antes de probar el snapshot del commit.' >&2
  exit 1
fi
snapshot=$(mktemp -d)
trap 'rm -rf "$snapshot"' EXIT HUP INT TERM
git archive HEAD > "$snapshot/source.tar"
docker run -i --rm --name "sealedlines-linux-$$" --memory=6g --cpus=4 \
  -v "$snapshot:/snapshot:ro" -v "$PWD/artifacts/linux:/evidence" \
  -v sealedlines-linux-cargo:/root/.cargo -v sealedlines-linux-target:/work/target \
  -e SEALEDLINES_REVISION="$(git rev-parse HEAD)" -e SOURCE_DATE_EPOCH="$(git show -s --format=%ct HEAD)" \
  -e SEALEDLINES_SOURCE_DIRTY=false \
  -e CARGO_BUILD_JOBS=2 -e CI=true ubuntu:26.04 bash -se <<'CONTAINER'
# bash -se no propaga el fallo del primer eslabón de una tubería (curl | sh, grep | sha256sum).
set -o pipefail
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -y --no-install-recommends ca-certificates curl xz-utils build-essential perl pkg-config libwebkit2gtk-4.1-dev libxdo-dev libssl-dev librsvg2-dev patchelf libdbus-1-dev libwayland-dev xvfb xauth
mkdir -p /work
tar -C /work -xf /snapshot/source.tar
cd /work
curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain 1.100.1
export PATH="/root/.cargo/bin:$PATH"
rustup component add clippy rustfmt
case "$(dpkg --print-architecture)" in arm64) node_arch=arm64;; amd64) node_arch=x64;; *) echo "Arquitectura no admitida: $(dpkg --print-architecture)" >&2; exit 1;; esac
curl -fsSLO "https://nodejs.org/dist/v26.15.1/node-v26.15.1-linux-$node_arch.tar.xz"
curl -fsSLO https://nodejs.org/dist/v26.15.1/SHASUMS256.txt
grep " node-v26.15.1-linux-$node_arch.tar.xz\$" SHASUMS256.txt | sha256sum --check
tar -xJf "node-v26.15.1-linux-$node_arch.tar.xz" -C /usr/local --strip-components=1
npm install --global npm@11.21.3
npm ci
npm run build
npm test
npm run accessibility
npm run inventory
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
npm run interop
npm run package -- --bundles deb
mkdir -p /evidence/interop
cargo run --locked -p sealedlines-protocol --example interop_generate -- /evidence/interop
cp target/release/bundle/deb/*.deb /evidence/
cp artifacts/build.json artifacts/SBOM.cdx.json artifacts/THIRD_PARTY_LICENSES.txt artifacts/license-review.json /evidence/
sha256sum /evidence/*.deb > /evidence/SHA256SUMS
rustc -vV > /evidence/rustc.txt
node --version > /evidence/node.txt
cat /etc/os-release > /evidence/os-release.txt
CONTAINER
