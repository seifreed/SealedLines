# 0046 · La aplicación de iOS se cierra por mutación de todas sus fuentes, no por la lista de cada auditoría

Fecha: 25 de diciembre de 2026.

## Contexto

La aplicación de iOS (`mobile/ios`, [decisión 0040](0040-verificador-ios.md)) lleva tres auditorías seguidas con 10 en arquitectura y 9 o 9,5 en código. Ninguna encontró un defecto del producto. Las tres encontraron lo mismo: líneas que se pueden borrar o cambiar sin que falle ninguna prueba. Cada auditor las busca a mano, sobre una muestra, y cada ronda se cerró su lista. La duodécima (`planning/AUDITORIA-12-IOS.md`) trae otra, con cinco menores.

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

| Dónde                                                           | Qué sobraba                                                                                                                                                                                                                                                                                                                  |
| --------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Domain/BoundaryCode.swift`                                     | Volver a leer que la respuesta es un rechazo: es por lo que la llaman sus dos únicos usos                                                                                                                                                                                                                                    |
| `Domain/Fields.swift`                                           | Descartar un `NSNumber` antes de leer un texto: Swift no convierte un número ni un booleano de JSON a `String`                                                                                                                                                                                                               |
| `Presentation/Presenter.swift`                                  | `event.status == .complete` junto a un veredicto que solo trae el envío completo; `state.verified` junto a una referencia escrita que solo existe con una entrega comprobada; el `-1` inicial de la lectura terminada, ahora un opcional                                                                                     |
| `Presentation/ViewState.swift`                                  | `screen == .result` en `verified`: solo esa pantalla lleva veredicto                                                                                                                                                                                                                                                         |
| `Presentation/CameraGate.swift`                                 | El `0` inicial del identificador de la lectura con cámara, que nadie leía antes de encenderla: ahora es un opcional y sustituye además al booleano                                                                                                                                                                           |
| `Presentation/Format.swift`                                     | `!digits.isEmpty` y la comprobación de cifra ASCII: `Int` ya rechaza la cadena vacía y las cifras que no lo son                                                                                                                                                                                                              |
| `Presentation/Languages.swift`                                  | Excluir el valenciano de una búsqueda por el primer tramo de la etiqueta, que no puede coincidir con `ca-ES-valencia`                                                                                                                                                                                                        |
| `Platform/FileSource.swift`                                     | El máximo comprobado dos veces en el bucle de lectura                                                                                                                                                                                                                                                                        |
| `Platform/DeviceCamera.swift`                                   | `if session.isRunning` antes de parar y la configuración agrupada al vaciar la sesión                                                                                                                                                                                                                                        |
| `UI/ReferenceField.swift`, `SensitiveText.swift`, `Theme.swift` | Cinco valores que eran los de la plataforma por omisión (`textContentType = nil`, `isSelectable`, `dataDetectorTypes`, el párrafo natural, `titleAlignment`) y el destino de lo copiado reasignado en cada repintado. Una prueba afirma ahora el valor por omisión del que depende la privacidad (`dataDetectorTypes` vacío) |
| `Presentation/TextKey.swift`                                    | `TextKey.plurals` (menor 5), que solo usaban las pruebas                                                                                                                                                                                                                                                                     |

## Supervivientes

Doscientos uno. Ninguno decide lo que la aplicación dice de una entrega, ni lo que guarda, ni lo que sale de ella. Todos los de `Domain` y los de la lógica de `Presentation` están muertos.

### Lo que necesita una cámara (63, sin ejecutar)

El simulador no tiene cámara: `AVCaptureDevice.default` devuelve `nil` y la lectura termina con su aviso antes de configurar nada.

| Dónde                                           | Mutantes | Qué es                                                                                                                                                                                                   |
| ----------------------------------------------- | -------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Platform/DeviceCamera.swift:58-62`, `:125-129` | 8        | Encender la sesión con el dispositivo: `feed.start(device)`, la cola de la sesión, `configure`, `startRunning` y el fallo si no se puede configurar                                                      |
| `:146-177`                                      | 25       | `configure`: la entrada, el tamaño, la salida y su formato, descartar imágenes atrasadas, el delegado, la cámara en multitarea y cada `return`                                                           |
| `:182-191`                                      | 13       | `focusNear`: el cerrojo del dispositivo, el enfoque continuo y la restricción a lo cercano                                                                                                               |
| `:218-219`                                      | 2        | `captureOutput`, que el sistema llama con cada imagen. Lo que hace con ella (`deliver`) sí se prueba, con imágenes escritas a mano                                                                       |
| `:258-293`                                      | 12       | `CameraPreviewView`: la capa de vista previa, su sesión, el giro al cambiar el ángulo y `supports(rotation:)` de la conexión de verdad. El giro en sí (`PreviewTurn`) se prueba con una conexión de pega |
| `:304-306`                                      | 3        | `SystemCameraAccess.request`: la pregunta del sistema. Lo que se hace con la respuesta (`ScanRequest`) se prueba                                                                                         |

