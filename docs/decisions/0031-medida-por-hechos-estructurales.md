# 0031 · La arquitectura se mide con hechos estructurales; lo demás lo garantiza el compilador

Fecha: 24 de diciembre de 2026

## Contexto

La cuarta auditoría puntuó los guiones y flujos con un 6,5 (hallazgos 16 a 21):

- La release no pasaba el control: `publish` dependía de los instaladores, de la página y de Android, pero no de `scripts/check.sh`. Una etiqueta sobre un commit en rojo habría publicado. La página de Verify se construía sin `npm --prefix verify ci`, con otro árbol de dependencias que el control.
- La medida de arquitectura de la [decisión 0028](0028-medida-de-arquitectura-en-modulos.md) eran unas 3.500 líneas de expresiones regulares sobre código Rust y sobre la salida para personas de `cargo test`. Prohibía nombres concretos (`confirmed`, `request_bytes`), que se esquivan renombrando; contaba menciones por nombre con excepciones escritas a mano; repetía lo que Clippy ya comprueba y vigilaba que la configuración dijera lo que dice.
- `cargo install` sin `--locked`, el paso de Perl copiado tres veces, las `build-tools` de Android sin fijar, `verify-html.mjs` aceptando opciones mal escritas, las pruebas en dispositivo sin compilar, el contraste con autopruebas dentro de `main` y sin medir la página de Verify, y `npm outdated` poniendo en rojo cualquier cambio por una publicación ajena.

## Decisión

### 1. Qué mide `scripts/architecture.sh`

Una medida solo se queda si se apoya en un hecho que no depende de cómo se llamen las cosas en el código. Quedan tres fuentes: lo que cada crate declara (`cargo metadata --no-deps --locked`), los archivos de `tests/` y el manifiesto de huellas.

| Criterio | Medida | Hecho en el que se apoya | Por qué no se esquiva |
| --- | --- | --- | --- |
| C1 | Dependencias del dominio distintas de su lista | Dependencias que `sealedlines-protocol` declara fuera de las de desarrollo | Un crate solo puede nombrar en su código los crates que declara: lo impone el compilador. La lista es exacta (una dependencia de más o una entrada de menos incumplen), así que añadir cualquier crate al dominio, se llame como se llame, exige cambiar `scripts/architecture/dependencies.mjs` |
| C1 | Dependencias de la aplicación distintas de su lista | Lo mismo para `sealedlines-app`: el dominio, `tracing` y `zeroize` | Igual. La aplicación no declara azar (`rand`, `uuid`) ni `serde_json`, así que no puede generar identificadores ni leer el formato a mano |
| C2 | Dependencias de las demás capas distintas de su lista | Lo mismo para `sealedlines-desktop`, `sealedlines-store` y `sealedlines-mobile` | Igual. La presentación no declara `serde_json` ni el almacén; el puente JNI solo declara el dominio |
| C2 | Dependencias entre crates del proyecto fuera de la tabla | Flechas entre crates del área de trabajo | El compilador no deja usar un crate no declarado, y cargo rechaza los ciclos |
| C2 | Crates y reglas que no se corresponden | Miembros del área de trabajo frente a la tabla | Un crate nuevo sin regla incumple: no hay crate sin vigilar |
| C2 | Dependencias que no son de crates.io ni del área de trabajo | Campo `source` de cada dependencia, también las de desarrollo y compilación | El nombre de una lista designa siempre el paquete de crates.io, no una copia local o de un repositorio con ese nombre. `cargo metadata` da el nombre real aunque el manifiesto lo renombre |
| C5 | `testing` activada fuera de dev-dependencies | Características que pide cada dependencia que entra en el binario | El soporte de pruebas vive tras esa característica: sin activarla, el compilador no lo incluye |
| C5 | `testing` activada por omisión | Características `default` de cada crate | Igual |
| C10 | Objetivos con las pruebas desactivadas | Campo `test` de cada biblioteca, binario y prueba de integración | `test = false` es la única forma de que `cargo test` deje de compilar un objetivo |
| C10 | Archivos de `tests/` que `cargo test` no ejecuta | `tests/*.rs` de cada crate frente a sus objetivos de prueba | Con `autotests = false` o una lista `[[test]]` incompleta, un archivo existiría sin ejecutarse |
| C10 | Archivos de `examples/` y `schemas/` distintos del manifiesto | SHA-256 de cada archivo frente a `scripts/architecture/contracts.sha256` | Cualquier byte distinto, archivo ausente o archivo de más incumple; no depende del historial de Git |

