# 0028 · La medida de arquitectura, en módulos con pruebas

Fecha: 23 de diciembre de 2026

Los puntos 1, 3, 5 y 6 (las medidas que leían código Rust y la salida de `cargo test`) quedan sustituidos por la [decisión 0031](0031-medida-por-hechos-estructurales.md). El manifiesto de contratos, el control único y la fuente única de versiones siguen vigentes.

## Contexto

La auditoría de los scripts (hallazgos 16 a 21) encontró que el control que vigila la arquitectura no cumplía lo que exige al resto del repositorio:

- `scripts/architecture.sh` eran 618 líneas de shell con ocho programas JavaScript en heredocs. Ninguno pasaba por ESLint, por tipos, por Prettier ni por una prueba, y juntos esquivaban los límites de tamaño de `scripts/`.
- El control de que `examples/` y `schemas/` no cambian comparaba con un commit (`f002db2`) que no existe en el clon superficial de `actions/checkout`. En CI la medida imprimía «sin comprobar» y no contaba como fallo: no se aplicaba donde importa.
- Varias medidas estaban ajustadas a una cifra: una línea base de 180 pruebas, un máximo de dos `#[expect]`, los números `8192|4096|1366` y frases que debían aparecer «exactamente una vez» (`caracteres a`, `from_secs(120)`, `u16::try_from(number)`).
- Varias medidas se cumplían en vacío: si una lista de archivos salía vacía, cero incumplimientos. El script calculaba los archivos que ningún módulo declara y no los usaba.
- En Windows contó tres archivos como incumplimiento por las barras invertidas (ejecución 51410663936).
- Había dos «check» distintos, versiones de herramientas repetidas en varios archivos y un trabajo de Android que no bloqueaba nada.

## Decisión

1. **La medida es código del repositorio.** `scripts/architecture.mjs` lee las entradas y `scripts/architecture/` las mide, con un módulo por familia: `modules` (árbol de módulos y capas), `dependencies` (C1, C2 y C5 según `cargo metadata`), `layers` (C2 en el código), `system` (C3), `testcode` (C4 y C5), `clippy` y `lints` (C4, C6 y C9), `definitions` (C7 y C8), `surface` (C9), `behaviour` y `contracts` (C10). Cada medida es una función pura que recibe el árbol de archivos (`Map` de ruta POSIX a texto) y devuelve incumplimientos. Solo `disk.mjs` toca el disco o lanza procesos. `scripts/architecture.sh` quedó como envoltorio de una línea para conservar la orden; se retiró en la auditoría 5 porque duplicaba `npm run architecture`, y la orden es `npm run architecture -- --enforce`.
2. **Mismo control que el resto de `scripts/`**: `checkJs` estricto, ESLint con sus límites, Prettier y `node --test`. Las pruebas parten de un árbol sintético mínimo que cumple todo (`fixture.mjs`), le introducen una infracción cada vez y exigen que incumpla esa medida y ninguna otra.
3. **Rutas POSIX internas.** Las rutas del árbol se normalizan al leerlas; las de Clippy (`file_name`) y las del registro de `cargo test` (`tests\x.rs`, `…\sealedlines_app-….exe`) al interpretarlas. Hay pruebas con la forma de Windows.
4. **Contratos congelados por manifiesto.** `scripts/architecture/contracts.sha256` lista el SHA-256 de cada archivo de `examples/` y `schemas/` en el formato de `sha256sum`. Se generó una vez desde el estado actual, que es el congelado (sin diferencias con `f002db2`). `npm run contracts` y la medida C10 fallan si algo difiere, falta o sobra, o si el manifiesto está vacío. `npm run contracts -- --add` añade solo archivos nuevos; cambiar o retirar una línea se hace a mano y con decisión.
5. **Invariantes en lugar de cifras.**

   | Antes | Ahora |
   | --- | --- |
   | Pruebas que pasan ≥ 180 | Cada objetivo que cargo anuncia termina en verde y ejecuta alguna prueba; cada crate que declara módulos de prueba y cada archivo de `tests/` consta en verde. El total se informa, no se compara |
   | Como mucho dos `#[expect]` | Cada `#[expect]` cubre solo `clippy::expect_used` y lleva razón, sin tope |
   | `8192\|4096\|1366` fuera de `limits.rs` | Un tamaño escrito como cuenta (`n * 1024`) solo en una constante con nombre |
   | Siete frases «una sola vez» | Cada tipo JOSE del formato (`"sealedlines…+…"`) aparece una vez, y debe aparecer alguno |
   | `enum Operation` existe; `operation: &str` | Retiradas: eran comprobaciones de la refactorización ya terminada |
   | `pub mod` del almacén − 1 ≤ 0 | Todo `pub mod` del almacén lleva puerta de pruebas |
   | Un `entropy.rs` en el dominio | Cada exención (`metrics.rs`, `entropy.rs`, `ids.rs` y los tres archivos con `unsafe`) corresponde a un único archivo que la sigue necesitando |
   | Quince filas, una por lint de Clippy | Una fila con los diagnósticos de los lints del criterio, que nombra lint y lugar |
   | Lints en `deny` en cualquier sitio de `Cargo.toml` | En su tabla `[workspace.lints.*]`, y los umbrales de `clippy.toml` tal como los fija el criterio |

