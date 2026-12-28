#!/bin/sh
set -eu
[ $# -gt 0 ] || {
  printf '%s\n' "Uso: sh scripts/limited.sh <orden> [<argumento>...]" >&2
  exit 2
}
# shellcheck source=scripts/file-limit.sh
. "$(dirname "$0")/file-limit.sh"
exec "$@"