Los crates del borde (`sealedlines`, la raíz de composición, y `sealedlines-diagnostics`) tienen regla de flechas pero no lista de dependencias externas: hablan con el sistema por definición.

### 2. Qué deja de medirse y quién lo garantiza

| Medida retirada | Quién lo garantiza ahora |
| --- | --- |
| Importaciones entre capas (regex sobre `sealedlines_<crate>`) | El compilador, por las dependencias declaradas que mide C2 |
| Lectura manual del formato fuera del dominio (`serde_json::Value`, claves entre corchetes) | La aplicación, la presentación y los adaptadores no declaran `serde_json` (C1 y C2) |
| Azar en la aplicación | La aplicación no declara `rand`, `uuid` ni `getrandom` (C1) |
| Diagnósticos de los lints, `unreachable_pub`, funciones de más de 60 líneas, pase propio de Clippy | El comando literal del control, `cargo clippy --workspace --all-targets --locked -- -D warnings`, con los lints en `deny` de `[workspace.lints]` y los umbrales de `clippy.toml` |
| Lints en `deny`, umbrales de `clippy.toml`, crates que heredan los lints, lints rebajados en recetas | Nadie: era vigilar que la configuración diga lo que dice. Rebajar un lint es un cambio visible en `Cargo.toml`, `clippy.toml` o una receta, y se revisa como cualquier otro |
| `unsafe` en dominio, aplicación y presentación; `#![forbid(unsafe_code)]` presente | El compilador: `#![forbid(unsafe_code)]` en `protocol`, `app` y `desktop`. Los bloques del almacén llevan `// SAFETY:` por `clippy::undocumented_unsafe_blocks` |
| `Result<_, ()>` | `clippy::result_unit_err` con `-D warnings`, en las funciones públicas |
| Pruebas que fallan, objetivos sin resultado, crates sin pruebas en verde (lectura de la salida de `cargo test`) | El código de salida de `cargo test --workspace --locked` en `scripts/functional.sh`, y las dos medidas C10 de arriba |
| `std::fs`, `SystemTime`, `Instant::now`, `std::env`/`process`/`net`, `thread_local!` en las capas internas | Sin garantía automática (propuesta 1) |
| `#[allow]` y `#[expect]` sin razón | Sin garantía automática (propuesta 2) |
| Acciones y pantallas que la dorada del contrato IPC no cubre | Sin garantía automática (propuesta 3) |
| Reglas de negocio en el adaptador, llamadas a puertos desde la presentación, elementos `pub` que ninguna otra capa usa, módulos `pub` del almacén, usos de `sealedlines_store` en `src-tauri` | Sin garantía automática: eran listas de nombres. Quedan la visibilidad (`unreachable_pub`) y la revisión |
| Archivos de más de 400 líneas, tamaños fuera de una constante, tipos JOSE repetidos, módulos de prueba en línea, variantes de error con solo texto | Retiradas: umbrales y convenciones de estilo |

Lo que queda «sin garantía automática» se dice así en lugar de aparentar una cobertura que una regex no da.

### 3. Propuestas para el código Rust

No se aplican aquí porque cambian `crates/`; cada una sustituye una medida retirada por una garantía del compilador.

