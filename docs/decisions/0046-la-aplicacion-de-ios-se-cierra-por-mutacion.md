# 0046 · La aplicación de iOS se cierra por mutación de todas sus fuentes, no por la lista de cada auditoría

Fecha: 25 de diciembre de 2026.

## Contexto

La aplicación de iOS (`mobile/ios`, [decisión 0040](0040-verificador-ios.md)) lleva tres auditorías seguidas con 10 en arquitectura y 9 o 9,5 en código. Ninguna encontró un defecto del producto. Las tres encontraron lo mismo: líneas que se pueden borrar o cambiar sin que falle ninguna prueba. Cada auditor las busca a mano, sobre una muestra, y cada ronda se cerró su lista. La duodécima (`planning/AUDITORIA-12-IOS.md`) trae otra, con cinco menores.

La decimotercera (`planning/AUDITORIA-13-IOS.md`) auditó esta misma decisión y encontró que afirmaba de más: tres comportamientos que no eran cosméticos estaban justificados en bloque como «vistas declarativas», y lo que se daba por cobertura (capturas y verificación manual) no los cubría. Lo que sigue está corregido tras ella; las cifras de cada ronda están en «Resultado».

Es el mismo bucle del que salió Rust en la [decisión 0044](0044-los-rechazos-se-miden-por-mutacion.md): el fallo no está en las listas sino en el criterio de cierre. Una muestra no converge.

## Decisión

### 1. El criterio de cierre es la mutación de todas las fuentes

Una línea de `mobile/ios/SealedLinesVerify/**/*.swift` está cerrada cuando cambiarla hace fallar una prueba, o cuando consta aquí por qué no puede fallar ninguna. Se miden las 42 fuentes de producción, no una muestra.

No es parte de `scripts/check.sh` ni de `scripts/ios.sh`: una pasada completa son horas de simulador. Se repite al cerrar una auditoría o al tocar código de la aplicación.

### 2. Cómo se mide

No hay herramienta de mutación para Swift entre las de Apple, y el proyecto no añade dependencias de terceros. El mutador es propio, en Node, sin dependencias, y vive fuera del repositorio (abajo, «Dónde están los guiones»).

**Qué se muta.** La fuente se lee en piezas (palabras, números, textos, operadores y signos, con el espacio que las rodea) y en bloques. Diez operadores:

| Operador | Mutación                                                                                                                                                                          |
| -------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `stmt`   | Cada sentencia que no es una declaración ni una orden de control, borrada. En un cuerpo de `ViewBuilder` es quitar una vista                                                      |
| `for`    | Cada bucle `for`, borrado                                                                                                                                                         |
| `cond`   | Cada cláusula booleana de la condición de un `if`, un `guard` o un `while`: forzada a verdadero (es borrarla), forzada a falso y negada                                           |
| `whole`  | La condición entera forzada a falso cuando lleva una cláusula que no es booleana (`if let`, `guard let`, `case`)                                                                  |
| `logic`  | Cada `&&` y cada `\|\|`: sin la cláusula izquierda, sin la derecha y cambiado por el otro                                                                                         |
| `cmp`    | `==` por `!=` y al revés; `<`, `<=`, `>` y `>=`, cada uno por su vecino de borde y por el opuesto                                                                                 |
| `not`    | Cada `!` de negación, quitado                                                                                                                                                     |
| `const`  | Cada literal entero, más uno y menos uno                                                                                                                                          |
| `ret`    | Lo que devuelve cada `return`, y cada cuerpo de una sola expresión, sustituido según el tipo declarado: `true` y `false`; `0` y `1`; `""` y otro texto; `nil`; la colección vacía |
| `arith`  | `+` por `-`, `*` por `/` y sus formas con asignación                                                                                                                              |

**Mutación por esquema.** Compilar y lanzar la aplicación por cada mutante no es viable. Todos los mutantes van a la vez en una copia del árbol, cada uno tras un interruptor que la aplicación lee de un archivo al arrancar:

- una sentencia `s` pasa a `if slOn(n) { s }`;
- una cláusula `c` pasa a `(slB(n, 3) ? true : activo == n + 1 ? false : (activo == n + 2) != (c))`, que no la evalúa cuando el mutante la borra;
- un operador pasa a ser un operador propio, uno por punto de mutación, con la misma precedencia y un cuerpo que elige: así no hace falta saber dónde acaban sus operandos;
- un literal `k` pasa a `slK(n, k)` y un valor devuelto `v` a `(slB(n, 2) ? otro : (v))`.

Ninguna edición añade ni quita líneas, así que la línea de un error del compilador es la de la fuente. La copia se compila una vez (`xcodebuild build-for-testing`) y las pruebas se pasan una vez por mutante (`xcodebuild test-without-building -xctestrun`), en varios simuladores propios a la vez. En cuanto una prueba falla, el mutante está muerto y la ejecución se corta.

**Qué compila.** Antes de construir, el esquema se compila con `swiftc -emit-sil` hasta los diagnósticos de flujo (un `return` que falta no es un error de tipos). Un error señala a los puntos de su línea, que se apartan; después se recuperan por grupos que no comparten línea, y cada uno de los que siguen rechazados se compila solo. Los que el esquema no admite se comprueban en **forma directa**, con el texto que escribiría una persona: si así tampoco compilan, constan como «no compilan»; si compilan, se construye la aplicación con ese único mutante y se prueba.

**Qué se ejecuta.** Una pasada sin ningún mutante activo anota por qué puntos pasan las pruebas. Un mutante por cuyo punto no pasa ninguna sobrevive sin lanzarlo; son los «sin ejecutar».

