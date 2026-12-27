# Resultados de evaluación

Revisado el 27 de diciembre de 2026. Todos los datos de prueba son sintéticos.

Cómo leer este documento:

- Cada resultado dice **qué comando** lo produjo y **dónde** se ejecutó. No se citan revisiones por su huella: se citan comandos, que cualquiera puede repetir sobre la rama principal, y ejecuciones de GitHub Actions por su número.
- «Pendiente» significa que no se ha ejecutado o que no se ha podido comprobar. No hay resultados estimados.
- Lo que se comprobó en fechas anteriores y no se ha repetido está en [Registro histórico](#registro-histórico) y no acredita el código actual.

## Resumen

| Qué                                                            | Estado                                                                                                                                                                                                    |
| -------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Control completo (`sh scripts/check.sh`) en macOS ARM64        | Correcto, ejecutado el 23 de diciembre                                                                                                                                                                    |
| Control completo y empaquetado en los seis destinos de Actions | Correcto en la ejecución 51365580131; en ejecuciones posteriores falla un control en Windows                                                                                                              |
| Una ejecución de Actions completamente en verde                | **Pendiente**: ninguna hasta ahora                                                                                                                                                                        |
| Ensayo cruzado de archivos entre los seis destinos             | **Pendiente**: falló en la única ejecución que llegó a lanzarlo                                                                                                                                           |
| Reconstrucción con dos clones limpios (`npm run rebuild`)      | Ejecutables y recursos web iguales en macOS ARM64, pero la receta termina con error sobre un clon del repositorio público; ver [REPRODUCIBILITY](../REPRODUCIBILITY.md). **Pendiente** en Linux y Windows |
| Release con instaladores y `SHA256SUMS`                        | **Pendiente**: el flujo de publicación no se ha ejecutado nunca                                                                                                                                           |
| Abrir, instalar y usar la aplicación a mano en Windows y Linux | **Pendiente**: ninguna ejecución de [VERIFICACION-MANUAL](VERIFICACION-MANUAL.md)                                                                                                                         |
| Cámara real para el intercambio por códigos                    | **Pendiente** en los tres sistemas                                                                                                                                                                        |
| Prueba con personas no técnicas                                | **Pendiente**: ninguna sesión de [PRUEBA-USUARIOS](PRUEBA-USUARIOS.md)                                                                                                                                    |
| Importación de exportaciones de teléfonos reales               | **Pendiente**: solo muestras sintéticas                                                                                                                                                                   |
| Lector de pantalla, suspensión física del equipo               | **Pendiente**                                                                                                                                                                                             |

## Compilación de Verify para iOS

El 27 de diciembre de 2026, `PATH="$HOME/.cargo/bin:$PATH" sh scripts/ios.sh --core` compiló el núcleo para iPhone ARM64 y simulador ARM64/x86_64; comprobó siete funciones exportadas por cada segmento. `xcrun swift-format lint --strict --recursive mobile/ios` no informó problemas y `xcodebuild build-for-testing -project mobile/ios/SealedLinesVerify.xcodeproj -scheme SealedLinesVerify -destination 'generic/platform=iOS Simulator' -derivedDataPath target/ios/DerivedData CODE_SIGNING_ALLOWED=NO` terminó con `TEST BUILD SUCCEEDED`. Este último comando compiló la aplicación y sus pruebas, pero no las ejecutó en un simulador. La ejecución con simulador sigue pendiente.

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

Estado comprobado el 23 de diciembre de 2026 con `gh run view`:

| Ejecución   | Control y paquete en los seis destinos                                              | Inventario | Ensayo cruzado    |
| ----------- | ----------------------------------------------------------------------------------- | ---------- | ----------------- |
| 51365580131 | Correcto en los seis                                                                | Correcto   | Falla en los seis |
| 51375189830 | Correcto en Ubuntu y macOS; falla `check.sh` en los dos Windows                     | Correcto   | No se lanza       |
| 51390314087 | Correcto en Ubuntu y macOS; falla `check.sh` en los dos Windows                     | Correcto   | No se lanza       |
| 51397437976 | Correcto en Ubuntu, Windows ARM64 y macOS Intel; falla en Windows x64 y macOS ARM64 | Correcto   | No se lanza       |
| 51410663936 | Correcto en Ubuntu y macOS; falla `check.sh` en los dos Windows                     | Correcto   | No se lanza       |

Lo que esto acredita y lo que no:

- En la ejecución 51365580131 los seis destinos pasaron el control completo y generaron su paquete. Es la única evidencia de que el instalador NSIS se llega a construir.
- En la ejecución 51410663936, las pruebas Rust pasan en Windows x64 (197 correctas) y lo que falla es la medida de arquitectura: `scripts/architecture.sh` no reconoce las rutas con barra invertida y cuenta tres archivos como incumplimiento. Es un fallo del control en Windows, no de una prueba del producto. La medida se ha reescrito después en módulos JavaScript que trabajan con rutas POSIX y leen también la forma en que cargo las escribe en Windows ([decisión 0028](decisions/0028-medida-de-arquitectura-en-modulos.md)); **falta verlo pasar en un ejecutor Windows**. Mientras falle, el paso de empaquetado de Windows no se ejecuta.
- No se ha investigado la causa del fallo de macOS ARM64 en la ejecución 51397437976; el mismo destino pasó en la anterior y en la siguiente.
- **Ninguna ejecución ha terminado completamente en verde.**
- **El ensayo cruzado no ha pasado nunca en Actions.** En las ejecuciones anteriores a 51365580131 se omitía porque algún destino fallaba antes; en esa falló en los seis. Después se cambió la prueba para exigir los seis emisores, y ese cambio no se ha visto pasar todavía. Las parejas emisor → receptor entre sistemas distintos siguen sin acreditar con el código actual.
- Los paquetes de estas ejecuciones no se conservan como descargas: Actions guarda siete días los informes de construcción y el inventario, no los instaladores.

## Publicación

- `gh release list` no devuelve ninguna release y el repositorio no tiene etiquetas.
- El flujo [release.yml](../.github/workflows/release.yml) (publicación por etiqueta `vX.Y.Z` con `SHA256SUMS`) **no se ha ejecutado nunca**. No hay evidencia de que funcione. Además, `npm run package` termina hoy con error sobre un clon recién hecho (ver [REPRODUCIBILITY](../REPRODUCIBILITY.md)), que es el caso de ese flujo.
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
2. **Reconstrucción.** Hacer que `npm run rebuild` y `npm run package` terminen sin error sobre un clon recién hecho del repositorio público, y repetir la reconstrucción en los tres sistemas. Ver [REPRODUCIBILITY](../REPRODUCIBILITY.md).
3. **Windows en verde** en la integración continua, y con ello el ensayo cruzado entre los seis destinos.
4. **Uso real** en Windows, en un escritorio Linux y en macOS: instalación desde el paquete, selectores nativos, portales y logind en Linux, WebView2 en Windows, cámara. Lista en [VERIFICACION-MANUAL](VERIFICACION-MANUAL.md).
5. **Personas no técnicas.** Ninguna sesión. Guion en [PRUEBA-USUARIOS](PRUEBA-USUARIOS.md).
6. **Exportaciones de teléfonos reales** con contenido ficticio, para Android, iPhone y Telegram Desktop.
7. **Lector de pantalla** (Narrador, Orca, VoiceOver) y **suspensión física** del equipo en los tres sistemas.
8. **Bibliotecas nativas.** La diferencia de versión de SQLCipher y OpenSSL integrados sigue abierta en la [decisión 0005](decisions/0005-motor-sqlcipher.md). El inventario automático no sustituye una revisión de redistribución (componentes MPL, términos de los SDK y del instalador de WebView2).

Mientras estos puntos sigan abiertos, se recomienda usar solo conversaciones ficticias.

## Registro histórico

Lo que sigue se ejecutó el 21 y el 22 de diciembre de 2026 sobre revisiones anteriores a la publicación del repositorio. Esas revisiones **no forman parte del historial público** y no se pueden obtener clonándolo, así que estos resultados no se pueden repetir tal cual ni se atribuyen al código actual. Los informes originales se conservan en [evidence/](evidence/) con el nombre de la revisión a la que pertenecen.

- **Recorrido nativo con archivos en macOS ARM64.** Con una compilación de ensayo (nombre, identificador y carpeta de datos propios), la fuente importó el TXT ficticio de Android con el selector nativo, entregó solo el 03 y guardó la entrega; el visor la abrió en su almacén, pidió el 02 y, tras reiniciar la aplicación, la fuente autorizó la ampliación con el mismo recibo; el visor la incorporó y reabrirla respondió «Ya se había comprobado». Huellas de los tres archivos en [native-files-8619ed3.json](evidence/native-files-8619ed3.json). Desde entonces han cambiado la interfaz, el contrato entre núcleo e interfaz y la arquitectura: **el recorrido no se ha repetido** con el código actual.
- **Zoom y teclado en macOS.** En un ensayo anterior, el zoom al 200 % produjo un aumento observable y el ejemplo se completó con teclado. El regreso al 100 % y el bloqueo físico no se pudieron comprobar porque la herramienta de automatización dejó de localizar la ventana.
- **Linux ARM64 en contenedor (Ubuntu 26.04).** Pruebas, Clippy, paquete `deb` con sus dependencias declaradas ([linux-dependencies-51beb26.txt](evidence/linux-dependencies-51beb26.txt)) y lectura de archivos con la red del contenedor deshabilitada. No es un escritorio instalado. Hoy la integración continua ejecuta el control en Ubuntu x64 y ARM64 nativos; el contenedor local no se ha repetido.
- **Cuatro parejas de archivos macOS ↔ Linux ARM64**, en ambos sentidos y dentro de cada sistema ([interop-51beb26.json](evidence/interop-51beb26.json)). Ninguna con Windows.
- **Reconstrucciones.** Dos clones por destino coincidieron en ejecutable y recursos web en macOS ARM64 y en Linux ARM64. Detalle y vigencia en [REPRODUCIBILITY](../REPRODUCIBILITY.md).
- **Rendimiento.** En el mismo equipo, con una revisión anterior y sin otra carga: importación con mediana 78,18 ms y máximo 85,52 ms; verificación con mediana 2,18 ms y máximo 2,40 ms.
- **Sin conexión.** Durante el ejemplo en macOS no se observaron conexiones TCP ni UDP de la aplicación. No se ha repetido ni se ha hecho en Windows o Linux.
- **GitHub Actions.** Hasta el 22 de diciembre las ejecuciones no llegaban a iniciar ningún paso por un bloqueo de facturación de la cuenta. Ya no ocurre: las ejecuciones del 23 de diciembre de la sección anterior sí se ejecutaron.