1. **Sistema en las capas internas.** Un `clippy.toml` propio en `crates/protocol`, `crates/app` y `crates/desktop` (Clippy lo busca desde el manifiesto del crate hacia arriba) con `disallowed-methods`, `disallowed-types` y `disallowed-macros` para `std::fs`, `std::env`, `std::process`, `std::net`, `std::time::SystemTime`, `std::time::Instant::now` y `thread_local!`, y `clippy::disallowed_methods`, `disallowed_types` y `disallowed_macros` en `deny`. Las exenciones (`metrics.rs`, `entropy.rs`, `ids.rs`) pasan a ser un `#[expect(…, reason = "…")]` en el propio archivo. Hay que repetir en esos `clippy.toml` los umbrales del de la raíz, porque no se combinan.
2. **Excepciones a los lints.** `clippy::allow_attributes` y `clippy::allow_attributes_without_reason` en `deny` en `[workspace.lints.clippy]`.
3. **Dorada del contrato IPC.** Una función de prueba con un `match` exhaustivo sobre `Action` y otro sobre `Screen` que devuelva el caso dorado de cada variante: una variante nueva sin caso no compila.
4. **`build-tools` de Android.** `buildToolsVersion = pinned('buildTools')` en `mobile/android/app/build.gradle`, para que el complemento construya con la misma versión que ya lee `scripts/android.sh`.

### 4. Las pruebas se juzgan por su código de salida

`scripts/functional.sh` ejecuta `cargo test --workspace --locked` y se detiene si falla. Desaparecen `ARCHITECTURE_TEST_LOG` y el archivo temporal con la salida. El formato de esa salida no es un contrato de cargo, y `--format json` sigue siendo inestable.

### 5. Versiones nuevas de npm

La regla del proyecto es «últimas versiones estables». `scripts/outdated.mjs` la separa en dos clases de control:

- **Lo que el repositorio controla**, exigido siempre: cada dependencia de `package.json`, `verify/package.json` y `lint/package.json` fija una versión exacta; las retenidas por la [decisión 0016](0016-lint-y-tipos-estrictos.md) fijan su línea con `~x.y.z` y tienen motivo; ninguna retención queda sin su dependencia; y la raíz y `verify/` declaran en la misma versión lo que comparten, porque la página de Verify se empaqueta desde la raíz con el código de `verify/`.
- **Lo que depende del registro** («hay una versión más nueva»): detiene `sh scripts/check.sh` por omisión, que es lo que pide la regla al cerrar un avance. Con `SEALEDLINES_OUTDATED=report` solo se anota.

`check.yml` usa `report` en cada cambio y en la release: una publicación ajena posterior al commit no pone en rojo un cambio que no la causa. El flujo programado `dependencies.yml` (lunes, y a mano) ejecuta `sh scripts/dependencies.sh` sin esa variable y falla si hay algo atrasado. Los avisos de seguridad (`cargo audit`, `npm audit`) detienen siempre, también en cada cambio y en la release: publicar con una vulnerabilidad conocida no es una molestia ajena.

Una consulta al registro que no llega a hacerse cuenta como atraso en el modo estricto y como aviso en `report`: no se da por al día lo que no se ha podido comprobar. Eso incluye la respuesta `{"error": …}` con la que npm contesta sin red: no es un paquete llamado `error`, y la orden lo dice con el código de npm en lugar de resumir «ninguna versión más nueva» (auditoría 5, H3).

### 6. La release ejecuta el control completo

- `check.yml` admite `workflow_call` y `release.yml` lo llama. `publish` depende de `check`, `build` y `verify-html`; si el control, Android (que va dentro de `check.yml`), un instalador o la página fallan, no se publica nada.
- Dos acciones compuestas locales sustituyen a los pasos repetidos. `.github/actions/node` instala Node, el npm fijado y los tres `npm ci`; `.github/actions/rust` instala el toolchain, el Perl de Windows, las bibliotecas de Tauri en Linux y las herramientas de cargo con `--locked`. Todos los trabajos que usan Node pasan por la primera: la página publicada se construye con las mismas dependencias fijadas que el control.
- `publish` exige que lo descargado sean solo archivos y tantos como se esperan (seis instaladores y la página), escribe `SHA256SUMS` sobre todos y lo comprueba antes de crear la release.
- Permisos: `contents: read` en todo, salvo `contents: write` en `publish`. Las acciones van fijadas por SHA. Una ejecución sobre una etiqueta no restaura la caché de npm.