**Cómo se validó**, antes de fiarse de un solo número:

- _El esquema sin mutante activo pasa todas las pruebas._ Es la condición para empezar: la primera copia no la cumplía (le faltaban los ejemplos de fuera de `mobile/ios`) y el guion se negó a medir.
- _Control negativo:_ `Domain/BoundaryCode.swift`, `==` por `!=` en el código del rechazo. Muere por `boundaryFailureEndsTheReadingWithTheRejectionOfTheCore` y `boundaryFailureOfAComparisonIsAFailureNeverAMatch`.
- _Controles positivos:_ los dos que el auditor dio por supervivientes leyendo el código, quitar `feed.stop()` de `DeviceCamera.stop()` y quitar `titleTextAttributesTransformer` del botón. Sobreviven.
- _El binario probado es el del mutante._ La aplicación anota en un archivo, por simulador, la marca de la compilación del esquema, el mutante que ha leído y, la primera vez que pasa por él, que ha pasado. Un resultado solo vale si la marca y el mutante leídos son los pedidos; si no, se repite. No hubo ninguno sin medir.
- _Esquema contra forma directa._ Tres mutantes medidos de las dos maneras, con una compilación entera para cada uno en la directa: los dos supervivientes sobreviven y el muerto muere, por las mismas pruebas.
- _Los «sin ejecutar» sobreviven de verdad:_ ocho de ellos, uno por zona (la cámara, el núcleo sin bytes, los colores, el selector de idioma, el gesto de «atrás», el anuncio y el «Abrir con»), lanzados de todos modos. Los ocho sobreviven y ninguno anota que la aplicación haya pasado por él.

### 3. Qué se hace con un superviviente

Una de tres cosas, y ninguna más: una prueba que lo mata; el código sobra y se borra; o es equivalente y se justifica aquí, uno a uno. Las vistas declarativas de SwiftUI pueden justificarse en bloque cuando el mutante solo cambia lo que se ve, diciendo qué lo cubre y qué no.

## Resultado

«Antes» es `4bffc085`, el commit que auditó la duodécima. «Después» es `a72b77c7`.

| Capa           |         | Mutantes | Muertos | Supervivientes | de ellos, sin ejecutar | No compilan |
| -------------- | ------- | -------- | ------- | -------------- | ---------------------- | ----------- |
| `Domain`       | antes   | 281      | 230     | 28             | 0                      | 23          |
|                | después | 273      | 250     | 0              | 0                      | 23          |
| `Presentation` | antes   | 550      | 398     | 36             | 0                      | 116         |
|                | después | 518      | 400     | 2              | 0                      | 116         |
| `Platform`     | antes   | 292      | 144     | 98             | 69                     | 50          |
|                | después | 279      | 144     | 84             | 68                     | 51          |
| `UI`           | antes   | 402      | 112     | 264            | 40                     | 26          |
|                | después | 397      | 258     | 113            | 3                      | 26          |
| `App`          | antes   | 55       | 43      | 8              | 1                      | 4           |
|                | después | 55       | 49      | 2              | 1                      | 4           |
| **Total**      | antes   | 1580     | 927     | 434            | 110                    | 219         |
|                | después | 1522     | 1101    | 201            | 72                     | 220         |

Por operador, después:

| Operador | Mutantes | Muertos | Supervivientes | No compilan |
| -------- | -------- | ------- | -------------- | ----------- |
| `stmt`   | 565      | 295     | 74             | 196         |
| `const`  | 294      | 222     | 72             | 0           |
| `cond`   | 249      | 216     | 33             | 0           |
| `ret`    | 141      | 131     | 10             | 0           |
| `cmp`    | 87       | 83      | 4              | 0           |
| `arith`  | 65       | 39      | 2              | 24          |
| `logic`  | 51       | 51      | 0              | 0           |
| `whole`  | 40       | 34      | 6              | 0           |
| `not`    | 21       | 21      | 0              | 0           |
| `for`    | 9        | 9       | 0              | 0           |

Hay menos mutantes después porque hay menos código que mutar. Ningún mutante quedó sin medir. Uno muere por agotar el plazo: deja en un bucle sin fin el relleno de huecos.

Cómo se llegó a «después»: tres pasadas. La primera, entera, sobre `4bffc085`. La segunda, sobre el código ya corregido, midió de nuevo todas las fuentes que habían cambiado (catorce), todos los supervivientes y los mutantes cuya única prueba registrada se había retirado; los demás heredaron su muerte de la primera, porque su fuente es idéntica y la prueba que falló sigue ahí. La tercera, sobre el código final (una fuente más cambiada), hizo lo mismo respecto de la segunda, y después volvió a lanzar todos sus supervivientes con las últimas pruebas. Las muertes heredadas son 1027 de las 1101.

### Decimotercera auditoría

«Antes» es `a72b77c7`, lo que la decimotercera auditó. «Después» es `ed8ce90b`.

| Capa           |         | Mutantes | Muertos | Supervivientes | de ellos, sin ejecutar | No compilan |
| -------------- | ------- | -------- | ------- | -------------- | ---------------------- | ----------- |
| `Domain`       | antes   | 273      | 250     | 0              | 0                      | 23          |
|                | después | 273      | 250     | 0              | 0                      | 23          |
| `Presentation` | antes   | 518      | 400     | 2              | 0                      | 116         |
|                | después | 518      | 401     | 1              | 0                      | 116         |
| `Platform`     | antes   | 279      | 144     | 84             | 68                     | 51          |
|                | después | 276      | 172     | 51             | 35                     | 53          |
| `UI`           | antes   | 397      | 258     | 113            | 3                      | 26          |
|                | después | 408      | 306     | 76             | 4                      | 26          |
| `App`          | antes   | 55       | 49      | 2              | 1                      | 4           |
|                | después | 55       | 49      | 2              | 1                      | 4           |
| **Total**      | antes   | 1522     | 1101    | 201            | 72                     | 220         |
|                | después | 1530     | 1178    | 130            | 40                     | 222         |

