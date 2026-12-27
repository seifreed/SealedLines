# 0046 · La aplicación de iOS se cierra por mutación de todas sus fuentes, no por la lista de cada auditoría

Fecha: 25 de diciembre de 2026.

## Contexto

La aplicación de iOS (`mobile/ios`, [decisión 0040](0040-verificador-ios.md)) lleva tres auditorías seguidas con 10 en arquitectura y 9 o 9,5 en código. Ninguna encontró un defecto del producto. Las tres encontraron lo mismo: líneas que se pueden borrar o cambiar sin que falle ninguna prueba. Cada auditor las busca a mano, sobre una muestra, y cada ronda se cerró su lista. La duodécima (`planning/AUDITORIA-12-IOS.md`) trae otra, con cinco menores.

La decimotercera (`planning/AUDITORIA-13-IOS.md`) auditó esta misma decisión y encontró que afirmaba de más: tres comportamientos que no eran cosméticos estaban justificados en bloque como «vistas declarativas», y lo que se daba por cobertura (capturas y verificación manual) no los cubría. Lo que sigue está corregido tras ella; las cifras de cada ronda están en «Resultado». Después se cerró lo que dejó abierto y se midió todo entero, sin heredar nada: quedan 12 supervivientes de 1438 mutantes, cinco equivalentes y siete que solo se pueden comprobar en un iPhone.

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

### Tras la decimotercera auditoría: una pasada entera

La decimotercera dejó abiertos 130 supervivientes, 40 de ellos sin ejecutar nunca, y una cifra en la que 969 de las 1178 muertes eran heredadas. «Antes» es `ed8ce90b`. «Después» es `8d7d1d1d`, medido entero.

| Capa           |         | Mutantes | Muertos | Supervivientes | de ellos, sin ejecutar | No compilan |
| -------------- | ------- | -------- | ------- | -------------- | ---------------------- | ----------- |
| `Domain`       | antes   | 273      | 250     | 0              | 0                      | 23          |
|                | después | 273      | 250     | 0              | 0                      | 23          |
| `Presentation` | antes   | 518      | 401     | 1              | 0                      | 116         |
|                | después | 518      | 401     | 1              | 0                      | 116         |
| `Platform`     | antes   | 276      | 172     | 51             | 35                     | 53          |
|                | después | 269      | 203     | 6              | 1                      | 60          |
| `UI`           | antes   | 408      | 306     | 76             | 4                      | 26          |
|                | después | 323      | 292     | 5              | 1                      | 26          |
| `App`          | antes   | 55       | 49      | 2              | 1                      | 4           |
|                | después | 55       | 49      | 2              | 1                      | 4           |
| **Total**      | antes   | 1530     | 1178    | 130            | 40                     | 222         |
|                | después | 1438     | 1195    | 14             | 3                      | 229         |

Por operador, después:

| Operador | Mutantes | Muertos | Supervivientes | No compilan |
| -------- | -------- | ------- | -------------- | ----------- |
| `stmt`   | 581      | 367     | 9              | 205         |
| `cond`   | 246      | 245     | 1              | 0           |
| `const`  | 218      | 216     | 2              | 0           |
| `ret`    | 142      | 141     | 1              | 0           |
| `cmp`    | 85       | 85      | 0              | 0           |
| `logic`  | 51       | 51      | 0              | 0           |
| `arith`  | 47       | 22      | 1              | 24          |
| `whole`  | 39       | 39      | 0              | 0           |
| `not`    | 20       | 20      | 0              | 0           |
| `for`    | 9        | 9       | 0              | 0           |

Hay 92 mutantes menos porque hay menos código que mutar: los colores se escriben `0xRRGGBB` y no canal a canal, y se quitaron medidas y ramas que no decidían nada (abajo, «Lo que se borra»).

De los 14 supervivientes, dos dejaron de existir después de medir: uno era una asignación con el valor que la plataforma ya da por omisión, que se borró, y otro lo mata una prueba corregida. Quedan 12, todos en «Supervivientes».

Cómo se midió, y sus límites:

