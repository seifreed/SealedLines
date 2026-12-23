#!/bin/sh
# Control de Clippy del proyecto: todo aviso es un error, salvo los lints del
# criterio C6 que la refactorización aún no cumple, que se informan sin romper
# el control. La lista solo puede menguar: al limpiar un lint se borra de aquí
# y queda bloqueado por `-D warnings`. El último paquete la deja vacía y sube
# `[workspace.lints]` a `deny`.
# Los argumentos se pasan a `cargo clippy` (por ejemplo `--message-format=json`).
set -eu
pending="
clippy::unwrap_used
clippy::expect_used
clippy::print_stdout
clippy::cast_possible_truncation
clippy::cast_sign_loss
clippy::too_many_lines
clippy::cognitive_complexity
unreachable_pub
"
flags=""
for lint in $pending; do
  flags="$flags --force-warn $lint"
done
# shellcheck disable=SC2086
exec cargo clippy --workspace --all-targets --locked "$@" -- -D warnings $flags