Por operador, después:

| Operador | Mutantes | Muertos | Supervivientes | No compilan |
| -------- | -------- | ------- | -------------- | ----------- |
| `stmt`   | 570      | 344     | 28             | 198         |
| `const`  | 294      | 226     | 68             | 0           |
| `cond`   | 252      | 234     | 18             | 0           |
| `ret`    | 141      | 135     | 6              | 0           |
| `cmp`    | 87       | 83      | 4              | 0           |
| `arith`  | 65       | 39      | 2              | 24          |
| `logic`  | 51       | 51      | 0              | 0           |
| `whole`  | 40       | 36      | 4              | 0           |
| `not`    | 21       | 21      | 0              | 0           |
| `for`    | 9        | 9       | 0              | 0           |

Cómo se midió, y sus límites:

- **Una pasada, no entera.** Se midieron de nuevo las cinco fuentes que cambiaron (`Report`, `CoreEngine`, `DeviceCamera`, `HomeView` y `ResultView`), todos los supervivientes de la ronda anterior y los mutantes cuya única prueba registrada se retiró o cambió de nombre. Los demás, 969 de los 1178 muertos, heredan su muerte de la ronda anterior: su fuente es idéntica y la prueba que falló sigue existiendo. No se volvió a lanzar ninguno de esos 969.
- **En serie y en otro sistema.** Las rondas anteriores se midieron en iOS 27.0 con seis simuladores a la vez. Esta se midió en un solo simulador (iPhone 17 Pro, iOS 26.5), mutante a mutante: seis simuladores ocupaban más memoria de la que la máquina puede dar, y tras un reinicio el sistema dejó de poder crear simuladores de iOS 27.0. La compilación del esquema y la pasada sin mutante (qué puntos alcanzan las pruebas) sí se hicieron en iOS 27.0, antes del reinicio. Las 348 pruebas pasan en los dos sistemas.
- **Los plazos agotados se midieron otra vez.** En iOS 26.5 una prueba que ya existía, `screenOfTheRealApplicationCopiesToThePasteboardOfTheSystem`, se queda a veces esperando al portapapeles del simulador. Le ocurrió a 34 de las 297 ejecuciones, que constaban como «muerto por plazo» sin que ninguna prueba hubiera fallado. Las 34 se repitieron, hasta tres veces: 16 mueren por una prueba que falla, 16 sobreviven y 2 agotan el plazo las tres veces con el mutante alcanzado. Esos dos mueren de verdad: uno deja en un bucle sin fin el relleno de huecos (`Format.swift:16`) y el otro divide por cero (`CaptureSize.swift:38` sin `height > 0`). Sin la repetición, la tabla habría dado 16 supervivientes de menos.
- Ningún mutante quedó sin medir. Dos que el esquema no admite y sí compilan en forma directa se construyeron y probaron solos; los dos mueren.

## Lo que encontró

La primera pasada, sobre `4bffc085` (el commit de la auditoría), dejó 434 supervivientes. Por lo que eran:

**Defectos del producto, dos.** Ninguna auditoría los había visto, porque no estaban en ninguna muestra:

- _El título de un botón se salía del botón._ Con el tamaño de letra de accesibilidad mayor, un título que no cabía en una línea medía más que su botón: `sizeThatFits` pedía el alto con `systemLayoutSizeFitting`, que lo da para una sola línea. «Leer códigos con la cámara» ocupa tres líneas a ese tamaño en un iPhone. Ahora el alto lo da `UIButton.sizeThatFits` para el ancho que tiene, las líneas van centradas y la letra se pide para el tamaño de la vista (`compatibleWith:`), con el botón repintándose al cambiarlo con la pantalla abierta. Apareció al escribir la prueba del menor 2, que mataba al mutante de `sizeThatFits`.
- _Copiar la luminancia escribía por punteros._ Empezar una fila antes (`0..<height` por `-1..<height`) escribía fuera del búfer sin cambiar el resultado, y por eso sobrevivía. No era un defecto en ejecución, pero ninguna prueba podía distinguir la copia correcta de una que corrompe la memoria. Ahora cada fila se añade al final de un `Data`: una de más cambia el tamaño y la prueba falla.

**Rechazos que nadie probaba.** Un cotejo con un campo de más; un código de carácter señalado sin el `+` o con la primera cifra mal; un progreso de lectura sin tramas o con todas; un enlace simbólico entregado como documento (no se sigue); una dirección remota cuya ruta coincide con la de una copia (no es una copia); el progreso de una lectura que llega cuando ya se ha empezado otra.

**Valores publicados que solo se usaban por su nombre.** Los cuatro tamaños de la cámara y sus píxeles, los ceros de las respuestas de la lectura que no llevan progreso, el recuento de posiciones a la vista y privadas (los ejemplos tenían una sola a la vista y «devuelve 1» sobrevivía), el contador de peticiones, los colores propios en claro y en oscuro, el alto mínimo de un botón y el ancho de lectura. Los colores se afirman además por su contraste: 4,5 o más para el texto sobre cada uno.