- **Entera y sin herencia.** Los 1207 mutantes del esquema se lanzaron uno a uno, y de cada muerto consta la prueba que falló en esta pasada. Para no pasar la suite entera 1207 veces, cada mutante se probó primero con las pruebas que lo mataron en la pasada anterior, y solo con ellas (1061 tenían pista; 1050 murieron así); si ninguna fallaba, se pasaba la suite entera. Una pista nunca decide que un mutante sobrevive ni que muere: decide qué se prueba primero.
- **Los 231 que el esquema no admite** se compilaron todos de nuevo en forma directa: 229 no compilan y dos sí. Esos dos se construyeron y probaron solos, y mueren.
- **En serie, en un simulador** (iPhone 17 Pro, iOS 26.5), con la máquina cargada por otros trabajos. Un plazo agotado o una aplicación que se cierra sin que falle ninguna prueba solo cuentan si ocurren dos veces seguidas: ocho mutantes agotan el plazo las dos veces (dejan un bucle sin fin o cierran la aplicación una y otra vez) y uno la cierra antes de ejecutar ninguna prueba. Ningún mutante escribió sin fin: la salida guardada de cada ejecución se corta a 64 MiB y ninguna llegó.
- **La pasada se interrumpió dos veces** para arreglar la integración continua y se reanudó donde iba. Entre medias cambiaron pruebas, no fuentes de producción: los últimos 221 mutantes se midieron con las pruebas de `8d7d1d1d`, igual que los primeros, porque el árbol mutado es una copia.
- **Un operador más, a mano.** La auditoría 14 del dominio mostró que nadie intercambiaba dos comprobaciones consecutivas. En las 42 fuentes hay dos pares: uno no compila intercambiado (la segunda usa lo que liga la primera) y el otro, en `CoreWorker.verify`, sobrevivía. Ahora lo mata `replacedRequestHasNoAnswerNotEvenThatItsFileCouldNotBeRead`. No está en la tabla. Los literales enteros dentro de una llamada ya los mutaba `const`.
- No se midió con saneadores, ni en iOS 27, ni en un iPhone.

### Auditoría 15: M04–M33

Sobre `926239085a71b6fc57436b642443f0aef1fdb193`, la suite base pasó **378 pruebas en 42 suites**. De las 30 variantes propuestas, **15 murieron, 14 sobrevivieron y M15 no aplica**: `Format.swift` ya no admite la conversión `i`. Los supervivientes son resultados observados, no equivalencias demostradas:

| Id | Cambio que sobrevivió | Límite que deja visible |
| --- | --- | --- |
| M10 | Reordenar las cláusulas de `CameraGate` | La suite no distingue el orden. |
| M17 | Quitar la preferencia por la coincidencia exacta al ordenar idiomas | Los casos probados conservan la coincidencia exacta en primer lugar. |
| M20 | Quitar `.isHeader` | La suite no distingue el cambio de tratamiento del encabezado. |
| M21 | Quitar `.speechSpellsOutCharacters()` | La suite no comprueba esa indicación de voz. |
| M22 | Quitar `.accessibilityLabel(label.spoken)` | La suite no comprueba ese rótulo accesible. |
| M23 | Quitar `.accessibilityHidden(true)` del bloque de referencia | La suite no distingue si ese bloque queda expuesto al lector de pantalla. |
| M24 | Quitar los tres modificadores de la vista previa | La suite no distingue esos modificadores. |
| M25 | Quitar `.environment(\.locale, …)` | La suite no comprueba el entorno de idioma que recibe la vista. |
| M26 | Quitar `.scrollDismissesKeyboard` | La suite no distingue el comportamiento de cierre del teclado al desplazar. |
| M27 | Cambiar el tipo permitido del selector de `.data` a `.json` | La prueba del selector no inspecciona los tipos admitidos; puede dejar fuera los archivos `.slines`. |
| M28 | Quitar `.accessibilityHidden(true)` de `HomeView` | La suite no distingue el cambio de exposición accesible. |
| M29–M31 | Intercambiar ancho y alto en `CoreEngine`, `Presenter` y `Shell` | Las pruebas no usan tramas no cuadradas en esos límites; la cámara real sí las entrega. |