### 7. Contraste

`scripts/accessibility.mjs` queda como entrada y la medida pasa a `scripts/accessibility/` (`css`, `contrast`, `pairs`, `surfaces`) con sus pruebas. Mide la aplicación de escritorio y la página de Verify, esta en sus temas claro y oscuro. Un selector que pinta texto y fondo se mide solo; el texto que hereda el fondo se mide sobre todos los contenedores de su superficie. Fallan un color que no entra en ningún par, una condición `@media` que cambia colores y no se mide, y una descripción que ya no corresponde a la hoja.

### 8. Resto

- `scripts/android.sh` lee las `build-tools` de `mobile/android/gradle.properties` (`sealedlines.buildTools`), compila las pruebas en dispositivo con `assembleDebugAndroidTest` y rechaza opciones desconocidas. Desde la auditoría 5 también las ejecuta: `sh scripts/android.sh --device` en local y el trabajo `device` de `android.yml`, con emulador, en cada cambio y en la release. El trabajo es bloqueante porque una prueba que no detiene no protege; se añadió sin haberlo visto pasar en GitHub, y si la emulación resulta inestable allí hay que arreglarla o decir por escrito por qué deja de bloquear, no silenciarla. Una prueba de cámara omitida cuenta como fallo: las pruebas la omiten si el dispositivo no tiene cámara.
- Todos los guiones rechazan los argumentos que no conocen (`scripts/lib/options.mjs`).
- `scripts/interop/factories.mjs` se reparte en `cargo`, `documents`, `format`, `sdjwt`, `issuer` y `reader`. Los guiones tienen un solo `isRecord`, en `scripts/lib/json.mjs`.

## Alternativas

- **Conservar las regex como «avisos»**: descartado. Una medida que se esquiva renombrando da una seguridad que no existe, y mantenerla costaba más que el código que vigilaba.
- **Listas de dependencias prohibidas** (`rusqlite`, `tokio`, `chrono`…), como hasta ahora: descartado. Se esquivan eligiendo otro crate que haga lo mismo. Una lista exacta de lo admitido no.
- **Leer `[workspace.lints]` y `[lints]` con una biblioteca de TOML**: descartado. Seguiría siendo comprobar que la configuración dice lo que dice, y añade una dependencia.
- **`npm outdated` solo en el flujo programado**: descartado. La regla del proyecto se aplica al cerrar cada avance, y ahí debe fallar.
- **Que la release reutilice los paquetes que construye `check.yml`**: descartado por ahora. `check.yml` empaqueta `app` en macOS y la release necesita `dmg`; se mantienen dos compilaciones.
- **`build-tools` más recientes (37.0.0)**: descartado. Se fija la 36.0.0, que es con la que el complemento de Android 9.5.3 construye la APK; así quien compila y quien inspecciona son la misma versión.

## Consecuencias

- La salida de la medida conserva las columnas y la línea «Medidas que incumplen: N». Tiene once filas en lugar de 59, y sus líneas informativas son los crates medidos y los contratos congelados.
- Añadir una dependencia a `protocol`, `app`, `desktop`, `store` o `mobile` exige añadirla a su lista en `scripts/architecture/dependencies.mjs`; quitarla, quitarla de la lista.
- `lint/outdated.mjs` desaparece; `npm run outdated` revisa los tres árboles.
- `artifacts/accessibility.json` lleva `surface` y `theme` en cada resultado.
- Una release tarda lo que tarde el control completo de los seis destinos.
- El trabajo `android` de `release.yml` desaparece: va dentro de `check`.

## Pruebas