6. **Nada se cumple en vacío.** Incumplen: una capa sin archivos de producción, un archivo Rust que ningún módulo declara, un crate sin regla de dependencias o una regla sin crate, un `Cargo.toml` de crate que no se ha leído, un pase de Clippy que no cierra la compilación, un registro de pruebas sin objetivos o que no se puede leer, y una dorada sin acciones o pantallas legibles. Pedir a una medida un archivo que no está en el árbol es un error, no un archivo vacío.
7. **Un solo «check».** `sh scripts/check.sh` es la única definición; `npm run check` lo invoca. `scripts/functional.sh` ejecuta todas las pruebas de scripts por patrón (`npm run test:scripts`) en lugar de una lista escrita a mano, y `scripts/linux-container.sh` ejecuta `functional.sh` en lugar de repetir sus pasos.
8. **Una fuente por versión.** `sh scripts/version.sh <herramienta>` lee Rust de `rust-toolchain.toml`, Node de `.node-version`, npm, cargo-audit, cargo-machete y sbom-tools de `scripts/tools.properties`, y las de Android de `mobile/android/gradle.properties`, que también lee `app/build.gradle`. Los flujos, el contenedor, `android.sh` y `sbom.sh` dejan de repetirlas.
9. **El trabajo de Android bloquea.** Pasa a `.github/workflows/android.yml` (flujo reutilizable), sin `continue-on-error`. Lo llaman `check.yml` y `release.yml`, y la publicación depende de él. La APK de depuración no se adjunta a la release.

## Alternativas

- **Dejar el shell y añadirle pruebas**: descartado. Los heredocs seguirían sin tipos ni análisis, y `grep`, `awk` y `xargs` son la causa del fallo de Windows.
- **`fetch-depth: 0` para conservar la comparación con el commit base**: descartado. Depende de que el commit siga existiendo (la rama se ha reescrito antes) y no sirve en un archivo de fuentes sin Git, como el del contenedor Linux.
- **Quitar el pase de Clippy de la medida**, porque el control ya ejecuta el comando literal: no se ha hecho. La medida separa producción de pruebas con el árbol de módulos y debe poder ejecutarse sola; el segundo pase reutiliza la compilación.
- **Una biblioteca de TOML** para leer `Cargo.toml`: descartado. Basta leer una tabla línea a línea y no se añade una dependencia.

## Consecuencias

- La salida conserva las columnas (criterio, medida, valor y estado) y la línea final «Medidas que incumplen: N». Cambian algunos nombres de fila según la tabla anterior, las filas van agrupadas por criterio y se añaden dos líneas informativas (archivos de producción medidos y pruebas en verde).
- Un archivo ajeno dentro de `examples/` o `schemas/` (por ejemplo un `.DS_Store`) hace fallar el control: sobra.
- Añadir un crate al área de trabajo exige darle su regla de dependencias en `dependencies.mjs`.
- El contenedor Linux ejecuta más comprobaciones que antes (formato, ESLint, Verify, scripts, contratos y medida de arquitectura) e instala Git para las pruebas de empaquetado.

## Pruebas

- `npm run test:scripts`: pruebas de la medida sobre árboles sintéticos, además de las que ya existían.
- `sh scripts/check.sh` en macOS ARM64.
- `sh scripts/android.sh --lint` en macOS ARM64 con las versiones leídas de `gradle.properties`.
- `actionlint .github/workflows/*.yml` y `shellcheck scripts/*.sh`.
- Sin ejecutar: los flujos de GitHub (incluido el de Android como bloqueante) y la medida en un ejecutor Windows.
