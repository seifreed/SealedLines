#!/bin/sh
# Mide los criterios C1–C10 de la refactorización Rust e imprime una tabla.
# Sin argumentos informa y termina con 0; con `--enforce` termina con 1 si
# alguna medida incumple. Debe ejecutarse desde la raíz del repositorio.
set -eu

enforce=0
[ "${1:-}" = "--enforce" ] && enforce=1

# Línea base auditada: pruebas listadas (incluidas las ignoradas) y revisión.
baseline_tests=157
baseline_commit=f002db2
max_file_lines=400
max_expects=2

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
failures=0

# Fuentes de producción: todo `src/` salvo pruebas y su soporte.
production() {
  find "$@" -name '*.rs' 2>/dev/null |
    grep -v -e '/tests/' -e '/tests\.rs$' -e '/test_support' -e '/testing\.rs$' |
    sort
}
existing() {
  for directory in "$@"; do
    [ -d "$directory" ] && printf '%s\n' "$directory"
  done
  return 0
}
all_sources=$(existing crates/*/src src-tauri/src)
# Dominio y aplicación: las capas que no pueden tocar el sistema. Mientras
# `store` y `desktop` sean árboles de módulos del dominio, se descuentan.
inner_sources=$(existing crates/protocol/src crates/app/src)
# shellcheck disable=SC2086
production $all_sources >"$work/production"
# shellcheck disable=SC2086
production $inner_sources |
  grep -v -e '^crates/protocol/src/store/' -e '^crates/protocol/src/desktop/' >"$work/inner" || true

# Cuenta las líneas que casan con el patrón en la lista de archivos dada.
matches() {
  pattern=$1
  list=$2
  if [ -s "$list" ]; then
    tr '\n' '\0' <"$list" | xargs -0 grep -E -n -- "$pattern" /dev/null 2>/dev/null || true
  fi
}
count() {
  matches "$1" "$2" | wc -l | tr -d ' '
}

printf '%-4s %-58s %8s  %s\n' "" "Medida" "Valor" "Estado"
# row <criterio> <medida> <valor> <máximo admitido>
row() {
  if [ "$3" -le "$4" ]; then
    state="cumple"
  else
    state="INCUMPLE"
    failures=$((failures + 1))
  fi
  printf '%-4s %-58s %8s  %s\n' "$1" "$2" "$3" "$state"
}
# floor <criterio> <medida> <valor> <mínimo exigido>
floor() {
  if [ "$3" -ge "$4" ]; then
    state="cumple"
  else
    state="INCUMPLE"
    failures=$((failures + 1))
  fi
  printf '%-4s %-58s %8s  %s\n' "$1" "$2" "$3" "$state"
}
detail() {
  sed 's/^/       · /'
}

# --- C1 y C2: dependencias, según `cargo metadata` -------------------------
cargo metadata --format-version 1 --no-deps --locked >"$work/metadata.json"
node - "$work/metadata.json" >"$work/dependencies" <<'EOF'
const { readFileSync } = require("node:fs");
const { packages } = JSON.parse(readFileSync(process.argv[2], "utf8"));
const forbidden = new Set(["rusqlite", "tempfile", "libc", "windows-sys"]);
const outer = ["sealedlines-app", "sealedlines-store", "sealedlines-desktop"];
// Flechas admitidas entre los crates del proyecto (sin contar las de pruebas).
const allowed = {
  "sealedlines-protocol": [],
  "sealedlines-diagnostics": [],
  "sealedlines-app": ["sealedlines-protocol"],
  "sealedlines-store": ["sealedlines-app", "sealedlines-protocol"],
  "sealedlines-desktop": ["sealedlines-app", "sealedlines-protocol"],
  sealedlines: [
    "sealedlines-desktop",
    "sealedlines-store",
    "sealedlines-app",
    "sealedlines-diagnostics",
  ],
};
const names = new Set(packages.map((p) => p.name));
for (const p of packages) {
  const deps = p.dependencies.filter((d) => d.kind !== "dev").map((d) => d.name);
  if (p.name === "sealedlines-protocol") {
    for (const d of deps) {
      if (forbidden.has(d) || outer.includes(d)) console.log(`C1 ${p.name} -> ${d}`);
    }
  }
  for (const d of deps.filter((d) => names.has(d))) {
    if (!(allowed[p.name] ?? []).includes(d)) console.log(`C2 ${p.name} -> ${d}`);
  }
  if (!(p.name in allowed)) console.log(`C2 crate sin regla: ${p.name}`);
}
for (const name of outer) {
  if (!names.has(name)) console.log(`C2M falta el crate ${name}`);
}
EOF
dependency_rows() {
  grep "^$1 " "$work/dependencies" | cut -d' ' -f2- || true
}
row C1 "Dependencias prohibidas en el dominio" "$(dependency_rows C1 | wc -l | tr -d ' ')" 0
dependency_rows C1 | detail
row C2 "Dependencias entre crates fuera de la lista" "$(dependency_rows C2 | wc -l | tr -d ' ')" 0
dependency_rows C2 | detail
row C2 "Crates de la estructura final sin extraer" "$(dependency_rows C2M | wc -l | tr -d ' ')" 0
dependency_rows C2M | detail

# Regla de dependencias entre las cuatro capas, por las rutas que nombra cada
# archivo de producción. Vale igual cuando las capas son árboles de módulos
# de un crate (`crate::store`) que cuando son crates (`sealedlines_store`).
node - "$work/production" >"$work/layers" <<'EOF'
const { readFileSync } = require("node:fs");
const files = readFileSync(process.argv[2], "utf8").split("\n").filter(Boolean);
// Capas que cada una no puede nombrar. El dominio no figura: todas lo usan.
const forbidden = {
  domain: ["app", "store", "desktop"],
  app: ["store", "desktop"],
  store: ["desktop"],
  desktop: ["store"],
};
const layerOf = (file) => {
  const match = file.match(/^crates\/(protocol|app|store|desktop)\/src\/(?:(app|store|desktop)\/)?/);
  if (!match) return null;
  if (match[1] !== "protocol") return match[1];
  return match[2] ?? "domain";
};
// Primer segmento de cada elemento de un árbol `{a::b, c, d::{e}}`.
const heads = (tree) => {
  const names = [];
  let depth = 0;
  let item = "";
  for (const character of `${tree},`) {
    if (character === "{") depth += 1;
    if (character === "}") depth -= 1;
    if (character === "," && depth === 0) {
      const name = item.match(/^\s*([a-z_]+)/);
      if (name) names.push(name[1]);
      item = "";
    } else {
      item += character;
    }
  }
  return names;
};
// Capas que nombra el código: `crate::capa`, `crate::{capa::…}`, `super::capa`
// y los crates `sealedlines_capa`.
const named = (source) => {
  const code = source.replace(/\/\/.*$/gm, "");
  const names = new Set();
  for (const match of code.matchAll(/\b(?:crate|super)::([a-z_]+)/g)) names.add(match[1]);
  for (const match of code.matchAll(/\bsealedlines_([a-z]+)/g)) names.add(match[1]);
  for (const match of code.matchAll(/\bcrate::\{/g)) {
    let depth = 1;
    let end = match.index + match[0].length;
    while (depth > 0 && end < code.length) {
      if (code[end] === "{") depth += 1;
      if (code[end] === "}") depth -= 1;
      end += 1;
    }
    for (const name of heads(code.slice(match.index + match[0].length, end - 1))) names.add(name);
  }
  return names;
};
for (const file of files) {
  const layer = layerOf(file);
  if (!layer) continue;
  const names = named(readFileSync(file, "utf8"));
  for (const other of forbidden[layer]) {
    if (names.has(other)) console.log(`${file}: ${layer} -> ${other}`);
  }
}
EOF
row C2 "Importaciones entre capas fuera de la regla" "$(wc -l <"$work/layers" | tr -d ' ')" 0
detail <"$work/layers"

# --- C3: el dominio y la aplicación no tocan el sistema ---------------------
grep -v '/metrics\.rs$' "$work/inner" >"$work/inner_no_metrics" || true
row C3 "std::fs en dominio y aplicación" "$(count '(^|[^A-Za-z_])fs::' "$work/inner")" 0
row C3 "SystemTime en dominio y aplicación" "$(count 'SystemTime' "$work/inner")" 0
row C3 "thread_local! en dominio y aplicación" "$(count 'thread_local!' "$work/inner")" 0
row C3 "Instant::now fuera de metrics.rs" "$(count 'Instant::now' "$work/inner_no_metrics")" 0

# --- C4: tamaño de archivos y funciones -------------------------------------
: >"$work/long_files"
while IFS= read -r file; do
  lines=$(wc -l <"$file" | tr -d ' ')
  [ "$lines" -gt "$max_file_lines" ] && printf '%s (%s)\n' "$file" "$lines" >>"$work/long_files"
done <"$work/production"
row C4 "Archivos de producción de más de $max_file_lines líneas" "$(wc -l <"$work/long_files" | tr -d ' ')" 0
detail <"$work/long_files"

# Un único pase de Clippy con los mismos argumentos que el control.
sh scripts/clippy.sh --message-format=json >"$work/clippy.json" 2>/dev/null || true
node - "$work/clippy.json" >"$work/lints" <<'EOF'
const { readFileSync } = require("node:fs");
const counts = new Map();
const seen = new Set();
const isTest = (file) =>
  /(^|\/)tests\//.test(file) || /\/(tests|testing)\.rs$/.test(file) || file.includes("test_support");
for (const line of readFileSync(process.argv[2], "utf8").split("\n")) {
  if (!line.startsWith("{")) continue;
  const entry = JSON.parse(line);
  if (entry.reason !== "compiler-message") continue;
  const code = entry.message.code?.code;
  const span = entry.message.spans.find((s) => s.is_primary);
  if (!code || !span) continue;
  const key = `${code} ${span.file_name}:${span.line_start}:${span.column_start}`;
  if (seen.has(key)) continue;
  seen.add(key);
  const name = `${code} ${isTest(span.file_name) ? "pruebas" : "produccion"}`;
  counts.set(name, (counts.get(name) ?? 0) + 1);
}
for (const [name, value] of counts) console.log(`${name} ${value}`);
EOF
lint() {
  awk -v lint="$1" -v where="$2" '$1 == lint && $2 == where { n = $3 } END { print n + 0 }' "$work/lints"
}
row C4 "Funciones de más de 60 líneas (producción)" "$(lint clippy::too_many_lines produccion)" 0
row C4 "Funciones de más de 60 líneas (pruebas)" "$(lint clippy::too_many_lines pruebas)" 0

# --- C5: pruebas fuera de producción ----------------------------------------
row C5 "Módulos de prueba en línea (mod tests {)" "$(count '^[[:space:]]*(pub(\([a-z]+\))? )?mod tests? \{' "$work/production")" 0
row C5 "#[test] en archivos de producción" "$(count '#\[test\]' "$work/production")" 0
# Un `cfg(test)` de producción solo puede anunciar `mod tests;` o el soporte.
: >"$work/cfg_test"
while IFS= read -r file; do
  awk -v file="$file" '
    pending && !/^[[:space:]]*(pub(\([a-z]+\))? )?mod [a-z_]+;/ { print file ":" line }
    { pending = 0 }
    /#\[cfg\((all\()?test/ { pending = 1; line = NR }
  ' "$file" >>"$work/cfg_test"
done <"$work/production"
row C5 "cfg(test) de producción que no declara un módulo" "$(wc -l <"$work/cfg_test" | tr -d ' ')" 0
detail <"$work/cfg_test"

# --- C6: lints ---------------------------------------------------------------
for name in unwrap_used expect_used panic todo dbg_macro print_stdout \
  cast_possible_truncation cast_sign_loss too_many_arguments cognitive_complexity \
  wildcard_imports; do
  total=$(($(lint "clippy::$name" produccion) + $(lint "clippy::$name" pruebas)))
  row C6 "clippy::$name" "$total" 0
done
row C6 "Lints del área de trabajo que no están en deny" "$(grep -c '= "warn"' Cargo.toml || true)" 0
row C6 "Lints aún tolerados por scripts/clippy.sh" "$(grep -c -E '^(clippy::[a-z_]+|[a-z]+_[a-z_]+)$' scripts/clippy.sh || true)" 0
row C6 "unsafe en dominio y aplicación" "$(count '(^|[^A-Za-z_])unsafe[[:space:]]' "$work/inner")" 0
: >"$work/forbid"
for crate in protocol app desktop; do
  [ -f "crates/$crate/src/lib.rs" ] &&
    grep -q '#!\[forbid(unsafe_code)\]' "crates/$crate/src/lib.rs" && continue
  printf 'crates/%s\n' "$crate" >>"$work/forbid"
done
row C6 "Crates sin #![forbid(unsafe_code)] (protocol, app, desktop)" "$(wc -l <"$work/forbid" | tr -d ' ')" 0
row C6 "#[allow(…)] en el código" "$(count '#!?\[allow\(' "$work/production")" 0
row C6 "#[expect(…)] en el código (máximo $max_expects)" "$(count '#!?\[expect\(' "$work/production")" "$max_expects"

# --- C7: límites y operaciones definidos una vez -----------------------------
grep -v '/limits\.rs$' "$work/production" >"$work/no_limits" || true
row C7 "Límites numéricos sin nombre fuera de limits.rs" "$(matches '(^|[^0-9A-Za-z_.])(8192|4096|1366|[0-9]+ \* 1024)([^0-9]|$)' "$work/no_limits" | grep -c -v -E 'const [A-Z_]+:' || true)" 0
operation=1
matches 'enum Operation' "$work/production" | grep -q . && operation=0
row C7 "Operation sin definir como enum" "$operation" 0

# --- C8: errores tipados -----------------------------------------------------
row C8 "Result<_, ()>" "$(count "(^|[^A-Za-z])Result<[^;{]*, \\(\\)>([^>]|\$)" "$work/production")" 0
row C8 "Errores tupla" "$(count 'Result<[^;{()]*, \([^)]+\)>' "$work/production")" 0

# --- C9: superficie pública mínima -------------------------------------------
: >"$work/tauri"
[ -d src-tauri/src ] && find src-tauri/src -name '*.rs' >"$work/tauri"
row C9 "Usos en src-tauri de crates que no son desktop" "$(count 'sealedlines_(protocol|app|store)' "$work/tauri")" 0
row C9 "unreachable_pub" "$(($(lint unreachable_pub produccion) + $(lint unreachable_pub pruebas)))" 0

# --- C10: comportamiento intacto ---------------------------------------------
tests=$(cargo test --workspace --locked -- --list 2>/dev/null | grep -c ': test$' || true)
floor C10 "Pruebas listadas (línea base $baseline_tests)" "$tests" "$baseline_tests"
if git rev-parse --quiet --verify "$baseline_commit^{commit}" >/dev/null 2>&1; then
  changed=$(git diff --name-only "$baseline_commit" -- examples schemas | wc -l | tr -d ' ')
  row C10 "Archivos cambiados en examples/ y schemas/" "$changed" 0
else
  printf '%-4s %-58s %8s  %s\n' C10 "Archivos cambiados en examples/ y schemas/" "-" \
    "sin comprobar (falta $baseline_commit)"
fi
golden=1
[ -f crates/protocol/tests/ipc_golden.rs ] || [ -f crates/desktop/tests/ipc_golden.rs ] && golden=0
row C10 "Falta la prueba dorada del JSON de Action y View" "$golden" 0

printf '\nMedidas que incumplen: %s\n' "$failures"
if [ "$enforce" -eq 1 ] && [ "$failures" -gt 0 ]; then
  exit 1
fi