- `npm run test:scripts`: la medida sobre un área de trabajo sintética (una infracción cada vez, y solo incumple su medida), rutas de `cargo metadata` con forma de Unix y de Windows, hojas de estilos sintéticas con temas, manifiestos de npm en un temporal.
- `sh scripts/check.sh` y `sh scripts/android.sh --lint` en macOS ARM64.
- `actionlint`, `shellcheck scripts/*.sh` y `zizmor .github`.
- Sin ejecutar: los flujos de GitHub (`check.yml` como flujo llamado, `release.yml`, `dependencies.yml`) y la medida en un ejecutor Windows.

## Revisión del 2026-12-24 (auditoría 6): informes de Android, análisis de las recetas y publicación

1. **El control de pruebas en dispositivo vacías u omitidas tiene pruebas.** Era `sed` y `awk` sobre el XML dentro de `scripts/android.sh`, el único control de ese tipo sin prueba, y dependía de que cada etiqueta estuviera en su línea. Pasa a `scripts/android/results.mjs` (lectura y decisión, sin disco) y `scripts/android-results.mjs` (la orden). Lee cada informe como XML: comentarios, CDATA y atributos con `>` o entidades no lo confunden, y un informe cortado o mal anidado detiene el control en lugar de contarse. Es más estricto que antes en tres puntos: cuenta las pruebas que pasaron y no el atributo `tests`, así que una ejecución con todo omitido ya no vale; exige que cada clase de cámara haya ejecutado al menos una prueba, no solo que no figure como omitida; y nombra las pruebas fallidas si las hubiera. No se añade una biblioteca de XML: los trabajos de Android no instalan dependencias de npm y el formato que escribe Gradle es pequeño. `--device` exige Node en la versión mayor de `.node-version`, porque con uno anterior el guion no se ejecutaría y el control pasaría vacío; el trabajo `device` instala el Node fijado.
2. **ShellCheck y actionlint, fijados.** `sh scripts/shellcheck.sh` analiza `scripts/*.sh` y se niega a hacerlo con una versión distinta de la fijada en `scripts/tools.properties`. El trabajo `recipes` de `check.yml` lo ejecuta junto a `actionlint`; las dos herramientas se descargan de su release y se comprueban contra una huella SHA-256 fijada (`.github/actions/recipe-tools`). Queda fuera de `scripts/check.sh` a propósito: ese guion se ejecuta en seis destinos, para varios de los cuales no hay binario publicado o fijado, y el análisis de un guion no depende de dónde se haga. El `shellcheck` que trae el ejecutor no se usa: su versión cambia con la imagen.
3. **`publish` comprueba dónde está la etiqueta y espera a una persona si se le pide.** Antes de publicar pregunta a GitHub si `main` contiene el commit etiquetado y termina con error si no. Se ejecuta en el entorno `release`; la aprobación manual se activa en los ajustes del repositorio (BUILD.md, «Releases»), que este cambio no toca. Sin revisores configurados el entorno no detiene nada.
4. **`scripts/package.mjs`** recibe sus argumentos en `main(args)`, como los demás guiones.

Alternativas: leer los informes con jsdom (descartado: obliga a `npm ci` en un trabajo que no usa npm para nada más); `shellcheck` dentro de `check.sh` cuando esté instalado (descartado: en los ejecutores Linux hay uno de otra versión y en Windows ninguno, así que el mismo guion analizaría cosas distintas según dónde corra); comprobar la rama con `git merge-base` (descartado: obliga a traer el repositorio al único trabajo con permiso de escritura).

Pruebas: `npm run test:scripts` (`scripts/android-results.test.mjs`); la orden nueva sobre un informe real de un emulador de Android 15 da los mismos totales que sus atributos (`tests`, `skipped`, `failures`); `sh scripts/shellcheck.sh` y `actionlint` en macOS ARM64 con las versiones fijadas. Sin ejecutar: `sh scripts/android.sh --device` completo, el trabajo `recipes` y `release.yml`.

## Revisión del 2026-12-24 (auditoría 7): Perl de Windows, huellas del contenedor y acciones compuestas