Está en `docs/VERIFICACION-MANUAL.md`, sección 10, y sin comprobar en un iPhone.

### Platform, ejecutados (16)

| Mutante                                                                               | Motivo                                                                                                                                                                                                                      |
| ------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `DeviceCamera.swift:43`, `back()` → `nil`                                             | Equivalente en el simulador: ya devuelve `nil`. `readingOfADeviceWithoutACameraHasNoPreview` afirma precisamente eso                                                                                                        |
| `:54`, `makePreview()` → `nil`                                                        | Lo mismo: sin dispositivo no hay vista previa                                                                                                                                                                               |
| `:229`, sin `CVPixelBufferUnlockBaseAddress`                                          | No se observa desde fuera: el búfer queda bloqueado para lectura y se libera igual. Sería una fuga del cerrojo, no un resultado distinto                                                                                    |
| `:236`, plano `0` → `1` al pedir los bytes por fila                                   | Equivalente en el formato que se pide a la cámara (420 de dos planos): la fila de crominancia mide lo mismo que la de luminancia                                                                                            |
| `CoreEngine.swift:58`, sin `sealedlines_string_free`                                  | Una fuga de memoria del lado del núcleo. El texto ya está copiado; ninguna prueba puede ver que no se liberó                                                                                                                |
| `FileSource.swift:13`, `64 * 1024` ± 1 (4)                                            | Equivalentes: es el tamaño de cada lectura parcial, y el resultado es el mismo con cualquier tamaño                                                                                                                         |
| `:25-26`, `if scoped`, sus tres variantes y `stopAccessingSecurityScopedResource` (4) | Los archivos de las pruebas no son de ámbito de seguridad: `startAccessing…` devuelve `false` y soltarlo o no es lo mismo. Hace falta un documento de otro proveedor (Archivos, iCloud)                                     |
| `:49`, sin `handle.close()`                                                           | El descriptor se cierra al soltar el `FileHandle`. Cerrarlo antes es higiene, no resultado                                                                                                                                  |
| `:53`, `!chunk.isEmpty` → verdadero                                                   | Equivalente en este sistema: al acabarse el archivo y al pedir cero bytes, `read(upToCount:)` devuelve `nil`. La documentación no lo promete; si un día devolviera datos vacíos, sin esta cláusula la lectura no terminaría |
| `Luma.swift:19`, `width * height` → `/`                                               | Equivalente: es la capacidad reservada del resultado, no su tamaño                                                                                                                                                          |

Y cinco sin ejecutar, fuera de la cámara:

| Mutante                                                            | Motivo                                                                                                                                                                                                                                                         |
| ------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `CoreEngine.swift:47-48`, el byte de relleno y la longitud `0` (4) | La rama solo se toma si un `Data` vacío no tiene dirección. En este sistema la tiene: `nothingToHandOverReachesTheCoreAsNoBytes` entrega cero bytes al núcleo de verdad y pasa por la otra rama. Se conserva porque la cabecera de C no admite un puntero nulo |
| `FileSource.swift:35`, el error del coordinador de archivos        | Lo da un proveedor de documentos que falla; con archivos locales no ocurre                                                                                                                                                                                     |

### Presentation (2)

