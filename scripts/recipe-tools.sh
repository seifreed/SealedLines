#!/bin/sh
# ShellCheck y actionlint en la versión fijada en `scripts/tools.properties`,
# descargados de su release para Linux x64 en el ejecutor de GitHub. Cada
# archivo se comprueba contra la huella SHA-256 fijada antes de extraerlo: una
# release sustituida no llega a ejecutarse. Quedan en /usr/local/bin.
#
# Lo llama `.github/actions/recipe-tools`.
set -eu
[ $# -eq 0 ] || {
  printf '%s\n' "Uso: sh scripts/recipe-tools.sh" >&2
  exit 2
}
root=$(cd "$(dirname "$0")/.." && pwd)
if [ "$RUNNER_OS-$RUNNER_ARCH" != "Linux-X64" ]; then
  printf '%s\n' "Estas herramientas solo están fijadas para Linux x64." >&2
  exit 1
fi
work="$RUNNER_TEMP/recipe-tools"
mkdir -p "$work"
cd "$work"

shellcheck=$(sh "$root/scripts/version.sh" shellcheck)
sum=$(sh "$root/scripts/version.sh" shellcheck-linux-x86_64-sha256)
archive="shellcheck-v$shellcheck.linux.x86_64.tar.xz"
curl --proto '=https' --tlsv1.2 -fsSLO "https://github.com/koalaman/shellcheck/releases/download/v$shellcheck/$archive"
printf '%s\n' "$sum  $archive" >"$archive.sha256"
sha256sum --check --strict "$archive.sha256"
tar -xJf "$archive" --strip-components=1 "shellcheck-v$shellcheck/shellcheck"

actionlint=$(sh "$root/scripts/version.sh" actionlint)
sum=$(sh "$root/scripts/version.sh" actionlint-linux-amd64-sha256)
archive="actionlint_${actionlint}_linux_amd64.tar.gz"
curl --proto '=https' --tlsv1.2 -fsSLO "https://github.com/rhysd/actionlint/releases/download/v$actionlint/$archive"
printf '%s\n' "$sum  $archive" >"$archive.sha256"
sha256sum --check --strict "$archive.sha256"
tar -xzf "$archive" actionlint

# /usr/local/bin va antes que /usr/bin, donde el ejecutor trae su propio ShellCheck.
sudo install -m 0755 shellcheck actionlint /usr/local/bin/