1. **El Perl con el que se compila OpenSSL en Windows deja de ser «el último».** `.github/actions/rust` instalaba Strawberry Perl con `choco install` sin versión cuando el ejecutor no lo traía. Ahora lo hace `scripts/windows-perl.sh` con `--version` y la versión de `scripts/tools.properties` (`strawberryperl=5.42.3.2`, la última aprobada en el registro de Chocolatey el 2026-12-24). Los dos ejecutores de Windows (`windows-latest` y `windows-11-arm`) traen hoy Strawberry Perl en su imagen: en la ejecución 51489550590 el paso no instaló nada en ninguno. En ese caso se usa el de la imagen, igual que su compilador, y el guion escribe en el registro del trabajo la ruta, la versión y el origen, con un aviso si no coincide con la fijada. La ruta que recibe `OPENSSL_SRC_PERL` es fija en los dos casos.
2. **El contenedor Linux no ejecuta nada sin huella.** `scripts/linux-container.sh` ejecutaba `curl | sh` de rustup y comprobaba Node contra un `SHASUMS256.txt` descargado del mismo origen. Ahora descarga `rustup-init` de una versión fijada y el archivo de Node, y comprueba cada uno contra la SHA-256 fijada en `scripts/tools.properties` antes de ejecutarlo o extraerlo. La clave de Node lleva la versión (`node-v<versión>-linux-<arquitectura>-sha256`): al cambiar `.node-version` sin añadir sus huellas, el contenedor se detiene antes de descargar.
3. **Los pasos `run` de las acciones compuestas se analizan.** actionlint solo lee los flujos, y `scripts/shellcheck.sh` solo miraba `scripts/*.sh`. Los bloques largos pasan a guiones (`windows-perl.sh`, `cargo-tools.sh`, `recipe-tools.sh`, `android-sdk.sh`), que ShellCheck ya analiza, y `scripts/shellcheck.sh` exige que cada `run` de `.github/actions/*/action.yml` sea una sola orden sin expresiones `${{ }}`, las reúne y las analiza como un guion de bash. Un `run` de varias líneas es un fallo, no una excepción.
4. **npm en Windows sin el aviso DEP0190.** `scripts/outdated.mjs` lanzaba `npm` con `shell: true` y los argumentos aparte; Node 26 lo avisa por stderr, y las dos pruebas que comparan la salida de la orden sin registro fallaban en los dos ejecutores de Windows (ejecución 51489550590). `npmCommand` (`scripts/lib/process.mjs`) entrega en Windows la orden entera en una cadena y rechaza cualquier argumento que necesitaría comillas.

Sin hacer: `npm run outdated` no vigila la versión de Strawberry Perl. Ese guion solo consulta el registro de npm; ninguna otra herramienta de `scripts/tools.properties` (cargo-audit, ShellCheck, actionlint) se vigila ahí, y añadir una consulta al registro de Chocolatey solo para esta sería un segundo mecanismo. La versión se revisa a mano como las demás del archivo.

Alternativas: forzar con Chocolatey la versión fijada aunque la imagen traiga otra (descartado: sustituye una herramienta de la imagen del ejecutor en cada trabajo de Windows y no se puede probar fuera de ellos); leer los `action.yml` con un analizador de YAML para extraer bloques de varias líneas (descartado: obliga a `npm ci` en el trabajo `recipes`, que no usa npm; una orden por línea se lee con `awk`); comprobar Node contra la firma GPG de `SHASUMS256.txt.asc` (descartado: añade un llavero que mantener; la huella fijada dice lo mismo con menos piezas).

Pruebas: `npm run test:scripts` (`scripts/lib.test.mjs`); `sh scripts/shellcheck.sh` y `actionlint` en macOS ARM64 con las versiones fijadas, y el primero rechaza una acción de prueba con un `run` de varias líneas, con `${{ }}` o con un aviso de ShellCheck; la descarga y comprobación de rustup-init y Node de `linux-container.sh` en un contenedor `ubuntu:26.04` ARM64. Sin ejecutar: los guiones nuevos en un ejecutor de GitHub (`windows-perl.sh` en Windows, `recipe-tools.sh` y `android-sdk.sh` en Linux x64), la rama de Chocolatey de `windows-perl.sh`, las huellas de x86_64 en un contenedor de esa arquitectura (se calcularon de los archivos descargados y coinciden con las publicadas) y `linux-container.sh` completo.

