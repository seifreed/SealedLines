# Resultados de evaluación

Revisado el 28 de diciembre de 2026. Todos los datos de prueba son sintéticos.

Cómo leer este documento:

- Cada resultado dice **qué comando** lo produjo y **dónde** se ejecutó. No se citan revisiones por su huella: se citan comandos, que cualquiera puede repetir sobre la rama principal, y ejecuciones de GitHub Actions por su número.
- «Pendiente» significa que no se ha ejecutado o que no se ha podido comprobar. No hay resultados estimados.
- Lo que se comprobó en fechas anteriores y no se ha repetido está en [Registro histórico](#registro-histórico) y no acredita el código actual.

## Resumen

| Qué                                                            | Estado                                                                                           |
| -------------------------------------------------------------- | ------------------------------------------------------------------------------------------------ |
| Control completo (`sh scripts/check.sh`) en macOS ARM64        | Correcto, repetido el 28 de diciembre; `cargo audit` advierte un crate yanked, sin vulnerabilidades |
| Control completo y empaquetado en los seis destinos de Actions | Correcto en `52230981222` sobre `73222d6a`; 17/17 trabajos                                       |
| Una ejecución de Actions completamente en verde                | `52230981222`, 17/17 trabajos                                                                    |
| Ensayo cruzado de archivos entre los seis destinos             | Correcto en `52230981222`                                                                        |
| Reconstrucción con dos clones limpios (`npm run rebuild`)      | Los seis destinos pasaron en `52238525654`; informes en [REPRODUCIBILITY](../REPRODUCIBILITY.md) |
| Release con instaladores y `SHA256SUMS`                        | **Pendiente**: el flujo de publicación no se ha ejecutado nunca                                  |
| Abrir, instalar y usar la aplicación a mano en Windows y Linux | **Pendiente**: ninguna ejecución de [VERIFICACION-MANUAL](VERIFICACION-MANUAL.md)                |
| Cámara real para el intercambio por códigos                    | **Pendiente** en los tres sistemas                                                               |
| Prueba con personas no técnicas                                | **Pendiente**: no se ha hecho ninguna sesión; el protocolo se conserva localmente                |
| Importación de exportaciones de teléfonos reales               | **Pendiente**: solo muestras sintéticas                                                          |
| Lector de pantalla, suspensión física del equipo               | **Pendiente**                                                                                    |

### Control completo local · 28 de diciembre de 2026

`npm run check` pasó en macOS ARM64 con Node 26.15.1, Rust 1.100.1 y cargo 1.100.1. Pasaron formato, lint, build, 485 pruebas de UI, 80 del núcleo Verify, 58 de Verify HTML, 328 de scripts, cinco pruebas de fronteras de lint, catálogos iOS, medidas de arquitectura (0 incumplimientos), inventario (467 componentes), formato Rust, Clippy, pruebas y build del workspace, pruebas release de diagnósticos e interoperabilidad v1/v2 entre Rust, Verify y Identity Common TS. Las pruebas Rust reportaron dos casos ignorados por necesitar el ensayo de volumen exFAT y la medición manual de temporización.

Las auditorías npm dieron cero vulnerabilidades; `cargo audit` dio cero vulnerabilidades y una advertencia: `field-offset 0.3.7` está yanked. Las opciones nativas y de paquete se probaron por separado:

| Opción | Resultado en macOS ARM64, 28 de diciembre |
| --- | --- |
| `sh scripts/ios.sh --core` | Pasó; XCFramework iPhone ARM64 y simulador ARM64/x86_64, siete exports por segmento. |
| `sh scripts/ios.sh` | Pasó Swift Format, compilación sin firma y 379 pruebas en 42 suites del simulador iOS 26.5. |
| `sh scripts/android.sh --lint` | Pasó compilación del núcleo para ARM64, ARMv7 y x86_64, generación de APK de app y tests, permiso CAMERA y Android Lint. |
| Android JVM, `testDebugUnitTest --rerun-tasks` | Pasó: 399 pruebas, cero omitidas y cero fallidas. |
| `sh scripts/android.sh --device` | No ejecutó instrumentadas: `adb devices` no mostró dispositivos y no hay AVD instalado. La orden dio el error de precondición esperado. |
| `npm run package -- --no-bundle` | Pasó; ejecutable release y evidencia local generados. |
| `npm run package -- --bundles app` | Pasó; app de 25,82 MiB, sello ad hoc completo verificado. La notarización se omitió por falta de credenciales. |
| `npm run package -- --bundles app,dmg` | La `.app` se generó, pero el DMG falló dos veces porque el `bundle_dmg.sh` de Tauri no pudo desmontar su imagen temporal (`hdiutil: Resource busy`). El volumen sobrante se identificó por ruta y se expulsó. |

El DMG y las pruebas instrumentadas Android siguen pendientes de repetir en un host donde el montaje de imágenes funcione y haya emulador/dispositivo. NSIS no se construyó localmente: requiere Windows; el lint cruzado no equivale a generar ni instalar ese paquete.

### Opciones adicionales · 28 de diciembre de 2026

| Opción | Resultado |
| --- | --- |
| `sh scripts/linux-container.sh` | Pasó en Ubuntu 26.04 ARM64: pruebas funcionales, Clippy, build release, interop v1/v2 y paquete `.deb` de 11,69 MiB. El paquete se verificó con `dpkg-deb`; el contenedor se ejecutó sin privilegios durante las etapas de producto y sin red en la comprobación de lectura instalada. |
| `npm run rebuild` | Pasó en macOS ARM64 sobre `bba95c1`: dos clones limpios, ejecutable y los tres recursos web iguales; informe `valid: true` en `artifacts/rebuild.json`. No compara instaladores. |
| `sh scripts/windows-lint.sh` | Pasó el chequeo Rust cruzado para Windows GNU x64, incluidos todos los crates del workspace. No construye ni instala el `.exe`/NSIS. |
| `sh scripts/shellcheck.sh` | Pasó ShellCheck 0.12.0: scripts del proyecto y diez pasos `run` de las acciones compuestas, sin avisos. |
| `npm run versions`, `npm run contracts` | Pasaron: 0.1.0 coherente en 16 archivos y 49 contratos congelados coincidentes. |
| `npm run outdated` | Pasó: sin dependencias npm con versión publicada más nueva; tres retenciones de lint/tipos tienen motivo en la decisión 0016. |
| `npm run sbom` | Pasó validación NTIA sin incumplimientos y calidad estándar 95,5/100 (grado A). |

El contenedor Linux no verifica instalación ni recorrido en un escritorio. Los hashes de la reconstrucción cambian con el siguiente commit y no son una firma de procedencia.

## Compilación de Verify para iOS

El 27 de diciembre de 2026, `PATH="$HOME/.cargo/bin:$PATH" sh scripts/ios.sh --core` compiló el núcleo para iPhone ARM64 y simulador ARM64/x86_64; comprobó siete funciones exportadas por cada segmento. `xcrun swift-format lint --strict --recursive mobile/ios` no informó problemas y `xcodebuild build-for-testing -project mobile/ios/SealedLinesVerify.xcodeproj -scheme SealedLinesVerify -destination 'generic/platform=iOS Simulator' -derivedDataPath target/ios/DerivedData CODE_SIGNING_ALLOWED=NO` terminó con `TEST BUILD SUCCEEDED`. El job de simulador de `52238525654` no llegó a Xcode porque `rustup` no pudo descargar `rust-std-aarch64-apple-ios-sim` tras fallar la resolución DNS de `static.rust-lang.org`. Las pruebas instrumentadas sí pasaron después en `52250029247`. Esa ejecución completa se canceló durante el control de macOS Intel, antes de empaquetar; el job de iOS ya había terminado correctamente.

## Android en emulador

El 27 de diciembre de 2026, `PATH="$HOME/.cargo/bin:$PATH" ANDROID_SERIAL=emulator-5554 sh scripts/android.sh --lint --device` terminó con código 0 en un emulador Android API 35. Android Lint y las pruebas instrumentadas pasaron; se ejecutaron 89 pruebas y se omitió una prueba de selector de idioma porque el dispositivo no conserva la preferencia del sistema. Esto no comprueba un teléfono físico, cámara real, TalkBack ni firma de distribución.

## Control completo en macOS ARM64

Ejecutado el 23 de diciembre de 2026 sobre la rama principal, en macOS 27.3 (Apple M5 Max), con Rust 1.100.1, npm 11.21.3 y Node 26.15.0. La versión fijada en `.node-version` es 26.15.1; la diferencia de parche es del equipo de la prueba.

```sh
npm ci && npm --prefix verify ci && npm --prefix lint ci
sh scripts/check.sh
```

Terminó con código 0. Resultado de esa ejecución, por etapa. No se copian aquí los recuentos de pruebas, componentes o dependencias: cambian con cada avance y cada orden imprime el suyo al ejecutarse.

| Etapa                                                        | Resultado                                                                                                        |
| ------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------- |
| Formato (Prettier, `cargo fmt --check`)                      | Sin diferencias                                                                                                  |
| ESLint y tipos (interfaz, Verify y scripts)                  | Sin avisos                                                                                                       |
| Pruebas de interfaz (Vitest)                                 | Todas correctas                                                                                                  |
| Pruebas de SealedLines Verify (`node --test`)                | Todas correctas: núcleo, línea de órdenes y la página construida                                                 |
| Pruebas de las recetas y de los scripts                      | Todas correctas; escenarios de empaquetado y reconstrucción comprobados                                          |
| Contraste de texto (`npm run accessibility`)                 | Todos los pares de texto y fondo ≥ 4,5:1: aplicación (claro) y página de Verify (claro y oscuro)                 |
| Inventario (`npm run inventory`)                             | 0 declaraciones o textos pendientes de revisión                                                                  |
| Clippy (`--workspace --all-targets --locked -- -D warnings`) | Sin avisos                                                                                                       |
| Pruebas Rust (`cargo test --workspace --locked`)             | Todas correctas; las ignoradas, abajo                                                                            |
| Medida de arquitectura (`npm run architecture -- --enforce`) | 0 medidas incumplidas                                                                                            |
| Interoperabilidad (`npm run interop`)                        | Rust ↔ Identity Common TS correcta en los formatos v1 y v2                                                       |
| `cargo audit`                                                | Sin vulnerabilidades conocidas                                                                                   |
| `cargo machete`                                              | Sin dependencias sin uso                                                                                         |
| `npm audit` (raíz, Verify y lint)                            | 0 vulnerabilidades en los tres                                                                                   |
| Versiones npm                                                | Al día, salvo tres paquetes retenidos con motivo en la [decisión 0016](decisions/0016-lint-y-tipos-estrictos.md) |

La auditoría de mutación 15 de la interfaz generó 5.504 cambios sobre sus módulos de producción. Tras repetir los plazos y medir `main.tsx` con la prueba de raíz aislada, quedaron 223 supervivientes justificados y ninguno pendiente. El alcance y las limitaciones están en la [decisión 0051](decisions/0051-la-interfaz-se-cierra-por-mutacion.md).

Las pruebas Rust ignoradas son las que necesitan algo que el control no tiene, y `cargo test` las lista con su motivo: los dos ensayos cruzados (v1 y v2), que necesitan archivos emitidos en otras plataformas; la medición de tiempos de desbloqueo, que es manual; y la escritura de un archivo de intercambio en un volumen exFAT real.

Qué cubren las pruebas automáticas, por bloque de [VALIDACION §3](VALIDACION.md):

| Bloque                          | Cubierto por pruebas que pasan                                                                                                   | Queda fuera de las pruebas                                         |
| ------------------------------- | -------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------ |
| Formato y contratos (v1 y v2)   | Esquemas, ejemplos públicos congelados, límites, codificación canónica, versiones mezcladas, cubos y relleno                     | No equivale a origen auténtico                                     |
| Recibos, visor y consentimiento | Dos niveles de firma, selección exacta, huecos, conflictos, duplicados, aceptar y denegar, caducidad de la vista, recibo estable | El cotejo de la primera referencia corresponde a las personas      |
| Persistencia                    | Almacenes SQLCipher por modo, procesos independientes, transacciones, salidas recuperables, disco lleno simulado                 | Corte eléctrico real y volumen físicamente lleno                   |
| Pánico y coacción               | Borrado con confirmación, fallos parciales, frase de coacción, mismo registro que un desbloqueo corriente                        | Restos físicos en disco; uso real con prisa                        |
| Intercambio por códigos         | Tramas, límites, reensamblado con pérdidas y desorden, generación y lectura de códigos a partir de imágenes sintéticas           | Cámara real, distancia, brillo e iluminación                       |
| Importación                     | Muestras sintéticas de WhatsApp (Android e iOS) y de Telegram Desktop, barreras, fechas ambiguas, rechazos                       | Exportaciones de teléfonos reales; ver [IMPORTADOR](IMPORTADOR.md) |
| Privacidad de la interfaz       | Proyecciones tipadas, contrato IPC dorado, vista privada ausente del DOM, bloqueo del controlador                                | Bloqueo y suspensión físicos de la sesión                          |
| Registro de diagnóstico         | Redacción de campos, sin contenido ni identificadores, rotación                                                                  | —                                                                  |
| Accesibilidad                   | Estructura con axe, foco, diálogos, contraste                                                                                    | Lector de pantalla, zoom nativo en Windows y Linux                 |

## Integración continua

El flujo [check.yml](../.github/workflows/check.yml) ejecuta en seis ejecutores nativos (Ubuntu x64 y ARM64, Windows x64 y ARM64, macOS ARM64 e Intel) el mismo `sh scripts/check.sh`, empaqueta (`deb`, instalador NSIS o `app`), y después valida el inventario y lanza el ensayo cruzado de archivos. Las ejecuciones se consultan con `gh run list --workflow check.yml` o en la pestaña Actions del repositorio.

Matriz histórica comprobada el 23 de diciembre de 2026 con `gh run view`; se añade la validación final de release del 28 de diciembre:

| Ejecución   | Control y paquete en los seis destinos                                              | Inventario | Ensayo cruzado    |
| ----------- | ----------------------------------------------------------------------------------- | ---------- | ----------------- |
| 51365580131 | Correcto en los seis                                                                | Correcto   | Falla en los seis |
| 51375189830 | Correcto en Ubuntu y macOS; falla `check.sh` en los dos Windows                     | Correcto   | No se lanza       |
| 51390314087 | Correcto en Ubuntu y macOS; falla `check.sh` en los dos Windows                     | Correcto   | No se lanza       |
| 51397437976 | Correcto en Ubuntu, Windows ARM64 y macOS Intel; falla en Windows x64 y macOS ARM64 | Correcto   | No se lanza       |
| 51410663936 | Correcto en Ubuntu y macOS; falla `check.sh` en los dos Windows                     | Correcto   | No se lanza       |
| 52336223356 | Correcto en los seis                                                                | Correcto   | Correcto          |

Lo que esto acredita y lo que no:

- En la ejecución 51365580131 los seis destinos pasaron el control completo y generaron su paquete; la ejecución 52336223356 volvió a pasar los seis destinos y el ensayo cruzado.
- En la ejecución 51410663936, las pruebas Rust pasan en Windows x64 (197 correctas) y falla la medida de arquitectura: `scripts/architecture.sh` no reconoce las rutas con barra invertida y cuenta tres archivos como incumplimiento. La medida se reescribió después en módulos JavaScript ([decisión 0028](decisions/0028-medida-de-arquitectura-en-modulos.md)); la ejecución 52336223356 pasó los seis destinos con la medida actual.
- No se investigó la causa del fallo de macOS ARM64 en la ejecución 51397437976; ese destino pasó en ejecuciones posteriores, incluida la 52336223356.
- La ejecución 52336223356 terminó con sus 26 jobs en verde, incluido el gate cruzado de seis destinos y la construcción de los instaladores. En el primer intento hubo un fallo intermitente al preparar el almacén en Ubuntu ARM y un `ENOTFOUND` al transferir el DMG Intel; el reintento pasó esos controles y publicó la release. Los fallos históricos de la tabla siguen describiendo aquellas ejecuciones.
- Actions conserva siete días sus informes de construcción e inventario; los instaladores de la ejecución final están disponibles en la release `v0.1.0`.

## Publicación

- El flujo [release.yml](../.github/workflows/release.yml) publicó [`v0.1.0`](https://github.com/seifreed/SealedLines/releases/tag/v0.1.0) en la ejecución [52336223356](https://github.com/seifreed/SealedLines/actions/runs/52336223356), terminada en verde. La release contiene seis instaladores (`.deb` Linux x64/ARM64, `.exe` Windows x64/ARM64 y `.dmg` macOS Intel/Apple Silicon), `sealedlines-verify.html` y `SHA256SUMS`.
- La descripción publicada explica en castellano para qué sirve SealedLines, por qué usarlo y sus límites de confianza, procedencia, revocación y firma/notarización. La reconstrucción también pasó en dos clones limpios sobre `bba95c1` (`npm run rebuild`, `valid: true`); ya no aplica la incidencia histórica de compilación sobre un clon limpio.
- Los instaladores no llevan firma de distribución ni notarización. En macOS la receta aplica un sello ad hoc y lo verifica con `codesign`.

## Rendimiento

Ejecutado el 23 de diciembre de 2026 en macOS ARM64 (Apple M5 Max, 128 GiB), con el equipo ocupado por otras compilaciones:

```sh
cargo run --release --locked -p sealedlines-protocol --example measure
```

| Medida en memoria, diez muestras              | Mediana   | Máximo    |
| --------------------------------------------- | --------- | --------- |
| Importación de 10 MiB y 40.960 registros      | 101,39 ms | 110,18 ms |
| Verificación de una entrega de 256 posiciones | 2,10 ms   | 2,52 ms   |

No mide la interfaz, la entrada y salida ni el desbloqueo, y no acredita el equipo de referencia de cuatro núcleos y 8 GiB de [VALIDACION](VALIDACION.md), cuyos presupuestos son objetivos y no resultados. **Pendiente:** medir en ese equipo de referencia y en Windows y Linux.

## Pendiente

Por orden de importancia para quien evalúa:

1. **Release.** Ejecutar el flujo por etiqueta y comprobar que los seis instaladores y `SHA256SUMS` quedan publicados.
2. **Uso real.** Instalar y recorrer la aplicación en Windows, un escritorio Linux y macOS; comprobar selectores, portales y logind en Linux, WebView2 en Windows y cámara. Pasos en [VERIFICACION-MANUAL](VERIFICACION-MANUAL.md).
3. **Personas no técnicas.** No se han hecho sesiones. El protocolo está guardado localmente y no forma parte de este repositorio.
4. **Exportaciones de teléfonos reales** con contenido ficticio, para Android, iPhone y Telegram Desktop.
5. **Lector de pantalla** (Narrador, Orca, VoiceOver) y **suspensión física** del equipo en los tres sistemas.
6. **Bibliotecas nativas.** La diferencia de versión de SQLCipher y OpenSSL integrados sigue abierta en la [decisión 0005](decisions/0005-motor-sqlcipher.md). El inventario automático no sustituye una revisión de redistribución (componentes MPL, términos de los SDK y del instalador de WebView2).

Mientras estos puntos sigan abiertos, se recomienda usar solo conversaciones ficticias.

## Registro histórico

Los ensayos de revisiones anteriores a la publicación del repositorio no se pueden repetir desde el historial público y no se atribuyen al código actual. Sus notas internas se conservan localmente, fuera de este árbol.

- **Zoom y teclado en macOS.** En un ensayo anterior, el zoom al 200 % produjo un aumento observable y el ejemplo se completó con teclado. El regreso al 100 % y el bloqueo físico no se pudieron comprobar porque la herramienta de automatización dejó de localizar la ventana.
- **Linux ARM64 en contenedor (Ubuntu 26.04).** Pruebas, Clippy, paquete `deb` con sus dependencias declaradas ([linux-dependencies-51beb26.txt](evidence/linux-dependencies-51beb26.txt)) y lectura de archivos con la red del contenedor deshabilitada. No es un escritorio instalado. Hoy la integración continua ejecuta el control en Ubuntu x64 y ARM64 nativos; el contenedor local no se ha repetido.
- **Cuatro parejas de archivos macOS ↔ Linux ARM64**, en ambos sentidos y dentro de cada sistema ([interop-51beb26.json](evidence/interop-51beb26.json)). Ninguna con Windows.
- **Reconstrucciones.** Dos clones por destino coincidieron en ejecutable y recursos web en macOS ARM64 y en Linux ARM64. Detalle y vigencia en [REPRODUCIBILITY](../REPRODUCIBILITY.md).
- **Rendimiento.** En el mismo equipo, con una revisión anterior y sin otra carga: importación con mediana 78,18 ms y máximo 85,52 ms; verificación con mediana 2,18 ms y máximo 2,40 ms.
- **Sin conexión.** Durante el ejemplo en macOS no se observaron conexiones TCP ni UDP de la aplicación. No se ha repetido ni se ha hecho en Windows o Linux.
- **GitHub Actions.** Hasta el 22 de diciembre las ejecuciones no llegaban a iniciar ningún paso por un bloqueo de facturación de la cuenta. Ya no ocurre: las ejecuciones del 23 de diciembre de la sección anterior sí se ejecutaron.