**Cableado de la raíz de composición.** La cámara que se suelta (menor 1), las copias del buzón de entrada de la aplicación de verdad y la escena que se conecta ya grabándose (menor 3), la escena que conecta el sistema, que cada estado nuevo toma el núcleo, que una escena cerrada no abre lo que le entreguen, que dejar de grabar no quita el teclado y que solo se rechaza el teclado de otra aplicación.

**Lo que hacen las piezas de UIKit.** Del campo de la referencia y del texto revelado solo se afirmaba lo que toca a la privacidad. Ahora también el teclado, la letra y su escala, los márgenes, las prioridades de tamaño, que el cursor y la selección no se mueven al repintar, que «Hecho» guarda el teclado y que el campo y el botón siguen a la vista que los pinta. De los botones, los colores, el tamaño y el ancho. Del inicio, que enseña que trabaja solo mientras lo hace y que ofrece los idiomas.

**Lo que se borra en lugar de probarse.** Código que no decidía nada:

| Dónde                                                           | Qué sobraba                                                                                                                                                                                                                                                                                                                          |
| --------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `Domain/BoundaryCode.swift`                                     | Volver a leer que la respuesta es un rechazo: es por lo que la llaman sus dos únicos usos                                                                                                                                                                                                                                            |
| `Domain/Fields.swift`                                           | Descartar un `NSNumber` antes de leer un texto: Swift no convierte un número ni un booleano de JSON a `String`                                                                                                                                                                                                                       |
| `Presentation/Presenter.swift`                                  | `event.status == .complete` junto a un veredicto que solo trae el envío completo; `state.verified` junto a una referencia escrita que solo existe con una entrega comprobada; el `-1` inicial de la lectura terminada, ahora un opcional                                                                                             |
| `Presentation/ViewState.swift`                                  | `screen == .result` en `verified`: solo esa pantalla lleva veredicto                                                                                                                                                                                                                                                                 |
| `Presentation/CameraGate.swift`                                 | El `0` inicial del identificador de la lectura con cámara, que nadie leía antes de encenderla: ahora es un opcional y sustituye además al booleano                                                                                                                                                                                   |
| `Presentation/Format.swift`                                     | `!digits.isEmpty` y la comprobación de cifra ASCII: `Int` ya rechaza la cadena vacía y las cifras que no lo son                                                                                                                                                                                                                      |
| `Presentation/Languages.swift`                                  | Excluir el valenciano de una búsqueda por el primer tramo de la etiqueta, que no puede coincidir con `ca-ES-valencia`                                                                                                                                                                                                                |
| `Platform/FileSource.swift`                                     | El máximo comprobado dos veces en el bucle de lectura                                                                                                                                                                                                                                                                                |
| `Platform/DeviceCamera.swift`                                   | `if session.isRunning` antes de parar y la configuración agrupada al vaciar la sesión                                                                                                                                                                                                                                                |
| `UI/ReferenceField.swift`, `SensitiveText.swift`, `Theme.swift` | Cinco valores que eran los de la plataforma por omisión (`textContentType = nil`, `isSelectable`, `dataDetectorTypes`, el párrafo natural, `titleAlignment`) y el destino de lo copiado reasignado en cada repintado. Una prueba afirma ahora el valor por omisión del que depende la privacidad (`dataDetectorTypes` vacío)         |
| `Presentation/TextKey.swift`                                    | `TextKey.plurals` (menor 5), que solo usaban las pruebas                                                                                                                                                                                                                                                                             |
| `Platform/CoreEngine.swift` (decimotercera, menor 2)            | La rama que daba al núcleo un byte de relleno cuando un `Data` vacío no tiene dirección. La cabecera de C admite un puntero nulo con longitud cero (`sealedlines.h`) y el núcleo lo prueba (`null_pointer_without_length_is_an_empty_input`): el puntero se pasa tal cual. La ronda anterior la conservó con una justificación falsa |
| `Platform/DeviceCamera.swift` (decimotercera)                   | `alwaysDiscardsLateVideoFrames = true`, que es el valor por omisión de la salida. La prueba del encendido afirma ese valor                                                                                                                                                                                                           |

## Supervivientes

Ciento treinta. Están todos abajo, por grupos, con lo que los cubre y lo que no. Todos los de `Domain` están muertos, y de la lógica de `Presentation` queda uno.

La versión anterior de esta sección decía que ninguno decidía «lo que la aplicación dice de una entrega». No era verdad: entre los 61 del bloque de vistas declarativas estaban el título, la explicación, el icono y el código del veredicto, la tapa de privacidad pintada y el progreso de la lectura con su anuncio. Ahora mueren (abajo, «Lo que la decimotercera auditoría sacó del bloque»).

### Lo que necesita una cámara (34, sin ejecutar)

El simulador no tiene cámara: `AVCaptureDevice.default` devuelve `nil`. **Ninguno de estos 34 se ha ejecutado nunca en ningún sitio.** No están justificados: están sin comprobar.

