# Compilar y comprobar

Ejecuta los comandos desde la raíz de un clon del repositorio. Usa únicamente conversaciones ficticias durante esta evaluación. La aplicación instalada no requiere Rust, Node ni acceso a Internet.

## Entorno

- Rust **1.100.1**, fijado en `rust-toolchain.toml`, con rustfmt y Clippy.
- Node **26.15.1**, fijado en `.node-version`, y npm **11.21.3**, fijado en `scripts/tools.properties`.
- macOS: Xcode y sus herramientas de línea de comandos, compilador C, make y Perl.
- Windows: Visual Studio con herramientas C++ y SDK de Windows, Strawberry Perl (el perl de Git no basta para OpenSSL; indícalo con `OPENSSL_SRC_PERL` si no es el primero del PATH) y los [requisitos oficiales de Tauri](https://v2.tauri.app/start/prerequisites/).
- Ubuntu: `build-essential perl pkg-config libwebkit2gtk-4.1-dev libxdo-dev libssl-dev librsvg2-dev patchelf libdbus-1-dev libwayland-dev`.

Las dependencias se descargan durante desarrollo. `npm ci` no ejecuta scripts de terceros. Los dos archivos de bloqueo están versionados. El motor SQLCipher se compila desde fuentes con OpenSSL integrado; no se sustituye por SQLite sin cifrado.

```sh
npm install --global "npm@$(sh scripts/version.sh npm)"
npm ci
npm --prefix verify ci
npm --prefix lint ci
sh scripts/cargo-tools.sh "cargo-audit cargo-machete"
sh scripts/check.sh
```

`sh scripts/check.sh` es el control completo y su única definición: `npm run check` y los flujos de GitHub ejecutan ese mismo guion.

Cada versión de herramienta tiene una sola fuente, y las recetas la leen con `sh scripts/version.sh <herramienta>` en lugar de repetirla: Rust en `rust-toolchain.toml`, Node en `.node-version`, npm, cargo-audit, cargo-machete, sbom-tools, ShellCheck, actionlint, el Strawberry Perl que se instala en Windows si el ejecutor no lo trae y rustup-init en `scripts/tools.properties`, y las de Android (NDK, plataforma, API mínima y JDK) en `mobile/android/gradle.properties`. Para cambiar una versión se edita ese archivo y nada más.

Las herramientas de auditoría las instala `scripts/cargo-tools.sh`, en la versión fijada y con `--locked`: cada una se compila con las dependencias del `Cargo.lock` que publicó, no con la resolución del día. Las compilaciones y pruebas del **producto** también usan siempre `--locked`. Consulta el soporte con `eol-cli products release rust latest --json` y `eol-cli products release nodejs latest --json`; las versiones de EOL no sustituyen las pruebas de compatibilidad.

## Disco y memoria de las compilaciones

`scripts/file-limit.sh` pone un tope de tamaño por archivo (`ulimit -f`) al guion que lo incluye y a todo lo que ese guion lanza después: una prueba o una herramienta que escriba sin fin se detiene al alcanzarlo en vez de llenar el disco. Son 4194304 bloques de `ulimit -f`: 4 GiB donde el bloque es de 1024 bytes (bash y el `sh` de macOS) y 2 GiB donde es de 512 (dash, el `sh` de Ubuntu). El mayor producto de compilación no llega a 500 MiB. `SEALEDLINES_FILE_LIMIT_KB` cambia el tope, que solo se puede bajar respecto al que ya traiga el entorno; con `unlimited` el guion no pone ninguno.

Llevan el tope:

- `sh scripts/check.sh` y, cuando se lanzan solas, sus dos etapas (`functional.sh` y `dependencies.sh`).
- `sh scripts/android.sh`, `sh scripts/windows-lint.sh`, `sh scripts/cargo-tools.sh`, `sh scripts/sbom.sh`, `sh scripts/shellcheck.sh` y `sh scripts/ignored-test.sh`.
- `sh scripts/linux-container.sh`: en el equipo que lo lanza y, dentro del contenedor, desde que el usuario sin privilegios instala Rust hasta que deja la evidencia.
- Las recetas de npm que compilan o empaquetan: `npm run package`, `npm run rebuild`, `npm run interop` y `npm run tauri`, que `package.json` lanza con `sh scripts/limited.sh`. Ese guion lanza cualquier orden con el tope (`sh scripts/limited.sh cargo test …`); así va también el paso de `check.yml` que genera los vectores públicos.
- `sh scripts/ios.sh`, con un tope propio de 64 GiB: con 32 GiB o menos el sistema de compilación de Xcode se cae al empezar (medido con Xcode 27.3; compila con 48 y con 64), así que el de 4 GiB no sirve ahí y el guion se detiene si recibe uno menor de 48.

Quedan sin tope, a sabiendas:

- Todo en Windows: allí `ulimit -f` no existe; el guion lo dice y sigue.
- Los guiones que ni compilan ni prueban: `version.sh` (lee una versión), `disk-budget.sh` (mide con `du`) y `target-clean.sh` (borra); y los que preparan un ejecutor de GitHub de usar y tirar: `android-sdk.sh`, `recipe-tools.sh` y `windows-perl.sh`.
- La instalación de dependencias y herramientas en los flujos (`npm ci`, `rustup toolchain install`, `apt-get`) y la preparación del contenedor Linux como superusuario (paquetes del sistema, Node y el instalador de Rust, descargados con su huella comprobada).
- Tres pasos de `release.yml` que no compilan: `npm run versions`, `npm run build:verify-html` (escribe un solo archivo) y `npm run test:verify-html`. Dentro de `check.sh` sí lo llevan.
- Las demás recetas de npm cuando se lanzan sueltas (`npm test`, `npm run lint`, `npm run inventory`…, y las de `verify/` y `lint/`): ninguna compila con cargo ni empaqueta, y cada una consta con su motivo en `scripts/file-limit-coverage.test.mjs`. Tampoco lo lleva una orden `cargo` escrita a mano. Para lanzarlas con él: `sh scripts/limited.sh npm test`.

`scripts/file-limit-coverage.test.mjs` recorre los guiones de `scripts/`, los pasos `run` de los flujos y de las acciones compuestas y todas las recetas de los tres `package.json` (raíz, `verify/` y `lint/`). Falla si un guion o un paso que compila o prueba no lleva el tope; si un guion o una receta nuevos no constan ni entre los que lo llevan ni entre los que no, con su motivo; y si una receta que compila (nombra `cargo`, `tauri`, `gradle` o `xcodebuild`, o lanza un guion de Node que llama a cargo para algo más que `metadata`) queda sin él, conste donde conste. Lo que no ve: una orden lanzada desde dentro de un programa que la prueba no lee (una dependencia de npm, un `build.rs`).

`sh scripts/disk-budget.sh` mide la carpeta del proyecto con un solo recorrido (`du -k`) y la compara con su presupuesto. `sh scripts/functional.sh` (y con él `sh scripts/check.sh`) y `sh scripts/android.sh` lo llaman antes de compilar nada: si algo pasa de su tope, la etapa no empieza.

| Qué se mide | Tope | Al pasarlo |
| --- | ---: | --- |
| La carpeta del proyecto entera, con `target`, `node_modules` y los worktrees de `.claude/worktrees` | 80 GiB | Falla (1) y lista las carpetas de compilación con su tamaño y su orden de limpieza |
| Cada carpeta de compilación: `target`, `target/ios/DerivedData`, `node_modules`, `verify/node_modules`, `lint/node_modules`, `mobile/android/app/build`, `mobile/android/build` y `mobile/android/.gradle`, en la raíz y en cada worktree | 50 GiB | Falla (1) y dice cuál es, cuánto ocupa y qué orden la limpia |
| Cada `target` | 15 GiB | Avisa y sigue (0) |

Los tamaños son los de `du -sh`. El aviso está en 15 GiB porque una compilación limpia del espacio de trabajo ocupa unos 3 GiB y todos los destinos juntos (publicación, iOS, Android, Windows) no llegan a 8: el doble de eso ya es acumulación, y queda lejos del tope para limpiar sin prisa. Lanzado desde un worktree, el guion mide el proyecto que lo contiene, porque el tope de 80 GiB es de la carpeta entera. Una carpeta llamada `target` o `node_modules` en otro sitio solo cuenta en el total. En un runner de GitHub las carpetas son pequeñas y el guion solo imprime lo que ocupan. Los topes se pueden cambiar, en KiB, con `SEALEDLINES_DISK_PROJECT_KB`, `SEALEDLINES_DISK_BUILD_KB` y `SEALEDLINES_DISK_TARGET_WARN_KB`, y la carpeta medida con `SEALEDLINES_DISK_ROOT`; así lo prueban las pruebas de `scripts/disk-budget.test.mjs`, con carpetas de tamaño conocido.

`target` crece sin techo porque Cargo crea unidades nuevas de los crates propios con cada combinación de perfil, características y paquetes pedidos (`-p x` frente a `--workspace`) y nunca borra las anteriores. Para recortarlo:

```sh
sh scripts/target-clean.sh --dry-run   # dice qué borraría
sh scripts/target-clean.sh             # lo borra
```

Ejecuta `cargo clean --workspace`, que borra solo las unidades de los crates del espacio de trabajo y conserva las dependencias de terceros ya compiladas, y borra `target/llvm-cov-target`, que solo crean las medidas manuales con `cargo llvm-cov` y ningún guion lee. Después solo hay que recompilar los crates propios. Actúa sobre el `target` del árbol desde el que se lanza; no lo lances mientras otra compilación use esa carpeta.

El perfil de desarrollo (`[profile.dev]` en `Cargo.toml`) compila con `debug = "line-tables-only"` y sin información de depuración en las dependencias: una compilación limpia ocupa un 29 % menos. Las trazas de un pánico conservan archivo y línea del código propio; para depurar con variables, `CARGO_PROFILE_DEV_DEBUG=true`. El perfil de publicación no cambia.

Los guiones que llaman a `cargo` (`functional.sh`, `android.sh`, `windows-lint.sh`, `cargo-tools.sh`, `ignored-test.sh`, `npm run package` y `npm run interop`) acotan los trabajos de compilación: si `CARGO_BUILD_JOBS` no viene dada, la fijan en 4 en un equipo de desarrollo y no la fijan en CI (`CI` con valor), donde Cargo usa los núcleos del runner. Un `rustc` o un enlazador de este proyecto llega a 0,9 GB y Cargo lanza por omisión uno por núcleo: con cuatro el máximo ronda 3,6 GB. El valor tiene una sola definición, `scripts/lib/cargo-jobs.mjs`; los guiones de shell la leen incluyendo `scripts/cargo-jobs.sh`. Una orden `cargo` escrita a mano no pasa por ahí: fija tú la variable.

## Escritorio

```sh
npm run tauri -- dev            # desarrollo local
npm run package                # app en macOS, NSIS en Windows, deb en Linux
npm run package -- --no-bundle  # ejecutable previo al empaquetado
```

La receta usa la CLI local, resolución Cargo bloqueada, zona UTC, fecha del commit y remapeo de rutas Rust. Antes de compilar genera la interfaz y el inventario del destino. El ejecutable queda en `target/release/sealedlines` (`sealedlines.exe` en Windows); los paquetes en `target/release/bundle/`. `artifacts/build.json` registra revisión, cambios locales, herramientas y huellas SHA-256 del ejecutable, recursos web y paquetes. Es evidencia local sin firma de procedencia. La receta comprueba el estado antes y después; si cambia la revisión o el estado del árbol durante el proceso, registra el cambio y termina con error.

En macOS la receta sella la app con la identidad ad hoc `-` y verifica el sello completo con codesign; no requiere certificados de distribución y no equivale a Developer ID o notarización. El paquete incluye licencia del proyecto, NOTICE, inventario CycloneDX y textos de terceros. `artifacts/license-review.json` enumera textos o declaraciones que requieren revisión. El icono SVG y sus conversiones son originales bajo MIT; la aplicación usa tipografías del sistema, sin archivos de fuentes incorporados. Los avisos complementarios conservan URL inmutable y huella en `docs/third-party/sources.json`. Su integridad se comprueba al generar el inventario; no se descargan al abrir la aplicación. La presencia de avisos no constituye una revisión jurídica de redistribución, especialmente los componentes derivados de SDK y MPL.

Windows está configurado con el instalador **offline** de WebView2, según la [receta de Tauri](https://v2.tauri.app/distribute/windows-installer/). La descarga corresponde a la construcción, no al flujo de uso. Su versión, licencia y huella deberán incorporarse a la evidencia cuando exista una compilación Windows ejecutada. Linux requiere WebKitGTK, un bus de sesión D-Bus, xdg-desktop-portal con proveedor FileChooser y una sesión de systemd-logind para desbloquear almacenes. El deb declara xdg-desktop-portal y el proveedor GTK, además de las dependencias automáticas de Tauri.

## Reconstrucción e intercambio

```sh
npm run rebuild
npm run interop
cargo run --release --locked -p sealedlines-protocol --example measure
```

`rebuild` clona dos veces el commit local en directorios temporales independientes, instala dependencias y compila sin compartir `node_modules` ni salidas Cargo. Borra esos temporales al terminar, también si falla. Conserva el informe comparativo en `artifacts/rebuild.json`; falla si difieren ejecutable o recursos web. No compara instaladores ni firmas de distribución. Ejecutarlo después del commit: los cambios sin confirmar no entran en los clones.

`interop` genera expedientes nuevos con claves efímeras y verifica en ambos sentidos con Rust y Identity Common TS. No exporta claves privadas. Las pruebas de Rust que leen lo emitido por la segunda implementación se lanzan con `sh scripts/ignored-test.sh <paquete> <prueba>`, igual que en el trabajo `cross-platform` de `check.yml`: falla si no se ejecuta exactamente una prueba, porque `cargo test` termina con 0 cuando el filtro no casa con ninguna. `npm run accessibility` mide contra 4,5:1 cada par «texto, fondo» de las hojas de estilos de la aplicación y de la página de Verify (esta, en sus temas claro y oscuro) y produce un informe local; falla también si un color queda sin medir. No sustituye el ensayo con lector de pantalla y zoom nativo. `measure` mide diez muestras en memoria; no acredita el rendimiento de una ventana ni de otro equipo.

Con Docker disponible, `sh scripts/linux-container.sh` ejecuta la etapa funcional (`sh scripts/functional.sh`, la misma del control) y el empaquetado Debian en Ubuntu 26.04 de la arquitectura del host, con las versiones de Rust, Node y npm que fija el propio commit. El instalador de Rust (rustup-init) y el archivo de Node se comprueban contra la huella SHA-256 fijada en `scripts/tools.properties` antes de ejecutarlos o extraerlos; al cambiar `.node-version` hay que añadir ahí las huellas de la versión nueva. Solo monta código de este repositorio y evidencia sintética; usa volúmenes propios de caché. Los resultados quedan en `artifacts/linux/`. Un contenedor no acredita instalación en un escritorio limpio, bloqueo de sesión ni suspensión.

Con mingw-w64 y el destino `x86_64-pc-windows-gnu` de Rust instalados, `sh scripts/windows-lint.sh` compila y analiza con Clippy todo el espacio de trabajo para Windows desde macOS o Linux, pruebas incluidas. Es el único control local del código `cfg(windows)` en esos equipos. No enlaza ni ejecuta nada y usa el entorno GNU, no MSVC: no sustituye a los trabajos de Windows del flujo de GitHub. Queda fuera de `sh scripts/check.sh` porque necesita una herramienta que el proyecto no usa para nada más.

## Estado de distribución

Consulta [REPRODUCIBILITY.md](REPRODUCIBILITY.md). Los paquetes solo se publican mediante una etiqueta de release; macOS se sella con firma ad hoc local, sin certificados de distribución y no se envía la candidatura automáticamente. No desactives controles del sistema operativo para probarlos. La matriz de GitHub (`.github/workflows/check.yml`) cubre seis destinos: `ubuntu-latest` (x64), `ubuntu-24.04-arm`, `windows-latest` (x64), `windows-11-arm`, `macos-latest` (ARM64) y `macos-26-intel` (x64). GitHub no ofrece etiqueta `-latest` para Linux ARM64, Windows ARM64 ni macOS Intel, por lo que esos tres usan etiqueta con versión. Cada push a `main` y cada pull request ejecuta el control completo y prepara paquetes; la ejecución manual (`workflow_dispatch`) añade dos reconstrucciones por destino y conserva informes, inventario y avisos durante siete días. Las propias recetas se analizan en el trabajo `recipes` de ese flujo: `sh scripts/shellcheck.sh` pasa ShellCheck a los guiones de shell y `actionlint` comprueba los flujos y pasa ShellCheck a sus bloques `run`. Las dos herramientas se descargan en la versión fijada en `scripts/tools.properties` y se comprueban contra su huella SHA-256 antes de usarlas (`.github/actions/recipe-tools`). En local, `sh scripts/shellcheck.sh` exige esa misma versión de ShellCheck y termina con error si hay otra. No forma parte de `sh scripts/check.sh`, que se ejecuta en seis destinos para los que no hay un binario fijado; el análisis no depende de la plataforma. El contenedor local Ubuntu 26.04 ARM64 aporta cobertura adicional, sin sustituir el destino mínimo x64 de CI.

## Ensayo de selectores con datos ficticios

`cargo run --locked -p sealedlines-store --example native_seed -- RUTA_ABSOLUTA/artifacts/org.sealedlines.synthetic-ensayo` crea y reabre dos almacenes vacíos. Rechaza directorios cuyo último componente no empiece por `org.sealedlines.synthetic-` y no sustituye bases existentes. La frase pública está en ese ejemplo de desarrollo; nunca se usa en los almacenes ordinarios de la aplicación.

Compila un sabor de ensayo mediante un JSON adicional de Tauri, con un identificador nuevo `org.sealedlines.synthetic-*`, nombre de producto `SealedLines Sintético` y `app.appDirectoriesOverride` igual a aquella ruta absoluta. Usa `CARGO_TARGET_DIR` propio dentro de `artifacts/` y `npm run tauri -- build --bundles app --config RUTA_ABSOLUTA/config-ensayo.json -- --locked`. Así el ensayo no abre directorios de la instalación ordinaria. En macOS comprueba también el sello de la app de ensayo con codesign. La lógica, capacidades y núcleo son los mismos; la evidencia debe identificar que cambian nombre, identificador y directorio.

Puedes ejecutar por separado `sh scripts/functional.sh` (función, formato, recetas, contratos congelados y medida de arquitectura) y `sh scripts/dependencies.sh` (audit, machete y actualizaciones). `sh scripts/check.sh` ejecuta ambas etapas, y no hay otro «check»: `npm run check` lo invoca. Un fallo de consulta de dependencias no se describe como fallo de una prueba funcional.

`npm run outdated` (dentro de `dependencies.sh`) revisa los tres árboles de npm. Exige siempre lo que el repositorio controla: versiones exactas, retenciones con motivo y las mismas versiones en la raíz y en `verify/`. Una versión más nueva publicada detiene el control en local; con `SEALEDLINES_OUTDATED=report`, que usan los flujos de cada cambio y de la release, solo se anota, y la exige el flujo programado `.github/workflows/dependencies.yml`. Los avisos de seguridad detienen siempre. El motivo está en la [decisión 0031](docs/decisions/0031-medida-por-hechos-estructurales.md).

La reconstrucción fija HEAD al empezar y comprueba la revisión inicial/final de cada informe. Sobrescribe `CARGO_TARGET_DIR` con un target absoluto distinto por clon y descarta metadatos de archivos de fuentes heredados. Conserva `artifacts/rebuild-A.json`, `rebuild-B.json` y el resumen incluso si falla la compilación, falta un informe o difieren los resultados. El resumen solo es válido si ambos procesos e informes son correctos. Los clones y sus `target` están en la carpeta temporal del sistema, fuera del proyecto y de lo que mide `scripts/disk-budget.sh`: se borran siempre al terminar, validen o no las compilaciones y aunque algo falle a medias; lo que queda para inspeccionar un fallo son los informes de `artifacts/`. Solo una señal que mate el proceso (`kill`, Ctrl+C) puede dejar una carpeta `sealedlines-rebuild-*` en el temporal del sistema: bórrala a mano.

## Verificador independiente

`npm --prefix verify ci --ignore-scripts` prepara solo SealedLines Verify. Usa el Node fijado; no requiere Rust ni Tauri. La [guía del verificador](verify/README.md) describe sus comandos, límites y salida. Las pruebas funcionales incluyen las pruebas Node del módulo, además de las de UI y Rust: `npm --prefix verify run test:core` ejecuta las del núcleo y la línea de órdenes y no necesita nada más que esa instalación; `npm --prefix verify test` añade las de la página, que necesitan el entorno completo (`npm ci` en la raíz), y lo dice si falta en lugar de fallar con una traza; dependencies.sh audita ambos lockfiles npm.

`npm run build:verify-html` construye `target/verify-html/sealedlines-verify.html`, el mismo verificador en una sola página para navegador, e imprime su SHA-256; `--out RUTA` cambia el destino. Usa Vite y Ajv del entorno completo (`npm ci` en la raíz y `npm --prefix verify ci`; `npm run outdated` exige que ambos árboles declaren las mismas versiones), no añade dependencias y con las mismas fuentes y `package-lock.json` produce los mismos bytes. La página está en los siete idiomas de la aplicación. `npm run test:verify-html` comprueba la reproducibilidad, la política de contenido, que da el mismo veredicto que la línea de órdenes, que un cambio de entrada borra el veredicto anterior y la paridad de los idiomas. Con `SEALEDLINES_VERIFY_HTML=RUTA` prueba el archivo de esa ruta en lugar de una construcción propia, y exige que una construcción nueva dé los mismos bytes: así lo hacen `functional.sh`, con la página que acaba de construir, y la release, con la que adjunta. Las pruebas de la página se ejecutan una sola vez en el control. El flujo de publicación lo adjunta a la release y su huella entra en `SHA256SUMS`. El motivo y los límites están en la [decisión 0022](docs/decisions/0022-verificador-en-una-pagina.md).

## Android: SealedLines Verify

`sh scripts/android.sh` compila la aplicación Android que solo verifica entregas ([decisión 0023](docs/decisions/0023-verificador-android.md)). No forma parte de `sh scripts/check.sh`, que no necesita el SDK de Android: ahí el crate `sealedlines-mobile` se compila para el equipo y pasa Clippy y sus pruebas (`cargo test --locked -p sealedlines-mobile`). En GitHub lo ejecuta el flujo `.github/workflows/android.yml`, que es bloqueante: lo llaman las verificaciones de cada cambio y la release, que no se publica si la APK no compila, no pasa Android Lint, declara otro permiso o falla una prueba en dispositivo. Tiene dos trabajos: `apk` (`sh scripts/android.sh --lint`) y `device`, que arranca un emulador de Android 15 (API 35, x86_64, con KVM y cámara trasera emulada) y ejecuta `sh scripts/android.sh --device`. El trabajo `device` se añadió sin haberlo visto pasar en GitHub: en local las mismas pruebas pasan en un emulador ARM64 de la misma API, y la ABI `x86_64` se ejecuta ahí por primera vez. La imagen del sistema y el emulador son los del canal estable del día, no están fijados por huella.

Requisitos: JDK 17, el SDK de Android con `ANDROID_HOME` definido (o en su ruta habitual), el NDK 30.0.16248370, la plataforma 37.2 y las build-tools 36.0.0. Esas versiones están fijadas en `mobile/android/gradle.properties`, de donde las leen Gradle, el script y el flujo:

```sh
sdkmanager "ndk;$(sh scripts/version.sh android-ndk)" \
  "platforms;android-$(sh scripts/version.sh android-compileSdk).$(sh scripts/version.sh android-compileSdkMinor)" \
  "build-tools;$(sh scripts/version.sh android-buildTools)"
sh scripts/android.sh          # núcleo Rust para tres ABI, pruebas Java, APK de depuración y APK de pruebas en dispositivo
sh scripts/android.sh --lint   # además, Android Lint con los avisos como errores
sh scripts/android.sh --device # además, las pruebas en dispositivo (necesita un emulador arrancado o un teléfono)
```

El script añade con `rustup` los destinos `aarch64-linux-android`, `armv7-linux-androideabi` y `x86_64-linux-android`, compila `libsealedlines_mobile.so` con `--locked --release` usando el enlazador del NDK, ejecuta el envoltorio de Gradle 9.9.4 (huella de la distribución fijada) y deja la APK en `target/android/app/outputs/apk/debug/app-debug.apk`. También compila siempre la APK de las pruebas en dispositivo (`assembleDebugAndroidTest`), para que no dejen de compilar sin que se note, y con `--device` las ejecuta. Termina con error si la APK declara algún permiso distinto de `android.permission.CAMERA` (los lee con el `aapt2` de las build-tools fijadas), e imprime su SHA-256. El compilador de Java trata sus avisos como errores (`-Xlint:all -Werror`).

Pruebas de la aplicación Android, en tres niveles:

- **JVM** (`testDebugUnitTest`, dentro de `scripts/android.sh`): JUnit 6 sobre el estado de la aplicación (`Presenter`), la lectura estricta de las proyecciones del núcleo, los textos de cada código, la vida del dispositivo de cámara y cuándo se enciende, la geometría de la vista previa, la lectura acotada de archivos y de documentos de otra aplicación, y la elección de idioma. No necesitan dispositivo. Los ejemplos de `mobile/android/app/src/test/resources/contract/` son el contrato con el núcleo: `cargo test -p sealedlines-mobile` afirma que el núcleo escribe exactamente esos bytes y las pruebas Java que la aplicación los entiende.
- **Dispositivo** (`connectedDebugAndroidTest`; el script las compila siempre y las ejecuta con `--device`, que necesita un emulador arrancado o un teléfono con la depuración activada): la actividad de verdad con sus pantallas, «atrás» y el selector de idioma; documentos servidos por otra aplicación, también cuando su proveedor falla; respuestas del núcleo que no se entienden, inyectadas; giro de pantalla con el cotejo hecho; la cámara real en las cuatro orientaciones y devuelta al sistema también cuando la lectura se cancela mientras se abre; el núcleo cargado por JNI con los ejemplos de `examples/`; y los recursos que Android elige para cada idioma. Giran la pantalla del dispositivo y cambian el idioma de la aplicación, y los devuelven a su estado al terminar.

  ```sh
  sh scripts/android.sh --device                              # con un solo dispositivo conectado
  ANDROID_SERIAL=emulator-5554 sh scripts/android.sh --device # con varios: el que se elija
  ```

  La orden comprueba antes de compilar que hay un dispositivo listo (`adb devices`) y termina con un mensaje si no hay ninguno, si hay varios y no se ha elegido uno con `ANDROID_SERIAL`, o si el elegido no está conectado. Al terminar, `scripts/android-results.mjs` lee los informes de Gradle, dice cuántas pruebas se ejecutaron y cuáles se omitieron, y termina con error si no se ejecutó ninguna, si alguna falló o si un informe no se puede leer; por eso `--device` necesita Node en la versión mayor de `.node-version`, sin dependencias instaladas. Dos pruebas del selector de idioma solo valen por encima o por debajo de Android 13, así que en cualquier dispositivo se omite una. Las de cámara se omiten si no hay cámara trasera, y la orden lo trata como un fallo, igual que si alguna de sus clases no aparece en los informes: no es haberlas pasado. Un emulador sin ventana se arranca con `emulator -avd <nombre> -no-window -camera-back emulated`. Antes de las pruebas de la pantalla de lectura, una lectura directa con `camera2`, sin código de la aplicación, comprueba que la cámara del dispositivo entrega imágenes; si no las entrega, esas pruebas fallan diciéndolo en lugar de «no llegan imágenes de la cámara». Ocurre con la escena virtual del emulador (`-camera-back virtualscene`) en la imagen de Android 13.

- **Android Lint** (`--lint`), con los avisos como errores y sin ninguna supresión.

Las dependencias de compilación y de pruebas se verifican por huella: `mobile/android/gradle/verification-metadata.xml` fija el SHA-256 de cada artefacto y de sus metadatos, y Gradle se detiene si alguno no coincide. La aplicación instalada no tiene dependencias de terceros; JUnit, `org.json` y el ejecutor de pruebas de AndroidX solo se usan para probar. Al cambiar una versión hay que regenerar el archivo desde una carpeta de Gradle vacía, con un dispositivo conectado para que entren también las de las pruebas en dispositivo, y revisar el diff:

```sh
cd mobile/android
./gradlew --no-daemon --gradle-user-home "$(mktemp -d)" --write-verification-metadata sha256 \
  help testDebugUnitTest assembleDebug lintDebug connectedDebugAndroidTest
```

`aapt2` se publica en un artefacto distinto por sistema. El archivo incluye los de macOS, GNU/Linux y Windows; los dos últimos se añadieron a mano con la huella del archivo descargado de `maven.google.com`, y hay que repetirlo al subir la versión del complemento de Android.

La primera ejecución descarga Gradle y el complemento de Android desde sus repositorios oficiales; la aplicación instalada no usa la red. La APK va firmada con la clave de depuración local de Android, distinta en cada equipo, así que su huella no es comparable entre máquinas. No existe variante de distribución ni se presupone ningún certificado.

Para instalarla en un dispositivo o emulador con la depuración activada: `adb install -r target/android/app/outputs/apk/debug/app-debug.apk`.

## iOS: SealedLines Verify

`sh scripts/ios.sh` compila el verificador para iPhone ([decisión 0040](docs/decisions/0040-verificador-ios.md)): el núcleo Rust para el teléfono (`aarch64-apple-ios`) y para el simulador (`aarch64-apple-ios-sim` y `x86_64-apple-ios`), `target/ios/SealedLinesCore.xcframework` con la biblioteca estática y su cabecera, y después la aplicación `mobile/ios/SealedLinesVerify.xcodeproj`, que compila **sin firmar** y prueba en un simulador. No forma parte de `sh scripts/check.sh`, que no necesita macOS ni Xcode.

Requisitos: un Mac con Xcode 27 o posterior (la versión mayor mínima está en `scripts/tools.properties`), un sistema de iOS para el simulador instalado en Xcode (**Settings > Components**) y rustup, que añade los tres destinos.

```sh
sh scripts/ios.sh        # núcleo, xcframework, aplicación sin firmar y pruebas en un simulador
sh scripts/ios.sh --core # solo el núcleo y el xcframework
```

El guion crea un simulador propio, lo usa por su identificador y lo borra al terminar; con `IOS_SIMULATOR_UDID=<identificador>` usa el que se le indique y no lo borra. Los informes de las pruebas quedan en `target/ios/DerivedData/Logs/Test/`.

Un simulador arrancado ocupa mucha memoria (unos 19 GB medidos con Xcode 27), así que solo hay una ejecución a la vez en la máquina: la segunda espera a que la primera termine, hasta `IOS_LOCK_WAIT` segundos (3600 por omisión; con 0 no espera y termina con error). El cerrojo es del sistema (`lockf` sobre `/tmp/sealedlines-ios.lock`) y se suelta solo al acabar el guion, también si lo matan. El archivo que queda no es un cerrojo que retirar: nadie lo tiene. Como `/tmp` lo escribe cualquier cuenta, el guion crea ese archivo solo si no existe, nunca escribe en él y se detiene si encuentra en su lugar un enlace o algo que no sea un archivo corriente; por eso el aviso de espera ya no dice qué proceso tiene el turno. Al empezar, el guion borra los simuladores `SealedLinesVerify-<pid>` que dejó una ejecución muerta, los de un proceso que ya no existe, y ningún otro. `--core` no usa simulador y no espera turno.

En GitHub lo ejecuta `.github/workflows/ios.yml`, que es bloqueante: lo llaman las verificaciones de cada cambio y la release. Usa la imagen `xcode-27` (macOS 27, ARM64), la única con Xcode 27, y elige de forma explícita Xcode 27.3, porque la imagen trae varios y el 27.1 por omisión; la versión está en el propio flujo (`XCODE`). Los simuladores son los de la imagen, sin fijar por huella. El trabajo se añadió sin haberlo visto pasar en GitHub. actionlint 1.7.12 todavía no conoce esa imagen, así que `.github/actionlint.yaml` declara su etiqueta.

**No se publica ninguna aplicación de iOS**, ni en la integración continua ni en la release. Un iPhone solo instala aplicaciones firmadas con un equipo de desarrollo de Apple, y el proyecto no tiene certificados: lo que se compila sin firma es para el simulador y no sirve en ningún teléfono. Publicarlo sería ofrecer un archivo que nadie puede usar.

### Los textos

Los siete idiomas de iOS se derivan de los de Android. `node scripts/ios-strings.mjs` compara `Localizable.xcstrings` e `InfoPlist.xcstrings` (en `mobile/ios/SealedLinesVerify/Resources/Localization/`) con lo que sale de los `strings.xml` y falla si difieren en una clave, un plural, un marcador o un texto; forma parte de `sh scripts/functional.sh` y no necesita Xcode. Tras cambiar un texto en Android:

```sh
node scripts/ios-strings.mjs --write
```

No edites los catálogos a mano ni desde Xcode: el control los devolvería a lo que dice Android.

### Instalarla en tu iPhone

Hace falta una cuenta de Apple; sirve una gratuita. Ninguno de estos pasos se ha ejecutado en este proyecto, que no tiene equipo de desarrollo ni iPhone de pruebas: son los de Xcode.

1. Compila el núcleo: `sh scripts/ios.sh --core`. El proyecto de Xcode enlaza `target/ios/SealedLinesCore.xcframework` y no compila sin él.
2. Abre el proyecto: `open mobile/ios/SealedLinesVerify.xcodeproj`.
3. En **Xcode > Settings > Accounts**, pulsa **+** y entra con tu cuenta de Apple. Aparecerá un equipo; con una cuenta gratuita se llama «(Personal Team)».
4. En el navegador de la izquierda elige el proyecto, después el objetivo **SealedLinesVerify** y la pestaña **Signing & Capabilities**. Marca **Automatically manage signing** y elige tu equipo en **Team**.
5. Cambia **Bundle Identifier** por uno tuyo, por ejemplo `org.sealedlines.verify.tunombre`. Cada identificador pertenece a un solo equipo, y Xcode rechaza el del proyecto si otro ya lo ha registrado.
6. Conecta el iPhone por cable, desbloquéalo y acepta **Confiar en este ordenador**. En el iPhone, activa **Ajustes > Privacidad y seguridad > Modo de desarrollador** y reinícialo cuando lo pida.
7. Elige tu iPhone como destino en la barra superior de Xcode y pulsa **Product > Run**. Xcode firma la aplicación, la instala y la abre.
8. La primera vez, el iPhone se niega a abrirla: ve a **Ajustes > General > VPN y gestión de dispositivos**, toca tu cuenta y pulsa **Confiar**. Ese paso necesita conexión a Internet en el iPhone, una vez; la aplicación no la usa.

Los pasos 4 y 5 cambian `project.pbxproj` (tu equipo y tu identificador). No confirmes esos cambios: `git restore mobile/ios/SealedLinesVerify.xcodeproj` los deshace.

Límites de una cuenta gratuita, que fija Apple:

- **La aplicación deja de abrirse a los siete días.** El perfil con el que se firma caduca; hay que conectar el iPhone y repetir el paso 7. No se pierde nada, porque la aplicación no guarda entregas.
- Como mucho tres aplicaciones instaladas así en un mismo iPhone, y un número limitado de identificadores nuevos por semana.
- No se puede repartir a otras personas: ni TestFlight ni instalación sin cable.

Con una cuenta del programa de desarrolladores de Apple, de pago, el perfil dura un año y se puede distribuir por TestFlight. El proyecto no la tiene y no publica nada por esa vía.

Lo que hay que comprobar en un iPhone real, que el simulador no enseña, está en la sección 10 de [docs/VERIFICACION-MANUAL.md](docs/VERIFICACION-MANUAL.md).

## Análisis estático

El núcleo Rust se comprueba con el comando literal `cargo clippy --workspace --all-targets --locked -- -D warnings` (los lints del área de trabajo están en `deny`), con `cargo test --workspace --locked` y con `npm run architecture -- --enforce`. Los tres forman parte de `sh scripts/functional.sh`. Ese guion ejecuta además `cargo test --release --locked -p sealedlines-diagnostics`: las reglas del registro que dependen del perfil de publicación (nivel, formato y el aviso de pánico sin mensaje) solo existen en ese perfil ([decisión 0044](docs/decisions/0044-los-rechazos-se-miden-por-mutacion.md)).

La medida de arquitectura está en `scripts/architecture.mjs` y `scripts/architecture/`. Solo mide hechos que no dependen de cómo se llamen las cosas en el código: las dependencias que declara cada crate según `cargo metadata` (lista exacta por capa, flechas entre crates, origen en crates.io y característica `testing`), los objetivos que `cargo test` ejecuta y las huellas de los contratos congelados. Imprime una fila por medida con su criterio de la [decisión 0018](docs/decisions/0018-capas-y-crates.md), el número de incumplimientos y, debajo, cada uno. Añadir una dependencia a `protocol`, `app`, `desktop`, `store` o `mobile` exige añadirla a su lista en `scripts/architecture/dependencies.mjs`. Lo demás lo garantizan el compilador, Clippy y las pruebas; qué garantiza cada medida, qué se dejó de medir y por qué está en la [decisión 0031](docs/decisions/0031-medida-por-hechos-estructurales.md).

### Contratos congelados

`examples/` y `schemas/` son contratos de lectura y no se modifican. `npm run contracts` compara cada archivo con el manifiesto SHA-256 versionado `scripts/architecture/contracts.sha256` (formato de `sha256sum`) y falla si alguno difiere, falta o sobra; la medida de arquitectura hace la misma comparación en C10 y es la que ejecuta el control. No depende del historial de Git, así que se aplica igual en un clon superficial.

Para añadir un caso nuevo, crea el archivo y ejecuta `npm run contracts -- --add`: añade al manifiesto solo los archivos que aún no constan, y ese cambio del manifiesto se confirma junto al caso. `--add` nunca reescribe una línea existente. Cambiar o retirar un contrato exige editar su línea a mano, con una decisión en `docs/decisions/` y, si el cambio es incompatible, una nueva versión de formato.

`npm --prefix lint ci` prepara ESLint en su propia carpeta, con TypeScript 6 solo para el analizador; `npm run lint` lo ejecuta sobre `ui/src`, `vite.config.ts`, `verify/`, `scripts/` y `lint/`. El motivo de la carpeta separada y las versiones retenidas están en la [decisión 0016](docs/decisions/0016-lint-y-tipos-estrictos.md). `functional.sh` incluye el análisis y `dependencies.sh` audita también ese lockfile. `npm --prefix lint test`, que también forma parte de `functional.sh`, comprueba con fragmentos de ejemplo que cada frontera de `lint/borders.js` (sin red ni almacenamiento web, y qué capa importa de cuál) da error de lint y que `lint/eslint.config.js` la aplica a los archivos que debe.

## Inventario y su puntuación

`npm run inventory` genera `artifacts/SBOM.cdx.json` (CycloneDX 1.6) a partir de `cargo metadata`, `Cargo.lock` y `package-lock.json`. Cada componente lleva identificador, licencia SPDX, proveedor declarado por el propio paquete, huella publicada por su registro y sus dependencias. Se incluyen el Rust y el Node usados, con la huella de su ejecutable. Los componentes propios y los que no se distribuyen como paquete llevan una huella del árbol de fuentes, descrita en la propiedad `sealedlines:hash-scope`. El documento se declara incompleto: no enumera las bibliotecas del sistema ni la vista web de la plataforma.

`npm run sbom` lo valida y puntúa con [sbom-tools](https://github.com/sbom-tool/sbom-tools) 0.5.0 (`cargo install sbom-tools --version 0.5.0 --locked`): exige los elementos mínimos NTIA, ningún incumplimiento y 90 puntos o más (nota A) en el perfil estándar. La integración continua lo aplica al inventario de cada destino.

En macOS ARM64 el inventario obtiene 95,5/100 (A). El 100 no es alcanzable con datos reales: la herramienta puntúa las licencias sobre un máximo de 90, pide un CPE por componente, que la mayoría de crates y paquetes npm no tienen, y reserva puntos para una firma del documento que este proyecto no publica.

## Releases

Las releases se publican al subir una etiqueta `vX.Y.Z` que coincida con la versión del proyecto (`.github/workflows/release.yml`). `npm run versions` exige que la declaren igual `package.json`, `verify/package.json`, sus archivos de bloqueo, `src-tauri/tauri.conf.json` (de donde sale la versión de los instaladores), el `Cargo.toml` de cada crate y el `versionName` de Android; forma parte de `sh scripts/check.sh`, y la release lo ejecuta con `--tag` antes de construir nada:

```sh
git tag v0.1.0
git push origin v0.1.0
```

El flujo ejecuta primero el control completo sobre el commit etiquetado (llama a `check.yml`, con Android e iOS incluidos; de iOS no se adjunta nada, porque sin firma no hay nada instalable), compila los seis destinos y construye la página de Verify con las dependencias fijadas; las pruebas de la página se ejecutan sobre ese mismo archivo (`SEALEDLINES_VERIFY_HTML`), no sobre otra construcción. Solo si todo eso termina bien adjunta `.deb`, instalador NSIS y `.dmg` de cada arquitectura y `sealedlines-verify.html` junto a `SHA256SUMS`, que cubre todos los archivos y se comprueba antes de publicar, y crea la release en GitHub. Si la etiqueta no coincide con la versión, algún manifiesto declara otra o algo falla, no se publica nada. Los instaladores no llevan firma de distribución ni notarización.

El trabajo que publica (`publish`) comprueba antes de nada que el commit etiquetado está en `main`: una etiqueta sobre un commit de otra rama no publica. Además se ejecuta en el entorno de GitHub `release`. Un entorno sin reglas no detiene nada, y GitHub lo crea vacío la primera vez que el flujo lo nombra; para que la publicación espere a una aprobación manual hay que configurarlo una vez en el repositorio:

1. En GitHub, **Settings → Environments → New environment**, con el nombre `release`.
2. Marca **Required reviewers** y añade a quien debe aprobar. Con un solo mantenedor, deja sin marcar **Prevent self-review**, o nadie podrá aprobar.
3. En **Deployment branches and tags**, elige **Selected branches and tags** y añade una regla de etiquetas `v*`, para que solo las etiquetas de versión puedan usar el entorno.

Con eso, al subir una etiqueta el flujo ejecuta el control y las compilaciones y se detiene antes de `publish` hasta que un revisor pulsa **Review deployments → Approve**; el permiso de escritura no se concede antes. Este repositorio no cambia esos ajustes por sí mismo: mientras el entorno no tenga revisores, la release se publica sin esperar a nadie.