M16 reveló una brecha de prueba: la variante que descarta `localOnly` sobrevivía porque el doble anterior comprobaba los argumentos antes del enlace por omisión a UIKit. `LocalClipboard` ahora recibe un `PasteboardWriting`, implementado por `UIPasteboard`; el doble comprueba la llamada `put` y sus opciones, y UIKit la delega a `setItems(_:options:)`. Al repetir la variante con `options: [:]`, `copiedTextIsOnePlainTextItemThatStaysOnThisDevice` falla en las dos aserciones de privacidad. M27 deja sin probar la restricción del selector y M29–M31 dejan sin probar tramas no cuadradas; siguen como supervivientes observados y no se declaran cerrados. M08 y M09 se cuentan como muertas tras repetir la suite parcial y confirmar sus traps; los intentos de M11 fueron interrumpidos y no se cuentan. M21 se volvió a ejecutar con una variante que compila y cumple `swift-format`; M23 y M27 se anclaron a los bloques reales de este HEAD. La suite base volvió a pasar **378/42** en el simulador iOS 26.5. La evidencia detallada está en `planning/mutacion/ios/auditoria15-m04-m33-92623908.jsonl` y sus diagnósticos vecinos. No se probó en hardware físico ni se observó una transferencia Handoff real.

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
| `Platform/FileSource.swift` (tras la decimotercera)             | La lectura por trozos de 64 KiB, el cierre a mano del archivo y el error del coordinador. Una sola lectura acotada da los mismos bytes, el archivo se cierra al soltarlo, y si el coordinador falla no se ha leído nada, que ya es el mismo fallo                                                                                    |
| `Platform/DeviceCamera.swift` (tras la decimotercera)           | `videoGravity = .resizeAspect`, que es el valor por omisión de la capa de vista previa. La prueba lo afirma                                                                                                                                                                                                                          |
| `UI/Theme.swift`, `SensitiveText.swift` (tras la decimotercera) | Los colores canal a canal (31 mutantes equivalentes a 8 bits): se escriben `0xRRGGBB` y una sola función los parte. El `0` inicial de `turn`, ahora opcional. La rama sin selección del texto revelado, que no se alcanzaba. El ancho con el que una pieza mide su alto, repetido en dos piezas, ahora en un sitio y con su prueba   |
| `UI/HomeView.swift`, `ResultView.swift` (tras la decimotercera) | Dos separaciones propias (4 entre el rótulo y el selector, 10 entre el icono y el título), que pasan a ser las del sistema, y un margen superior escrito dos veces                                                                                                                                                                   |

### Lo que encontró la pasada entera

- _El campo de la referencia medía 34 puntos, no 44._ `.frame(minHeight: 44)` daba 44 al hueco, y el campo, que es lo que se toca, se quedaba con su alto propio en el centro. Lo enseñó la primera prueba que midió el campo en la ventana. Ahora el campo mide 44, o lo que pida su letra si es más. El selector de idioma tiene el mismo aspecto (el control del sistema mide unos 34 puntos en una fila de 44) y no se ha cambiado: es el control del sistema y agrandarlo pide sustituirlo por un menú propio. Consta en la sección 10.
- _Con la letra de accesibilidad, la imagen de la cámara quedaba fuera de la primera pantalla._ Abajo, «Capturas».
- _La prueba que se colgaba._ `screenOfTheRealApplicationCopiesToThePasteboardOfTheSystem` no volvía en una de cada cinco ejecuciones (10 de 50 lanzamientos medidos aquí). No era el hilo principal: leyendo fuera de él se colgaba igual (6 de 30). El contenido de un elemento del portapapeles no está en el proceso; el sistema lo pide a su servicio y espera, y en el simulador de iOS 26.5, justo después de escribir y con la aplicación recién arrancada, esa respuesta a veces no llega nunca. Las dos pruebas que lo leían afirman ahora lo que el portapapeles contesta sin cargar ningún elemento: que tiene uno solo y que es de texto plano. El texto mismo lo afirma `copiedTextIsOnePlainTextItemThatStaysOnThisDevice` sobre la llamada. Después, 11 ejecuciones seguidas de la suite entera y toda la pasada de mutación sin un cuelgue.
- _Tres pruebas dependían del iPhone._ En un iPhone SE, y en la integración continua con iOS 27.2, fallaban pruebas que pasan en un iPhone 17 Pro. El lector de imágenes da una «y» suelta al final de una línea por la «у» cirílica, de igual trazo; el botón del final de la página quedaba fuera de una pantalla baja, donde ningún toque le llega; y en iOS 27.2 la ventana tenía márgenes a los lados que las pruebas no esperaban. Lo leído se compara ya letra por la latina de igual trazo, la prueba del toque desplaza la página, y cada ventana se ajusta hasta que, dentro de los márgenes del sistema, queda el sitio pedido (`Mounted.fit`). Verificado en iOS 26.5 con el iPhone SE (3.ª generación), el 17 Pro y el 17 Pro Max; en iOS 27, solo por la integración continua.
- _Un defecto de una prueba nueva._ La prueba de la entrega del sistema creaba una conexión con los puertos de una entrada ya soltada, y la aplicación de pruebas se cerraba una de cada veinte veces. Se encontró repitiendo la suite antes de medir, por el informe del cierre.
- _El control de iOS fallaba sin ejecutar pruebas_ cuando la compilación era corta: un simulador recién creado rechaza instalar unos segundos después de dar su arranque por terminado. `scripts/ios.sh` compila, espera a que el sistema instale y prueba lo compilado.