| Dónde                               | Mutantes | Qué es                                                                                                                                                                          |
| ----------------------------------- | -------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Platform/DeviceCamera.swift:58-62` | 2        | `DeviceCamera.start` con un dispositivo: crear la entrada de esa cámara (`AVCaptureDeviceInput`) y dársela a la sesión. Sin dispositivo sí se prueba                            |
| `:178-195`                          | 15       | El enfoque, que es del dispositivo: sacar la cámara de la entrada, `focusNear`, el cerrojo, el enfoque continuo y la restricción a lo cercano                                   |
| `:222-223`                          | 2        | `captureOutput`, que el sistema llama con cada imagen. Lo que hace con ella (`deliver`) sí se prueba, con imágenes escritas a mano                                              |
| `:262-297`                          | 12       | `CameraPreviewView`: la capa de vista previa, su sesión, el giro al cambiar el ángulo y `supports(rotation:)` de la conexión de verdad. El giro en sí (`PreviewTurn`) se prueba |
| `:308-310`                          | 3        | `SystemCameraAccess.request`: la pregunta del sistema. Lo que se hace con la respuesta (`ScanRequest`) se prueba                                                                |

Eran 63. Los otros 29 no necesitaban una cámara sino una entrada (decimotercera auditoría, menor 1): `CaptureFeed.start` recibe ahora quien hace la entrada, y con una de metadatos, que el simulador sí deja añadir, se ejecuta y se afirma todo lo que la sesión hace al configurarse y encenderse. En particular, que sin entrada, sin tamaño o sin salida la lectura termina con su aviso en lugar de esperar para siempre, y que las imágenes salen por la cola del núcleo, que es de lo que depende que `CoreWorker.finishedScan` solo se toque en ella.

Lo que queda está en `docs/VERIFICACION-MANUAL.md`, sección 10, **que no tiene ninguna ejecución registrada**.

### Platform, ejecutados (16)

| Mutante                                                                               | Motivo                                                                                                                                                                                                                      |
| ------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `DeviceCamera.swift:43`, `back()` → `nil`                                             | Equivalente en el simulador: ya devuelve `nil`. `readingOfADeviceWithoutACameraHasNoPreview` afirma precisamente eso                                                                                                        |
| `:54`, `makePreview()` → `nil`                                                        | Lo mismo: sin dispositivo no hay vista previa                                                                                                                                                                               |
| `:233`, sin `CVPixelBufferUnlockBaseAddress`                                          | No se observa desde fuera: el búfer queda bloqueado para lectura y se libera igual. Sería una fuga del cerrojo, no un resultado distinto                                                                                    |
| `:240`, plano `0` → `1` al pedir los bytes por fila                                   | Equivalente en el formato que se pide a la cámara (420 de dos planos): la fila de crominancia mide lo mismo que la de luminancia. Se mataría con un búfer de filas distintas por plano, que ese formato no da               |
| `CoreEngine.swift:54`, sin `sealedlines_string_free`                                  | Una fuga de memoria del lado del núcleo. El texto ya está copiado; ninguna prueba puede ver que no se liberó. No se midió con saneadores                                                                                    |
| `FileSource.swift:13`, `64 * 1024` ± 1 (4)                                            | Equivalentes: es el tamaño de cada lectura parcial, y el resultado es el mismo con cualquier tamaño                                                                                                                         |
| `:25-26`, `if scoped`, sus tres variantes y `stopAccessingSecurityScopedResource` (4) | Los archivos de las pruebas no son de ámbito de seguridad: `startAccessing…` devuelve `false` y soltarlo o no es lo mismo. Hace falta un documento de otro proveedor (Archivos, iCloud): sin comprobar, sección 10          |
| `:49`, sin `handle.close()`                                                           | El descriptor se cierra al soltar el `FileHandle`. Cerrarlo antes es higiene, no resultado                                                                                                                                  |
| `:53`, `!chunk.isEmpty` → verdadero                                                   | Equivalente en este sistema: al acabarse el archivo y al pedir cero bytes, `read(upToCount:)` devuelve `nil`. La documentación no lo promete; si un día devolviera datos vacíos, sin esta cláusula la lectura no terminaría |
| `Luma.swift:19`, `width * height` → `/`                                               | Equivalente: es la capacidad reservada del resultado, no su tamaño                                                                                                                                                          |

Y uno sin ejecutar, fuera de la cámara:

| Mutante                                                     | Motivo                                                                                                |
| ----------------------------------------------------------- | ----------------------------------------------------------------------------------------------------- |
| `FileSource.swift:35`, el error del coordinador de archivos | Lo da un proveedor de documentos que falla; con archivos locales no ocurre. Sin comprobar, sección 10 |

### Presentation (1)

| Mutante                                                                 | Motivo                                                                                                                                                                                                                                                                         |
| ----------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `Presenter.swift:192`, `state.screen == .scan` → verdadero en `scanned` | Con la petición vigente, el estado es el de esa lectura o su veredicto, y tras el veredicto `CoreWorker` no deja pasar más imágenes (`finishedScan`). No se alcanza sin romper esa otra regla. Se conserva: es lo que impide que un progreso atrasado sustituya a un veredicto |

`Presenter.swift:207` (`current(ticket)` en `compared`) constaba aquí como imposible de probar. Se podía, con dos pantallas sobre la misma sesión (decimotercera auditoría, menor 3): `comparisonAnsweredAfterTheSuccessorAskedIsNotShownOnTheReplacedScreen` lo mata.

### App (2)

| Mutante                                           | Motivo                                                                                                          |
| ------------------------------------------------- | --------------------------------------------------------------------------------------------------------------- |
| `SceneDelegate.swift:119`, `.alert + 1` → `+ 2`   | Equivalente: la tapa va por encima de las alertas con cualquiera de los dos. `+ 0` y `- 1` mueren               |
| `:50`, `scene(_:openURLContexts:)` (sin ejecutar) | El sistema no deja crear un `UIOpenURLContext` (0040). Lo que hace con las direcciones, `opened(_:)`, se prueba |

### UI: equivalentes y lo que no se puede observar (48)

| Mutante                                                                                       | Motivo                                                                                                                                                                                                                           |
| --------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Theme.swift:12-27`, componentes de los colores (31)                                          | Equivalentes: `± 1` en el divisor `255`, en un canal a cero o en la opacidad `1` da el mismo color de 8 bits, que es lo que afirma `ownColoursAreTheDecidedOnesAndTheirTextCanBeRead`. Cambiar el numerador de un canal sí muere |
| `Theme.swift:123` y `SensitiveText.swift:58`, `width.isFinite`, `width > 0` y sus bordes (10) | Defensa ante propuestas de tamaño degeneradas (ancho infinito, cero o negativo), que las pantallas de la aplicación no hacen. Quitar el `guard` entero, o devolver `nil`, sí muere                                               |
| `Theme.swift:148`, `turn = 0` por omisión en `StatusText` (2)                                 | Equivalente: quien no da `turn` no lo cambia nunca, y solo importa que cambie                                                                                                                                                    |
| `SensitiveText.swift:114`, selección sin rango (sin ejecutar)                                 | `UITextView` siempre tiene un rango seleccionado, aunque sea vacío                                                                                                                                                               |
| `RootView.swift:36`, `ScreenChanged().post()`; `Voice.swift:21` y `:30`, el anuncio (3)       | Avisos al lector de pantalla de verdad: solo se oyen con VoiceOver. Qué se anuncia y cuándo se prueba con el anunciador de pega (`\.announce`); que VoiceOver lo diga está sin comprobar, sección 10                             |
| `RootView.swift:28`, el gesto de «atrás» (sin ejecutar)                                       | `accessibilityPerformEscape` no llega a la acción de SwiftUI sin una tecnología de asistencia en marcha. `Shell.back()` se prueba; el gesto, sin comprobar, sección 10                                                           |