| Mutante                                                                 | Motivo                                                                                                                                                                                                                                                                                                                    |
| ----------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Presenter.swift:192`, `state.screen == .scan` → verdadero en `scanned` | Con la petición vigente, el estado es el de esa lectura o su veredicto, y tras el veredicto `CoreWorker` no deja pasar más imágenes (`finishedScan`). No se alcanza sin romper esa otra regla. Se conserva: es lo que impide que un progreso atrasado sustituya a un veredicto                                            |
| `:207`, `current(ticket)` → verdadero en `compared`                     | Para que la referencia escrita coincida con otra petición vigente tiene que haber llegado antes el veredicto de esa otra, que se encola detrás del cotejo atrasado: el hilo principal los atiende en orden. Se conserva como la regla general del `Presenter`, «un resultado solo se acepta con el identificador vigente» |

### App (2)

| Mutante                                           | Motivo                                                                                                          |
| ------------------------------------------------- | --------------------------------------------------------------------------------------------------------------- |
| `SceneDelegate.swift:119`, `.alert + 1` → `+ 2`   | Equivalente: la tapa va por encima de las alertas con cualquiera de los dos. `+ 0` muere                        |
| `:50`, `scene(_:openURLContexts:)` (sin ejecutar) | El sistema no deja crear un `UIOpenURLContext` (0040). Lo que hace con las direcciones, `opened(_:)`, se prueba |

### UI: equivalentes y lo que no se puede observar (52)

| Mutante                                                                                       | Motivo                                                                                                                                                                                                                           |
| --------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Theme.swift:12-27`, componentes de los colores (31)                                          | Equivalentes: `± 1` en el divisor `255`, en un canal a cero o en la opacidad `1` da el mismo color de 8 bits, que es lo que afirma `ownColoursAreTheDecidedOnesAndTheirTextCanBeRead`. Cambiar el numerador de un canal sí muere |
| `Theme.swift:123` y `SensitiveText.swift:58`, `width.isFinite`, `width > 0` y sus bordes (10) | Defensa ante propuestas de tamaño degeneradas (ancho infinito, cero o negativo), que las pantallas de la aplicación no hacen. Quitar el `guard` entero, o devolver `nil`, sí muere                                               |
| `Theme.swift:148`, `turn = 0` por omisión en `StatusText` (2)                                 | Equivalente: quien no da `turn` no lo cambia nunca, y solo importa que cambie                                                                                                                                                    |
| `SensitiveText.swift:103` y `:106`, no repintar el mismo texto (2)                            | No se pudo observar: en el simulador, volver a escribir el mismo texto conserva la selección. Se conserva porque en un teléfono, con la selección a la vista, reescribirlo la deshace                                            |
| `ReferenceField.swift:48`, no reescribir el campo si ya trae el texto                         | Lo mismo con el cursor: `whatIsTypedComesBackToTheFieldWithoutMovingTheCursor` pasa también sin la comprobación                                                                                                                  |
| `SensitiveText.swift:114`, selección sin rango (sin ejecutar)                                 | `UITextView` siempre tiene un rango seleccionado, aunque sea vacío                                                                                                                                                               |
| `RootView.swift:36`, `ScreenChanged().post()`; `Voice.swift:21` y `:30`, el anuncio (3)       | Avisos al lector de pantalla: solo se oyen con VoiceOver. Lo que se anuncia y cuándo se prueba con el anunciador de pega (`\.announce`)                                                                                          |
| `RootView.swift:28`, el gesto de «atrás» (sin ejecutar)                                       | Probado: `accessibilityPerformEscape` no llega a la acción de SwiftUI sin una tecnología de asistencia en marcha. `Shell.back()` se prueba                                                                                       |
| `HomeView.swift:41`, elegir idioma en el selector (sin ejecutar)                              | Es el `Binding` del `Picker`: hace falta el toque. `Shell.choose` se prueba                                                                                                                                                      |

### UI: las vistas declarativas, en bloque (61)

Quitar un `Text`, un `Heading`, un `Paragraph`, un `Divider`, el icono del veredicto o la tapa pintada; y `± 1` en un espaciado, un margen, un radio o un alto mínimo.

| Dónde                                                       | Mutantes |
| ----------------------------------------------------------- | -------- |
| `HomeView.swift`                                            | 12       |
| `ResultView.swift`                                          | 26       |
| `ScanView.swift`                                            | 12       |
| `Theme.swift`: `Heading`, `Paragraph`, `Page` y `CoverView` | 11       |

**No los cubre ninguna prueba automática.** SwiftUI no deja mirar un `Text` desde fuera: no construye el árbol de accesibilidad de una vista alojada sin una tecnología de asistencia (0040, undécima auditoría, vía c), y por eso los botones, el campo y el texto revelado son de UIKit. Lo que sí se afirma de estas pantallas, montadas, es todo lo que tiene una pieza de UIKit: qué botones hay, con qué título, color, tamaño y estado, qué hacen, dónde va la imagen de la cámara de pie y apaisada, el campo, el texto revelado y su tamaño, el indicador de trabajo y el selector de idioma.