## Supervivientes

Doce. Están todos abajo, uno a uno. Eran 130 tras la decimotercera auditoría; lo que se hizo con los otros 118 está en «Lo que se hizo con los 130».

### Equivalentes (5)

| Mutante                                                                         | Motivo                                                                                                                                                                                                                                                                                              |
| ------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `App/SceneDelegate.swift`, `.alert + 1` → `+ 2`                                 | La tapa va por encima de las alertas con cualquiera de los dos. `+ 0` y `- 1` mueren                                                                                                                                                                                                                |
| `UI/Theme.swift`, opacidad `1` → `2` en `opaque`                                | `UIColor` documenta que una opacidad mayor que 1 se toma por 1. `1` → `0` muere                                                                                                                                                                                                                     |
| `Platform/Luma.swift`, `width * height` → `/`                                   | Es la capacidad que se reserva para el resultado, no su tamaño: cambia cuánta memoria se pide de una vez, no los bytes                                                                                                                                                                              |
| `Platform/DeviceCamera.swift`, sin `super.layoutSubviews()`                     | La vista no tiene nada dentro, y la implementación de `UIView` no hace nada por ella: una prueba con una vista dentro colocada por restricciones pasaba igual sin la llamada, así que se retiró. Se conserva la llamada, que es lo que pide la plataforma a quien sustituye ese método              |
| `Presentation/Presenter.swift`, `state.screen == .scan` → verdadero (`scanned`) | Con la petición vigente, el estado es el de esa lectura o su veredicto, y tras el veredicto `CoreWorker` no deja pasar más imágenes (`finishedScan`). No se alcanza sin romper esa otra regla. Se conserva: es lo que impide que un progreso atrasado sustituya a un veredicto si la otra regla cae |

### Lo que solo se puede comprobar en un iPhone (7)

El simulador no tiene cámara, ni documentos de otro proveedor, ni entrega archivos de otra aplicación, y sin VoiceOver en marcha nada escucha lo que se le anuncia. Estas siete líneas llaman al sistema y nada más; lo que la aplicación hace antes y después de cada una sí se prueba. Cada una tiene su casilla en `docs/VERIFICACION-MANUAL.md`, sección 10, **que sigue sin ninguna ejecución registrada**.