Tres que constaban aquí como «no se pudo observar» mueren ahora (decimotercera auditoría, menor 5): `SensitiveText.swift:103` y `:106` (no reescribir el mismo texto) y `ReferenceField.swift:48` (no reescribir el campo). Las pruebas que llevaban su nombre pasaban también sin la comprobación; las nuevas cuentan las escrituras en la propia vista y exigen que no haya ninguna. El `Binding` del selector de idioma (`HomeView.swift`) también muere: la prueba elige un idioma en el menú del selector.

### UI: medidas y un divisor (28)

Lo que queda del bloque de 61 (dos de ellos son de una línea nueva, la del selector de idioma bajo su rótulo). Cada uno cambia en un punto una medida o quita una raya entre posiciones; ninguno quita un texto, un icono ni un fondo.

| Dónde                             | Mutantes | Qué es                                                                                    |
| --------------------------------- | -------- | ----------------------------------------------------------------------------------------- |
| `HomeView.swift:45`, `:50`, `:57` | 6        | `± 1` en el espacio entre el rótulo y el selector de idioma y en su margen superior       |
| `HomeView.swift:73`               | 2        | `± 1` en el alto mínimo del selector de idioma (44)                                       |
| `ResultView.swift:23`, `:31`      | 4        | `± 1` en el margen de «Comprobar otra entrega» y en el espacio entre el icono y el título |
| `ResultView.swift:77`             | 2        | `± 1` en el alto mínimo del campo de la referencia (44)                                   |
| `ResultView.swift:108`, `:122`    | 4        | `± 1` en el espacio y el margen de una posición                                           |
| `ResultView.swift:95`             | 1        | El `Divider` entre posiciones                                                             |
| `ScanView.swift:14`, `:15`, `:57` | 6        | `± 1` en el espacio, el margen y el radio de la imagen de la cámara                       |
| `ScanView.swift:12`               | 1        | `>` → `>=` al decidir si la pantalla está apaisada: solo cambia con una ventana cuadrada  |
| `Theme.swift:45`                  | 2        | `± 1` en el margen superior de un rótulo de sección.                                      |

**No los cubre ninguna prueba automática**, y un punto de diferencia tampoco se ve en una captura. Los dos altos mínimos de 44 son el objetivo táctil: una prueba podría fijarlos y no la hay.

### Lo que la decimotercera auditoría sacó del bloque

Los mutantes del bloque que quitaban algo de la pantalla, y sobrevivían. SwiftUI no deja mirar un `Text` desde fuera, pero sí lo que ha pintado: las pruebas nuevas (`PaintedTests`) pintan la ventana en una imagen (`drawHierarchy`) y afirman lo que el lector de texto del sistema (Vision) lee en ella y de qué color son sus píxeles. Usan los textos de la aplicación en castellano, no el catálogo de prueba.