## Revisión del 2026-12-25 (auditoría 13): lo que la propuesta 1 dejó dicho y la medida no sostenía

La propuesta 1 del apartado 3 se aplicó con la [decisión 0032](0032-politica-de-sesion-puertos-por-modo-y-dominio-sin-sistema.md), pero no como estaba escrita, y la auditoría 13 (B8) encontró tres diferencias entre el texto y lo que Clippy comprueba en `crates/desktop`:

1. **`disallowed_types` se negaba sobre una lista vacía.** `crates/desktop/src/lib.rs` niega los tres lints, pero su `clippy.toml` no tenía `disallowed-types`: `File::options()` o `TcpStream::connect_timeout` habrían pasado. Ahora lleva la misma lista que `app` y `protocol` (`std::fs::File`, `OpenOptions`, `DirBuilder`, `std::net::TcpStream`, `TcpListener`, `UdpSocket`) y prohíbe además `std::thread::sleep`.
2. **La prueba de la configuración dejaba fuera a `desktop`.** `scripts/architecture/clippy-config.test.mjs` solo exigía a `protocol` y `app` las consultas al disco por `Path`, el tiempo transcurrido, la espera y los tipos, con el motivo de que el escritorio «adapta rutas y diálogos». El motivo era falso: lleva una ruta del diálogo a un puerto sin mirarla, y su `clippy.toml` ya prohibía todo eso desde la decisión 0037. Las tres capas pasan ahora por las mismas comprobaciones; a `desktop` no se le exime de nada del sistema.
3. **El `#[expect]` de `ids.rs` no existe, y no va a existir.** La propuesta daba por hecho que `uuid::Uuid::new_v4` estaría prohibido en `desktop` con una excepción escrita en `ids.rs`. No se hizo así: solo el dominio lo prohíbe. `desktop` genera con `uuid` el identificador de cada operación del diagnóstico y el de cada vista de consentimiento, que no deciden nada y que la [decisión 0033](0033-proteger-no-depende-de-leer.md) dejó fuera del puerto de azar a propósito (pasarlos por `Entropy` pondría un fallo posible delante de cualquier acción). Prohibirlo ahora solo para exceptuarlo en las dos funciones que lo usan sería añadir una exclusión para aparentar una medida.

Lo que sí se sostiene sobre el azar de `desktop`, y quién lo sostiene:

| Afirmación | Quién la sostiene |
| --- | --- |
| `desktop` no puede abrir otro azar que `uuid` | La lista exacta de dependencias (C2): no declara `rand` ni `getrandom` |
| `uuid` solo se llama desde `crates/desktop/src/ids.rs` | Nadie de forma automática: es una convención, y se revisa. Hoy se cumple (dos llamadas, las dos en ese archivo) |
| El dominio y la aplicación no generan identificadores | El dominio prohíbe `Uuid::new_v4` y `rand` en su `clippy.toml`; la aplicación no declara ninguno de los dos |

El comentario de `ids.rs`, que decía ser «el único azar del controlador» sin que nada lo impusiera, dice ahora estas dos cosas por separado.

Alternativa descartada: sacar los identificadores por el puerto `Entropy` de `Adapters` y retirar `uuid` de `desktop`. Haría falible `ids::ticket_id`, y con ella reponer una vista (`keep_reviewing`) y abrir la operación de cada acción, incluidas las que protegen; es lo que la 0033 retiró.

Pruebas: `npm run test:scripts` (las tres capas en `clippy-config.test.mjs`) y `cargo clippy -p sealedlines-desktop --lib --locked -- -D warnings`, que es donde la negación está activa.