| Mutante                                                                                       | Qué es, y qué se prueba a su alrededor                                                                                                               |
| --------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Platform/DeviceCamera.swift`, `back()` → `nil`                                               | La cámara que da el sistema. En el simulador ya es `nil`. Con un dispositivo de pega se prueba todo lo que `DeviceCamera` hace con ella              |
| `Platform/DeviceCamera.swift`, la pregunta por omisión de `SystemCameraAccess` (sin ejecutar) | `AVCaptureDevice.requestAccess`. Lo que se hace con la respuesta, en el hilo principal y una vez, se prueba con una pregunta de pega                 |
| `Platform/FileSource.swift`, `stopAccessingSecurityScopedResource` por omisión                | El permiso temporal de un documento de otro proveedor. Que se devuelve solo si se dio, también si la lectura falla, se prueba con un permiso de pega |
| `App/SceneDelegate.swift`, `scene(_:openURLContexts:)` (sin ejecutar)                         | El sistema no deja crear un `UIOpenURLContext` (0040). Lo que hace con las direcciones, `opened(_:)`, se prueba                                      |
| `UI/RootView.swift`, el gesto de «atrás» (sin ejecutar)                                       | `accessibilityAction(.escape)` no llega a la acción de SwiftUI sin una tecnología de asistencia en marcha. `Shell.back()` se prueba                  |
| `UI/RootView.swift`, `ScreenChanged().post()`                                                 | El aviso al lector de pantalla de que la pantalla ha cambiado                                                                                        |
| `UI/Voice.swift`, `UIAccessibility.post` en `announce`                                        | El anuncio al lector de pantalla. Qué se anuncia, cuándo y en qué idioma se prueba con el anunciador de pega (`\.announce`)                          |

Además de esas siete líneas, hay código de producción que el simulador no ejecuta y que no da ningún mutante, porque quitarlo no compila: `DeviceCamera.Device.init(_:)`, que abre la entrada de la cámara de verdad, da su enfoque y crea su coordinador de giro, y el `startAccessingSecurityScopedResource` por omisión. Y tres conformidades sin código, que dan por bueno que `AVCaptureDevice` enfoca, que `AVCaptureConnection` gira y que el sistema llama a `captureOutput` con imágenes de verdad. Todo ello está en la misma sección 10.

### Lo que se hizo con los 130

| Grupo de la decimotercera                                                            | Eran | Qué se hizo                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| ------------------------------------------------------------------------------------ | ---- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Cámara, nunca ejecutados                                                             | 34   | Mueren 31 y uno se borró. `DeviceCamera` recibe lo que hace con su cámara (abrirla y enseñar su imagen), el enfoque es un protocolo que `AVCaptureDevice` ya cumple, la vista previa recibe quien sabe el giro y `SystemCameraAccess` quien pregunta: con dobles de prueba se ejecuta el enfoque (15), el encendido con dispositivo (2), la entrega del sistema (2), la vista previa (10 de 12: uno se borró y otro es el `super` de arriba) y la respuesta del permiso (2 de 3). Quedan `back()` y la pregunta |
| `Platform`, ejecutados                                                               | 16   | Mueren o desaparecen 13. Sin soltar la imagen: soltarla otra vez es un error para el sistema, y así se ve. El plano de la crominancia: con una imagen de filas distintas por plano. Sin liberar la respuesta del núcleo: se cuentan los bloques de memoria tras 2000 llamadas. Los diez de `FileSource` (trozos, cierre, fin de archivo, permiso) se fueron con el código o mueren con el permiso de pega. Quedan `Luma`, `back()` (contado arriba) y la devolución del permiso por omisión                     |
| `Platform`, sin ejecutar                                                             | 1    | El error del coordinador de archivos: el código se borró                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| `Presentation`                                                                       | 1    | Queda                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| `App`                                                                                | 2    | Quedan                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| `UI`: colores (31), anchos degenerados (10), `turn` (2), selección (1), anuncios (4) | 48   | Los 31 de color, los 2 de `turn` y el de la selección se fueron con el código; queda uno nuevo, la opacidad. Los 10 de `sizeThatFits` mueren: la decisión está en `ProposedViewSize.measurableWidth`, con su tabla de casos. Quedan los tres avisos al lector de pantalla. El cuarto era el anunciador por omisión, que ahora es la función misma                                                                                                                                                               |
| `UI`: medidas y un divisor                                                           | 28   | Mueren 22 y 6 se fueron con el código. Se miden en la ventana (`MeasuresTests`): lo que la fila del idioma añade al inicio, el alto del campo, la separación de las posiciones con su raya, el margen de «Comprobar otra entrega», el margen de un rótulo de sección, el margen y el sitio de la imagen apaisada, el radio de sus esquinas y la pantalla cuadrada                                                                                                                                               |

Las pruebas de medidas afirman números de diseño (12, 16, 44…). Fallan si alguien los cambia, que es lo que se les pide: no dicen que esos números sean los buenos.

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
| Lectura, buscando y con progreso; de pie y apaisada       | Bien                         | Arreglado después (abajo): la imagen quedaba bajo las instrucciones y había que desplazar       |
| Tapa de privacidad                                        | Bien                         | Bien                                                                                            |

**Un defecto que las capturas enseñaron y ninguna prueba veía.** Con la letra de accesibilidad mayor, el selector de idioma del inicio compartía línea con su rótulo y el nombre del idioma elegido se partía letra a letra («Ca / stel / lan…»), encima del párrafo anterior. Ahora, con letra de accesibilidad, el selector va debajo del rótulo y el nombre se lee entero; con letra normal siguen en la misma línea. Lo afirma `chosenLanguageIsReadWholeBesideItsLabelOrBelowIt`, con los dos tamaños.

Visto entonces y arreglado después: con letra AX5 la lectura con la cámara enseñaba primero las instrucciones y la imagen quedaba fuera de la primera pantalla. Era un defecto: la imagen es con lo que se apunta a los códigos. Ahora, de pie y con letra de accesibilidad, la imagen va arriba y fija, con el 45 % del alto, y el texto y «Cancelar» se desplazan debajo; apaisada ya iba a un lado. Lo afirma `withTheLargestTextTheImageOfTheCameraIsInSightWithoutScrolling`, de pie y apaisada, y `withNormalTextTheInstructionsComeBeforeTheImage` que con letra normal nada cambia. Las capturas no se han rehecho. Si así se apunta bien con un teléfono en la mano sigue en la sección 10.

Lo que una captura no dice: nada de VoiceOver, de la cámara ni del selector de documentos del sistema; y lo que se ve en un iPhone, que no es un simulador. La sección 10 de `docs/VERIFICACION-MANUAL.md` sigue sin ninguna ejecución registrada.

De la ronda anterior se conserva lo medido entonces sobre los botones, que no se ha repetido: el título de varias líneas queda dentro del botón, y el contraste de su texto es 8,2 en claro y 5,1 en oscuro en el principal, y 6,1 y 8,0 en el secundario.

## Lo que no se ha mutado

- Las pruebas (`SealedLinesVerifyTests`) y los recursos: catálogos de texto, `Info.plist`, `PrivacyInfo.xcprivacy`. Los catálogos los comprueba `scripts/ios-strings.mjs` contra Android.
- Dentro de una fuente: los textos, con el código de sus interpolaciones; los literales con decimales; las declaraciones (`let`, `var`) como sentencias, aunque sus operadores y constantes sí se mutan; `return` sin valor, `throw`, `break` y `continue`; la condición de un operador ternario como un todo; los patrones de un `switch` y el orden de sus casos; `??`; los rangos; los argumentos de los atributos y de `#available`; las sentencias dentro de `defer` se mutan, el `defer` no.
- `ret` solo sustituye tipos con un valor evidente. Una función que devuelve un tipo propio (`Report`, `Verdict`, `Phrase`) no tiene sustituto: la cubren los demás operadores sobre su cuerpo.
- Tres fuentes no dan ningún mutante porque solo declaran: `Presentation/Camera.swift`, `Clipboard.swift` y `TextKey.swift`.
- Los mutantes que no compilan no dicen nada de las pruebas. Son sobre todo sentencias que son el valor de su bloque (un caso de un `switch` que es una expresión, el cuerpo de un cierre de una línea): borrarlas deja la función sin valor.
- Un mutante que escribe fuera de memoria o que suelta de menos puede sobrevivir sin que nada lo note: no se midió con saneadores.
- Las tres primeras pasadas se midieron en un simulador de iOS 27.0 (iPhone 18 Pro) y la cuarta y la quinta en uno de iOS 26.5 (iPhone 17 Pro), con Xcode 27.3, en un Mac con Apple Silicon. Lo que necesita un iPhone consta arriba, sin comprobar.
- El orden de dos comprobaciones consecutivas solo se mutó a mano (dos pares). El orden de las cláusulas dentro de una misma condición no se mutó.
- Nada se ha ejecutado en un iPhone.