| Qué                                                                                           | Prueba                                                                           | Qué afirma                                                                                                                                                                                                                   |
| --------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Título, explicación, icono y código del veredicto (`ResultView.swift:15-41`)                  | `verdictIsPaintedWithItsTitleItsExplanationItsIconAndItsCode`, con tres informes | En cada uno se lee su título y su explicación y no los de los otros dos; el código solo en el rechazo; delante del título hay una marca del color de ese veredicto                                                           |
| Referencia, ayuda, rótulos y posiciones de una entrega comprobada (`ResultView.swift:60-116`) | `checkedDeliveryIsPaintedWithItsReferenceAndItsPositions`                        | Se leen la referencia, cómo cotejarla, el resumen y el rótulo de cada posición, revelada y privada                                                                                                                           |
| Textos del inicio y el idioma elegido (`HomeView.swift`)                                      | `homeIsPaintedWithWhatTheCheckProvesAndTheChosenLanguage`                        | Se leen el título, la explicación, lo que la comprobación demuestra y lo que no, y el nombre del idioma                                                                                                                      |
| Progreso de la lectura y su anuncio (`ScanView.swift:20`, `:32-34`)                           | `progressOfTheReadingIsPaintedAndAnnounced`, de pie y apaisada                   | Se lee «Buscando códigos…» y, tras una imagen, «Tramas recibidas: 1 de 8»; cada uno se anuncia una vez, en su idioma, y la misma trama otra vez no se vuelve a anunciar                                                      |
| El sitio de la cámara mientras no hay cámara (`ScanView.swift:52`)                            | `placeOfTheCameraIsBlackWhileThereIsNoCamera`                                    | Más de una quinta parte de la ventana es negra                                                                                                                                                                               |
| La tapa de privacidad (`Theme.swift:191-193`)                                                 | `coverIsPaintedOpaqueInTheColourOfTheBrandWithOnlyTheNameOfTheApplication`       | Todos sus píxeles son opacos, las cuatro esquinas y más del 97 % son del color de la marca, y lo único que se lee es el nombre de la aplicación. El control: con el mismo método, en la ventana que tapa se lee el veredicto |
| `Heading` y `Paragraph` (`Theme.swift:41`, `:54`)                                             | Las anteriores                                                                   | Sin ellos no se lee ningún título ni párrafo                                                                                                                                                                                 |

Límites de estas pruebas, que no son de píxel a píxel: comparan letras y cifras, sin acentos, mayúsculas ni puntuación, porque es lo que un lector de imágenes confunde; no afirman tipo de letra, tamaño ni posición, salvo donde se dice; y el color del icono se acepta con un margen amplio, por el suavizado de sus bordes. Un texto cambiado por otro parecido en la vista no lo distinguirían mejor que `Texts` y `Catalog`, que es donde se decide qué texto va y donde no hay supervivientes.

## Capturas

Las de la ronda anterior no servían de evidencia, y esta decisión las daba como cobertura: las de inicio y veredicto con letra de accesibilidad eran una imagen en blanco, la «clara» y la «oscura» eran el mismo archivo, y las de tamaño normal enseñaban las claves del catálogo de prueba en vez de los textos. Se han rehecho.

Son 106, hechas en el simulador (iPhone 17 Pro, iOS 26.5) con una prueba de usar y tirar que pinta la ventana en una imagen, con los textos de la aplicación en castellano y con el tema y el tamaño de letra puestos en el simulador (`simctl ui`), no forzados en la vista. Una captura por cada tramo que hay que desplazar. Miradas una a una. No se confirman en el repositorio.

| Pantalla                                                  | Claro y oscuro, letra normal | Claro y oscuro, letra de accesibilidad mayor (AX5)                                              |
| --------------------------------------------------------- | ---------------------------- | ----------------------------------------------------------------------------------------------- |
| Inicio, y con el aviso de un archivo que no se pudo abrir | Bien                         | Bien tras un arreglo (abajo). Seis tramos                                                       |
| Entrega comprobada, con y sin caracteres señalados        | Bien                         | Bien. La referencia se parte en seis líneas y «comprobada» con guion                            |
| Cotejo que coincide                                       | Bien                         | Bien. El campo enseña el principio de la referencia y puntos suspensivos; se desplaza al editar |
| Rechazo, con su código                                    | Bien                         | Bien. El código se parte («PROTO_FOR-MAT»)                                                      |
| Archivo que no es una entrega inicial                     | Bien                         | Bien                                                                                            |
| Lectura, buscando y con progreso; de pie y apaisada       | Bien                         | Se lee todo, pero la imagen de la cámara queda bajo las instrucciones: hay que desplazar        |
| Tapa de privacidad                                        | Bien                         | Bien                                                                                            |

**Un defecto que las capturas enseñaron y ninguna prueba veía.** Con la letra de accesibilidad mayor, el selector de idioma del inicio compartía línea con su rótulo y el nombre del idioma elegido se partía letra a letra («Ca / stel / lan…»), encima del párrafo anterior. Ahora, con letra de accesibilidad, el selector va debajo del rótulo y el nombre se lee entero; con letra normal siguen en la misma línea. Lo afirma `chosenLanguageIsReadWholeBesideItsLabelOrBelowIt`, con los dos tamaños.

Visto y no cambiado: con letra AX5 la lectura con la cámara enseña primero las instrucciones y la imagen queda fuera de la primera pantalla, de pie y apaisada. Se llega desplazando. Si eso estorba al leer códigos solo se sabe con un teléfono: está en la sección 10.

Lo que una captura no dice: nada de VoiceOver, de la cámara ni del selector de documentos del sistema; y lo que se ve en un iPhone, que no es un simulador. La sección 10 de `docs/VERIFICACION-MANUAL.md` sigue sin ninguna ejecución registrada.

De la ronda anterior se conserva lo medido entonces sobre los botones, que no se ha repetido: el título de varias líneas queda dentro del botón, y el contraste de su texto es 8,2 en claro y 5,1 en oscuro en el principal, y 6,1 y 8,0 en el secundario.

## Lo que no se ha mutado