Lo que los cubre es mirar: las capturas de abajo, hechas en esta tarea, y la sección 10 de `docs/VERIFICACION-MANUAL.md`. Qué texto va en cada sitio lo deciden `Texts`, `Verdict` y `Catalog`, que son de `Presentation` y no tienen supervivientes.

## Capturas

Hechas en el simulador (iPhone 18 Pro, iOS 27.0) con una prueba de usar y tirar que pinta cada ventana en una imagen, y miradas una a una. No se confirman en el repositorio.

| Qué                                                                                                                | Resultado                                                                                                                                                                                                             |
| ------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Inicio y veredicto, claro y oscuro, tamaño de letra normal                                                         | Bien. Los botones miden 350 × 52 puntos                                                                                                                                                                               |
| Los cuatro botones (principal, secundario y los dos apagados) con el tamaño de accesibilidad mayor, claro y oscuro | **Mal antes de este cambio**: el título de varias líneas se salía del botón. Después: «Abrir un archivo» en dos líneas (155 puntos de alto), «Leer códigos con la cámara» en tres (217), centradas y dentro del botón |
| La aplicación abierta al cambiar el tamaño de letra del sistema                                                    | Los textos crecen sin relanzarla                                                                                                                                                                                      |
| Contraste del texto de cada botón, medido en los píxeles de la captura                                             | Principal: 8,2 en claro y 5,1 en oscuro. Secundario: 6,1 y 8,0. Apagado: 1,7 y 2,5, que es el aspecto apagado del sistema; un control inactivo no tiene mínimo de contraste                                           |

Una cosa vista y no cambiada: el texto revelado y el campo de la referencia piden su letra para el tamaño de la aplicación, no para el de su vista. Con el ajuste del sistema es lo mismo; solo se distingue forzando el tamaño de una vista, que es lo que hace una prueba.

## Lo que no se ha mutado

- Las pruebas (`SealedLinesVerifyTests`) y los recursos: catálogos de texto, `Info.plist`, `PrivacyInfo.xcprivacy`. Los catálogos los comprueba `scripts/ios-strings.mjs` contra Android.
- Dentro de una fuente: los textos, con el código de sus interpolaciones; los literales con decimales; las declaraciones (`let`, `var`) como sentencias, aunque sus operadores y constantes sí se mutan; `return` sin valor, `throw`, `break` y `continue`; la condición de un operador ternario como un todo; los patrones de un `switch` y el orden de sus casos; `??`; los rangos; los argumentos de los atributos y de `#available`; las sentencias dentro de `defer` se mutan, el `defer` no.
- `ret` solo sustituye tipos con un valor evidente. Una función que devuelve un tipo propio (`Report`, `Verdict`, `Phrase`) no tiene sustituto: la cubren los demás operadores sobre su cuerpo.
- Tres fuentes no dan ningún mutante porque solo declaran: `Presentation/Camera.swift`, `Clipboard.swift` y `TextKey.swift`.
- Los mutantes que no compilan no dicen nada de las pruebas. Son sobre todo sentencias que son el valor de su bloque (un caso de un `switch` que es una expresión, el cuerpo de un cierre de una línea): borrarlas deja la función sin valor.
- Un mutante que escribe fuera de memoria o que suelta de menos puede sobrevivir sin que nada lo note: no se midió con saneadores.
- Todo se midió en un simulador de iOS 27.0 (iPhone 18 Pro) con Xcode 27.3, en un Mac con Apple Silicon. Lo que necesita una cámara no se ejecuta en un simulador: consta abajo, en bloque.

## Dónde están los guiones

Fuera del repositorio. No se confirman: el lector de Swift es el justo para mutar, sin las pruebas ni el estilo que `scripts/` exige, y sus resultados (registros de `xcodebuild`, copias del árbol) no son del proyecto.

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

## Pruebas

- `sh scripts/ios.sh`: formato y estilo sin avisos, y las pruebas de la aplicación en un simulador: 334, en 34 grupos (eran 302 en 33).
- Mutación: las tres pasadas de «Resultado», con seis simuladores propios, creados y borrados por esta tarea. Los controles y el contraste con la forma directa están en «Cómo se validó».
- `node --test scripts/architecture/*.test.mjs`: 99 (eran 83).
- `sh scripts/check.sh` y `sh scripts/shellcheck.sh`.