## Dónde están los guiones

Fuera del repositorio, en una carpeta local junto a él (`planning/mutacion/ios/`), con los resultados de cada pasada (`p1` a `p5`) y las capturas. No se confirman: el lector de Swift es el justo para mutar, sin las pruebas ni el estilo que `scripts/` exige, y sus resultados (registros de `xcodebuild`, copias del árbol) no son del proyecto.

| Guion                      | Qué hace                                                                                                         |
| -------------------------- | ---------------------------------------------------------------------------------------------------------------- |
| `lex.mjs`, `sites.mjs`     | Leen una fuente y dan sus puntos de mutación, en forma de esquema y en forma directa                             |
| `prepare.mjs`              | Copia el árbol, deja en el esquema los puntos que compilan juntos y aparta los demás                             |
| `run.mjs`                  | `build`, `trace` (qué puntos alcanzan las pruebas) y `test` (un mutante por ejecución, varios simuladores)       |
| `direct.mjs`               | Dice si un mutante apartado compila en forma directa, y lo construye y prueba solo                               |
| `inherit.mjs`              | Entre dos pasadas, hereda las muertes de las fuentes que no han cambiado si la prueba que falló sigue existiendo |
| `hints.mjs`                | Para una pasada entera: qué pruebas mataron a cada mutante la vez anterior, para probarlas primero               |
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
- Tras la decimotercera auditoría. Cambia el producto en dos cosas que se ven: con la letra de accesibilidad y el teléfono de pie, la imagen de la cámara va arriba y fija; y el campo de la referencia mide 44 puntos de alto. El espacio entre el icono y el título del veredicto, y entre el rótulo y el selector de idioma con letra de accesibilidad, son los del sistema. `DeviceCamera` recibe `DeviceCamera.Device` (abrir la cámara y enseñar su imagen) en lugar de un `AVCaptureDevice`; `CaptureFeed.start` recibe quien abre la cámara, con su entrada y su enfoque; `CameraPreviewView` recibe quien sabe el giro; `SystemCameraAccess` y `FileSource` reciben la pregunta del permiso y el permiso temporal. `PreviewConnection` pide lo que `AVCaptureConnection` ya tiene. Un documento se lee de una vez. Ningún texto, clave, formato ni contrato cambia.
- `scripts/ios.sh` se ejecuta de uno en uno en la máquina, borra los simuladores huérfanos, espera a que el simulador pueda instalar y pone un tope de 64 GiB por archivo (Xcode no compila con menos de 48).
- Decimotercera auditoría. Cambia el producto en una cosa que se ve: con la letra de accesibilidad, el selector de idioma va debajo de su rótulo. `CaptureFeed.start` recibe quien hace la entrada de la sesión en lugar del dispositivo; `DeviceCamera` le da la de su cámara. Las posiciones de un informe se llaman `Report.positions` (0040). El JSON del núcleo, la cabecera de C y los textos no cambian.

## Pruebas

- `sh scripts/ios.sh`: formato y estilo sin avisos, y las pruebas de la aplicación en un simulador: 378, en 42 grupos (eran 348 en 36 tras la decimotercera auditoría, 334 en 34 antes de ella y 302 en 33 antes de la duodécima). En iOS 26.5, en un iPhone SE (3.ª generación) y en un iPhone 17 Pro.
- Mutación: las cinco pasadas de «Resultado». Las tres primeras, con seis simuladores propios; la cuarta y la quinta, en serie con uno. La quinta es entera. Los controles y el contraste con la forma directa están en «Cómo se validó».
- `node --test scripts/architecture/*.test.mjs`: 101 (eran 99, y 83 antes de la duodécima).
- `sh scripts/check.sh` y `sh scripts/shellcheck.sh`.