- Las pruebas (`SealedLinesVerifyTests`) y los recursos: catálogos de texto, `Info.plist`, `PrivacyInfo.xcprivacy`. Los catálogos los comprueba `scripts/ios-strings.mjs` contra Android.
- Dentro de una fuente: los textos, con el código de sus interpolaciones; los literales con decimales; las declaraciones (`let`, `var`) como sentencias, aunque sus operadores y constantes sí se mutan; `return` sin valor, `throw`, `break` y `continue`; la condición de un operador ternario como un todo; los patrones de un `switch` y el orden de sus casos; `??`; los rangos; los argumentos de los atributos y de `#available`; las sentencias dentro de `defer` se mutan, el `defer` no.
- `ret` solo sustituye tipos con un valor evidente. Una función que devuelve un tipo propio (`Report`, `Verdict`, `Phrase`) no tiene sustituto: la cubren los demás operadores sobre su cuerpo.
- Tres fuentes no dan ningún mutante porque solo declaran: `Presentation/Camera.swift`, `Clipboard.swift` y `TextKey.swift`.
- Los mutantes que no compilan no dicen nada de las pruebas. Son sobre todo sentencias que son el valor de su bloque (un caso de un `switch` que es una expresión, el cuerpo de un cierre de una línea): borrarlas deja la función sin valor.
- Un mutante que escribe fuera de memoria o que suelta de menos puede sobrevivir sin que nada lo note: no se midió con saneadores.
- Las tres primeras pasadas se midieron en un simulador de iOS 27.0 (iPhone 18 Pro) y la cuarta en uno de iOS 26.5 (iPhone 17 Pro), con Xcode 27.3, en un Mac con Apple Silicon. Lo que necesita una cámara no se ejecuta en un simulador: consta arriba, sin comprobar.
- Nada se ha ejecutado en un iPhone.

## Dónde están los guiones

Fuera del repositorio, en una carpeta local junto a él (`planning/mutacion/ios/`), con los resultados de cada pasada (`p1` a `p4`) y las capturas. No se confirman: el lector de Swift es el justo para mutar, sin las pruebas ni el estilo que `scripts/` exige, y sus resultados (registros de `xcodebuild`, copias del árbol) no son del proyecto.

| Guion                      | Qué hace                                                                                                         |
| -------------------------- | ---------------------------------------------------------------------------------------------------------------- |
| `lex.mjs`, `sites.mjs`     | Leen una fuente y dan sus puntos de mutación, en forma de esquema y en forma directa                             |
| `prepare.mjs`              | Copia el árbol, deja en el esquema los puntos que compilan juntos y aparta los demás                             |
| `run.mjs`                  | `build`, `trace` (qué puntos alcanzan las pruebas) y `test` (un mutante por ejecución, varios simuladores)       |
| `direct.mjs`               | Dice si un mutante apartado compila en forma directa, y lo construye y prueba solo                               |
| `inherit.mjs`              | Entre dos pasadas, hereda las muertes de las fuentes que no han cambiado si la prueba que falló sigue existiendo |
| `report.mjs`, `bykind.mjs` | Las tablas y la lista de supervivientes                                                                          |

## Alternativas descartadas

- **Cerrar la lista del auditor y esperar a la siguiente.** Es lo que se hizo tres veces.
- **Un mutante por compilación.** Medido en esta máquina: 31 s de compilación más 21 s de pruebas; con 1580 mutantes, más de veinte horas. El esquema compila una vez.
- **`swift-syntax` para leer las fuentes.** Es de Apple, pero es un paquete de terceros para el proyecto, que no tiene ninguno en Swift. El lector propio se equivoca a veces y el compilador lo corrige: un punto mal leído no compila y se aparta.
- **Lanzar las pruebas dentro de la aplicación, sin `xcodebuild`.** Ahorraría los segundos que tarda `xcodebuild` en instalar y conectar, pero lo que se mediría ya no sería lo que ejecuta `scripts/ios.sh`.
- **Añadir la mutación a `scripts/ios.sh`.** Una pasada son horas; el control dejaría de ejecutarse.
- **Cobertura.** Dice qué se ejecuta, no qué se comprueba: de los supervivientes de la primera pasada, tres de cada cuatro los ejecutaba alguna prueba.

## Consecuencias

- Cambia el producto en una cosa que se ve: los botones crecen bien con el tamaño de letra de accesibilidad y centran las líneas de su título.
- `DeviceCamera` y `CaptureFeed` reciben la sesión de captura por el inicializador, como ya recibían el centro de avisos y el dispositivo. Soltar la cámara para la sesión siempre, sin preguntar antes si estaba encendida, y retira entradas y salidas sin agruparlas.
- Un enlace simbólico entregado como documento sigue sin abrirse y una lectura acotada tiene una sola condición; ningún otro comportamiento de lectura cambia.
- `SensitiveTextView.copied` deja de ser asignable: el destino de lo copiado se da al crear la vista.
- Ningún texto, clave, formato ni contrato cambia. La cabecera de C y el núcleo no se tocan.
- La medida de capas gana una fila y dos módulos (0040, «la lista de lo permitido»).
- Decimotercera auditoría. Cambia el producto en una cosa que se ve: con la letra de accesibilidad, el selector de idioma va debajo de su rótulo. `CaptureFeed.start` recibe quien hace la entrada de la sesión en lugar del dispositivo; `DeviceCamera` le da la de su cámara. Las posiciones de un informe se llaman `Report.positions` (0040). El JSON del núcleo, la cabecera de C y los textos no cambian.

## Pruebas

- `sh scripts/ios.sh`: formato y estilo sin avisos, y las pruebas de la aplicación en un simulador: 348, en 36 grupos (eran 334 en 34 antes de la decimotercera auditoría, y 302 en 33 antes de la duodécima).
- Mutación: las cuatro pasadas de «Resultado». Las tres primeras, con seis simuladores propios; la cuarta, en serie con uno. Los controles y el contraste con la forma directa están en «Cómo se validó».
- `node --test scripts/architecture/*.test.mjs`: 101 (eran 99, y 83 antes de la duodécima).
- `sh scripts/check.sh` y `sh scripts/shellcheck.sh`.
