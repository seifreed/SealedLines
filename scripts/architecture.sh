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
# Dominio, aplicación y presentación: las capas que no pueden tocar el
# sistema. Solo `store` (adaptadores) y `src-tauri` (composición) lo hacen.
inner_sources=$(existing crates/protocol/src crates/app/src crates/desktop/src)
# shellcheck disable=SC2086
production $all_sources >"$work/production"
# shellcheck disable=SC2086
production $inner_sources >"$work/inner"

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
// `sealedlines` (src-tauri) es la raíz de composición: nombra la presentación,
// los adaptadores que le inyecta y el diagnóstico; nunca el dominio ni la
// aplicación directamente.
const allowed = {
  "sealedlines-protocol": [],
  "sealedlines-diagnostics": [],
  "sealedlines-app": ["sealedlines-protocol"],
  "sealedlines-store": ["sealedlines-app", "sealedlines-protocol"],
  "sealedlines-desktop": ["sealedlines-app", "sealedlines-protocol"],
  sealedlines: ["sealedlines-desktop", "sealedlines-store", "sealedlines-diagnostics"],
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
  // El soporte de pruebas (`testing`) solo se activa desde dev-dependencies.
  for (const d of p.dependencies) {
    if (d.kind !== "dev" && names.has(d.name) && d.features.includes("testing")) {
      console.log(`C5T ${p.name} -> ${d.name} activa testing fuera de dev-dependencies`);
    }
  }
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

# Regla de dependencias entre las capas, por los crates que nombra cada
# archivo de producción (`sealedlines_<capa>`). Repite en el código fuente lo
# que `cargo metadata` comprueba en los manifiestos.
node - "$work/production" >"$work/layers" <<'EOF'
const { readFileSync } = require("node:fs");
const files = readFileSync(process.argv[2], "utf8").split("\n").filter(Boolean);
// Capas que cada una no puede nombrar.
const forbidden = {
  protocol: ["app", "store", "desktop", "diagnostics"],
  app: ["store", "desktop", "diagnostics"],
  store: ["desktop", "diagnostics"],
  desktop: ["store", "diagnostics"],
  tauri: ["protocol", "app"],
};
const layerOf = (file) => {
  if (file.startsWith("src-tauri/src/")) return "tauri";
  const match = file.match(/^crates\/(protocol|app|store|desktop)\/src\//);
  return match ? match[1] : null;
};
// Crates del proyecto que nombra el código, sin contar los comentarios.
const named = (source) => {
  const code = source.replace(/\/\/.*$/gm, "");
  return new Set([...code.matchAll(/\bsealedlines_([a-z]+)/g)].map((match) => match[1]));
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
row C3 "std::fs en dominio, aplicación y presentación" "$(count '(^|[^A-Za-z_])fs::' "$work/inner")" 0
row C3 "SystemTime en dominio, aplicación y presentación" "$(count 'SystemTime' "$work/inner")" 0
row C3 "thread_local! en dominio, aplicación y presentación" "$(count 'thread_local!' "$work/inner")" 0
row C3 "Instant::now fuera de metrics.rs" "$(count 'Instant::now' "$work/inner_no_metrics")" 0

# --- C4: tamaño de archivos y funciones -------------------------------------
: >"$work/long_files"
while IFS= read -r file; do
  lines=$(wc -l <"$file" | tr -d ' ')
  [ "$lines" -gt "$max_file_lines" ] && printf '%s (%s)\n' "$file" "$lines" >>"$work/long_files"
done <"$work/production"
row C4 "Archivos de producción de más de $max_file_lines líneas" "$(wc -l <"$work/long_files" | tr -d ' ')" 0
detail <"$work/long_files"

# Un único pase de Clippy con los mismos argumentos que el control. Con los
# lints en `deny` un incumplimiento detiene la compilación del crate, así que
# `--keep-going` deja ver también los de los crates que no dependen de él.
clippy_failed=0
cargo clippy --workspace --all-targets --locked --keep-going --message-format=json \
  -- -D warnings >"$work/clippy.json" 2>/dev/null || clippy_failed=1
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
# El soporte de pruebas compartido solo existe con la característica `testing`
# (o con `cfg(test)`), y esa característica solo se activa desde
# dev-dependencies: no se compila en producción.
: >"$work/ungated"
while IFS= read -r file; do
  awk -v file="$file" '
    /^[[:space:]]*(pub(\([a-z]+\))? )?mod (test_support|testing);/ && !gated { print file ":" NR }
    { gated = 0 }
    /#\[cfg\((test|feature = "testing")\)\]/ { gated = 1 }
  ' "$file" >>"$work/ungated"
done <"$work/production"
row C5 "Soporte de pruebas sin cfg(test) ni característica testing" "$(wc -l <"$work/ungated" | tr -d ' ')" 0
detail <"$work/ungated"
row C5 "Característica testing activada fuera de dev-dependencies" "$(dependency_rows C5T | wc -l | tr -d ' ')" 0
dependency_rows C5T | detail

# --- C6: lints ---------------------------------------------------------------
for name in unwrap_used expect_used panic todo dbg_macro print_stdout \
  cast_possible_truncation cast_sign_loss too_many_arguments cognitive_complexity \
  wildcard_imports undocumented_unsafe_blocks; do
  total=$(($(lint "clippy::$name" produccion) + $(lint "clippy::$name" pruebas)))
  row C6 "clippy::$name" "$total" 0
done
row C6 "El Clippy literal del control falla (-D warnings)" "$clippy_failed" 0
# Cada lint del criterio debe constar en `deny` en `[workspace.lints]`, y cada
# crate debe heredarlos.
: >"$work/not_denied"
for name in unreachable_pub unwrap_used expect_used panic todo dbg_macro print_stdout \
  cast_possible_truncation cast_sign_loss too_many_lines too_many_arguments \
  cognitive_complexity wildcard_imports undocumented_unsafe_blocks; do
  grep -q "^$name = \"deny\"\$" Cargo.toml || printf '%s\n' "$name" >>"$work/not_denied"
done
row C6 "Lints del criterio que no están en deny" "$(wc -l <"$work/not_denied" | tr -d ' ')" 0
detail <"$work/not_denied"
: >"$work/not_inherited"
for manifest in crates/*/Cargo.toml src-tauri/Cargo.toml; do
  awk '
    /^\[lints\]$/ { lints = 1; next }
    /^\[/ { lints = 0 }
    lints && /^workspace = true$/ { found = 1 }
    END { exit !found }
  ' "$manifest" || printf '%s\n' "$manifest" >>"$work/not_inherited"
done
row C6 "Crates que no heredan los lints del área de trabajo" "$(wc -l <"$work/not_inherited" | tr -d ' ')" 0
detail <"$work/not_inherited"
# El control es el comando literal: ningún script ni flujo rebaja un lint.
grep -n -E -e '--force-warn|--cap-lints|-A ?clippy::|-W ?clippy::' \
  scripts/*.sh .github/workflows/*.yml 2>/dev/null |
  grep -v '^scripts/architecture.sh:' >"$work/relaxed" || true
row C6 "Lints rebajados en scripts o flujos" "$(wc -l <"$work/relaxed" | tr -d ' ')" 0
detail <"$work/relaxed"
row C6 "unsafe en dominio, aplicación y presentación" "$(count '(^|[^A-Za-z_])unsafe[[:space:]]' "$work/inner")" 0
: >"$work/forbid"
for crate in protocol app desktop; do
  [ -f "crates/$crate/src/lib.rs" ] &&
    grep -q '#!\[forbid(unsafe_code)\]' "crates/$crate/src/lib.rs" && continue
  printf 'crates/%s\n' "$crate" >>"$work/forbid"
done
row C6 "Crates sin #![forbid(unsafe_code)] (protocol, app, desktop)" "$(wc -l <"$work/forbid" | tr -d ' ')" 0
row C6 "#[allow(…)] en el código" "$(count '#!?\[(cfg_attr\(.*)?allow\(' "$work/production")" 0
row C6 "#[expect(…)] en el código (máximo $max_expects)" "$(count '#!?\[(cfg_attr\(.*)?expect\(' "$work/production")" "$max_expects"
# Los `expect` admitidos llevan su razón y solo cubren `clippy::expect_used`.
: >"$work/expects"
while IFS= read -r file; do
  awk -v file="$file" '
    function close_attribute() {
      if (!lint || !reason) print file ":" line
      open = 0
    }
    open { if (/clippy::expect_used/) lint = 1; if (/reason = "/) reason = 1; if (/\)\]/) close_attribute() }
    /#!?\[expect\(/ {
      open = 1; line = NR; lint = /clippy::expect_used/; reason = /reason = "/
      if (/\)\]/) close_attribute()
    }
  ' "$file" >>"$work/expects"
done <"$work/production"
row C6 "#[expect(…)] sin razón o de otro lint" "$(wc -l <"$work/expects" | tr -d ' ')" 0
detail <"$work/expects"
# Fuera de los crates con `forbid`, cada bloque `unsafe` lleva su `// SAFETY:`
# (lo exige `clippy::undocumented_unsafe_blocks`). Aquí se fija además dónde
# puede haberlos, para que uno nuevo en otro archivo no pase inadvertido.
matches '(^|[^A-Za-z_])unsafe[[:space:]]*(\{|fn|impl|extern)' "$work/production" |
  cut -d: -f1 | sort -u |
  grep -v -E '^crates/store/src/(files\.rs|vault/open\.rs|privacy/windows\.rs)$' >"$work/unsafe_files" || true
row C6 "Archivos con unsafe fuera de los tres adaptadores admitidos" "$(wc -l <"$work/unsafe_files" | tr -d ' ')" 0
detail <"$work/unsafe_files"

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
# `src-tauri` es la raíz de composición: nombra la presentación y, en un único
# archivo, los tres adaptadores de `sealedlines_store` que le inyecta. Nunca
# el dominio ni la aplicación, ni el almacén por dentro.
row C9 "Usos en src-tauri del dominio o la aplicación" "$(count 'sealedlines_(protocol|app)' "$work/tauri")" 0
node - "$work/tauri" >"$work/composition" <<'EOF'
const { readFileSync } = require("node:fs");
const adapters = new Set(["DiskFiles", "SystemClock", "VaultGate"]);
const files = readFileSync(process.argv[2], "utf8").split("\n").filter(Boolean).sort();
const roots = [];
for (const file of files) {
  const code = readFileSync(file, "utf8").replace(/\/\/.*$/gm, "");
  const uses = [...code.matchAll(/\bsealedlines_store\b(::\{[^}]*\}|(?:::[A-Za-z_]+)*)/g)];
  if (uses.length === 0) continue;
  roots.push(file);
  for (const use of uses) {
    const names = use[1].match(/[A-Za-z_]+/g) ?? [];
    if (names.length === 0 || names.some((name) => !adapters.has(name))) {
      console.log(`C9A ${file}: ${use[0].replace(/\s+/g, " ")}`);
    }
  }
}
for (const file of roots.slice(1)) console.log(`C9R ${file}`);
EOF
composition_rows() {
  grep "^$1 " "$work/composition" | cut -d' ' -f2- || true
}
row C9 "Usos en src-tauri de sealedlines_store que no son adaptadores" "$(composition_rows C9A | wc -l | tr -d ' ')" 0
composition_rows C9A | detail
row C9 "Archivos de src-tauri que componen adaptadores, además del primero" "$(composition_rows C9R | wc -l | tr -d ' ')" 0
composition_rows C9R | detail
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
[ -f crates/desktop/tests/ipc_golden.rs ] && golden=0
row C10 "Falta la prueba dorada del JSON de Action y View" "$golden" 0

printf '\nMedidas que incumplen: %s\n' "$failures"
if [ "$enforce" -eq 1 ] && [ "$failures" -gt 0 ]; then
  exit 1
fi
