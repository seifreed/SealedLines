# 0047 · Android Verify se cierra por mutación de lo que se prueba en la JVM, y lo que solo se ve en un dispositivo se dice

Fecha: 26 de diciembre de 2026.

## Contexto

La decimocuarta auditoría (`planning/AUDITORIA-14-ANDROID-VERIFY.md`) dio a la aplicación de Android (`mobile/android`, [decisión 0023](0023-verificador-android.md)) un 10 en arquitectura y un 9,5 en código. No encontró ningún defecto del producto. Encontró un bloqueante (`FLAG_SECURE` sin ninguna prueba), nueve menores y dos mutantes que sobrevivían de los treinta que hizo a mano: dos textos de rechazo intercambiados.

Es la situación de la que salieron Rust ([decisión 0044](0044-los-rechazos-se-miden-por-mutacion.md)) e iOS ([decisión 0046](0046-la-aplicacion-de-ios-se-cierra-por-mutacion.md)): una muestra a mano no converge, y cerrar la lista de cada auditoría deja sin mirar lo que el auditor no muestreó.

## Decisión

### 1. El criterio de cierre

Una línea de las fuentes de producción de Android que no usan ninguna clase de Android está cerrada cuando cambiarla hace fallar una prueba de la JVM, o cuando consta aquí por qué no puede fallar ninguna. Son 17 de las 29 fuentes y todo lo que decide: el estado y sus transiciones, la lectura de las respuestas del núcleo, los textos de cada código, la vida de la cámara y la lectura de documentos.

Las otras 12 son las que hablan con la plataforma (actividad, vistas, cámara, portapapeles, idioma del sistema y el puente JNI). Solo las pueden ejercitar las pruebas en dispositivo (`connectedDebugAndroidTest`), y no se miden por mutación completa: cada mutante es compilar, instalar y ejecutar en un emulador. De ellas se toma una muestra dirigida, una regla por mutante, y se dice cuál es (abajo, «Lo que solo cubre el dispositivo»).

No es parte de `scripts/android.sh` ni de `scripts/check.sh`. Se repite al cerrar una auditoría o al tocar esas fuentes.

### 2. Cómo se mide

No hay herramienta de mutación en el proyecto y no se añade ninguna: PIT necesitaría un complemento de Gradle y sus dependencias, con su entrada en la verificación de dependencias. El mutador es propio, en Python y sin dependencias, y vive fuera del repositorio (abajo, «Dónde están los guiones»).

**Qué se muta.** Cada fuente se lee en piezas (palabras, números, textos y signos; los comentarios no cuentan). Cada mutante es una sola sustitución de texto en una sola fuente. Once operadores:

| Operador | Mutación                                                                                                                                                         |
| -------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `cmp`    | `==` por `!=` y al revés; `<` por `<=` y `>` por `>=`, y al revés                                                                                                |
| `logic`  | `&&` por `\|\|` y al revés; cada operando de uno y otro, forzado a verdadero y a falso (uno de los dos es quitarlo)                                              |
| `not`    | Cada `!` de negación, quitado                                                                                                                                    |
| `cond`   | La condición de cada `if`, `while`, `for` y `?:`, forzada a verdadero, forzada a falso y negada                                                                  |
| `ret`    | Lo que devuelve cada `return`, según el tipo del método: verdadero, falso y negado; `0`; o `null`                                                                |
| `stmt`   | Cada sentencia terminada en `;`, borrada: también un `return`, un `throw` o un `break` tempranos                                                                 |
| `const`  | Cada literal entero, más uno y menos uno                                                                                                                         |
| `str`    | Cada literal de texto o de carácter, cambiado por el siguiente distinto de su archivo y por uno que no está en él                                                |
| `name`   | Cada constante calificada (`R.string.…`, `Status.…`, `Screen.…`), cambiada por la siguiente distinta del mismo calificador en su archivo                         |
| `arith`  | `+` por `-`, `*` por `/`, `++` por `--` y `+=` por `-=`, y al revés                                                                                              |
| `bool`   | `true` por `false` y al revés                                                                                                                                    |

**Cómo se ejecuta.** Por cada mutante se compilan las 29 fuentes de producción con `javac -Xlint:all -Werror`, las opciones de la compilación de verdad; lo que no compila se aparta y se cuenta. Las pruebas no se vuelven a compilar: quedan compiladas contra el código sin mutar, así que una constante cambiada en producción no cambia el valor que la prueba espera. Después se ejecutan todas las pruebas de la JVM en un proceso nuevo, que se detiene en el primer fallo. Un mutante que agota un plazo de 90 segundos (las pruebas sin mutar tardan menos de 5) está muerto: es un bucle que no termina.

**Cómo se validó**, antes de fiarse de un número:

- _Sin mutar pasan todas las pruebas_ en el mismo arnés, y son las mismas que cuenta Gradle (`testDebugUnitTest`).
- _Los dos supervivientes del auditor mueren_: el operador `name` intercambia `reject_proto_version` con `reject_proto_limit` y `notice_qr_foreign` con `notice_qr_digest`.
- _Las pruebas no dependen de lo que miden._ En la pasada parcial, los mutantes de `BoundedInput` morían en la primera prueba que leía uno de sus ejemplos, de cualquier clase, porque `Contract.read` leía los recursos de las pruebas con esa misma clase; no porque una prueba afirmara la regla. Las pruebas leen ahora sus recursos por su cuenta, y esos mutantes mueren en `BoundedInputTest` y `DocumentReaderTest`.
- _El plazo no esconde nada._ La salida de cada mutante va a un archivo que se reescribe, bajo un tope de tamaño de archivo del proceso (`ulimit -f`); ningún mutante escribió sin fin, y los cuatro que agotan el plazo son bucles que no avanzan.

### 3. Qué se hace con un superviviente

Una de tres cosas: una prueba que lo mata; el código sobra y se borra; o es equivalente y se justifica aquí, uno a uno.

## Lo que pidió la auditoría

| Punto                                                                   | Qué se hizo                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| ----------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **A-B1.** `FLAG_SECURE` sin prueba                                      | Tres pruebas en `MainActivityTest` leen los indicadores de la ventana: en el inicio, con el veredicto delante y tras girar (otra actividad, otra ventana). Las pruebas de la JVM no pueden crear una actividad sin una dependencia nueva (Robolectric), así que van en dispositivo. Comprobado al revés en el emulador: sin las cuatro líneas, fallan las tres y ninguna más                                                                                                |
| 1. El texto de cada código no se comprueba                              | `TextsTest` deriva el recurso del nombre (`reject_` + código en minúsculas, y lo mismo con `notice_` y `unsupported_`) y lo compara. Los avisos del inicio y los resultados del cotejo se comparan uno a uno                                                                                                                                                                                                                                                                |
| 2. El puerto `Engine` habla JSON                                        | `Presenter.Engine` devuelve `Report`, `ScanEvent` y `Comparison`. El JSON se lee en `NativeEngine`, el adaptador del núcleo; el estado de la aplicación ya no sabe que existe                                                                                                                                                                                                                                                                                               |
| 3. Hilos de lectura sin tope                                            | `ReadPool`: cuatro hilos como mucho y sin cola. Con los cuatro ocupados por proveedores que no contestan, el archivo siguiente «no se pudo abrir» en vez de sumar un hilo. Además, una lectura que al llegarle el turno ya no es la de la petición vigente no empieza                                                                                                                                                                                                       |
| 4. Las transiciones de `ViewState` se pueden llamar desde cualquier estado | Cada una exige el estado que la admite (`IllegalStateException` si no): progreso solo en una lectura, veredicto solo con informe, referencia y cotejo solo con una entrega comprobada. `ViewStateTest`                                                                                                                                                                                                                                                                      |
| 5. Guardas redundantes                                                  | `!state.verified()` del cotejo, quitada: solo hay referencia escrita con una entrega comprobada, y ahora lo garantiza `ViewState`. La de `compared`, igual. `state.screen != SCAN` del progreso no era redundante vista desde el puerto (el identificador vigente también lo tienen el inicio y el veredicto): tiene prueba. La cláusula `event.status != COMPLETE` de la misma función sí lo era y se quitó                                                                 |
| 6. `Report.from`, `Segment.hasMarked` y `mustBeMarked`, visibles para una prueba | `Report.from` ya no existe; `parse` es la única entrada. Las dos de `Segment` son privadas: `ShownTest` afirma el conjunto señalado por donde entra de verdad, leyendo un trozo de texto con cada uno de los 1 114 112 puntos de código                                                                                                                                                                                                                             |
| 7. La regla «solo `content:`» vive en la actividad                      | Está en `DocumentReader`, que recibe el esquema: lo que no es `content` no se abre. `DocumentReaderTest` lo prueba en la JVM con doce esquemas; la prueba en dispositivo sigue                                                                                                                                                                                                                                                                                              |
| 8. El progreso admite `total` 0                                         | `ScanEvent` exige al menos una trama en el envío                                                                                                                                                                                                                                                                                                                                                                                                                            |
| 9. Detalles                                                             | La comparación de dos constantes entre sí se sustituyó por la de cada una con su valor del contrato. El comentario de `Segment` dice ahora la excepción de la categoría Cc y por qué no depende del dispositivo. `CameraFeed` ya no puede lanzar `BufferUnderflowException` (abajo). La costura `VerifyApplication.engine` se queda: es la única forma de que las pruebas en dispositivo inyecten respuestas que el núcleo real no da, y la aplicación no la llama nunca |
| A20 y A21, los dos supervivientes                                       | Mueren con el punto 1                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| Decisión 0023                                                           | Corregida: `codes.txt` enumera 26 códigos y ninguna prueba fija el recuento; el punto 1 remite a la [decisión 0039](0039-nucleo-ios.md) para el reparto actual de `crates/mobile`; `FLAG_SECURE` remite a esta                                                                                                                                                                                                                                                              |

## Resultado

Sobre el árbol de esta decisión, con 371 pruebas de la JVM (291 al empezar):

| Fuente | Mutantes | No compilan | Muertos | de ellos, por plazo | Supervivientes |
| --- | --- | --- | --- | --- | --- |
| `BoundedInput.java` | 29 | 6 | 19 | 3 | 4 |
| `CameraGate.java` | 53 | 5 | 48 | 0 | 0 |
| `CameraLifecycle.java` | 62 | 9 | 53 | 0 | 0 |
| `Comparison.java` | 55 | 14 | 41 | 0 | 0 |
| `DocumentReader.java` | 25 | 8 | 13 | 0 | 4 |
| `Fields.java` | 60 | 20 | 40 | 1 | 0 |
| `Languages.java` | 97 | 22 | 74 | 0 | 1 |
| `LumaFrame.java` | 56 | 11 | 45 | 0 | 0 |
| `Presenter.java` | 216 | 48 | 166 | 0 | 2 |
| `PreviewGeometry.java` | 56 | 9 | 46 | 0 | 1 |
| `ReadPool.java` | 12 | 5 | 4 | 0 | 3 |
| `Report.java` | 190 | 59 | 131 | 0 | 0 |
| `ScanEvent.java` | 129 | 23 | 106 | 0 | 0 |
| `Segment.java` | 220 | 24 | 196 | 0 | 0 |
| `Shown.java` | 66 | 26 | 39 | 0 | 1 |
| `Texts.java` | 163 | 28 | 135 | 0 | 0 |
| `ViewState.java` | 66 | 21 | 43 | 0 | 2 |
| **Total** | 1555 | 338 | 1199 | 4 | 18 |

De los 1555 mutantes, 338 no compilan (la mayoría son sentencias cuya falta deja una variable sin declarar o un método sin `return`), 1199 mueren y 18 sobreviven, justificados abajo. Entre los que compilan, el 98,5 % muere. Cuatro mueren por plazo: tres bucles de `BoundedInput` y uno de `Fields` que dejan de avanzar.

La pasada completa se hizo con 370 pruebas y dejó 24 supervivientes; con seis de ellos se escribieron afirmaciones nuevas y se repitieron los 24 sobre las mismas fuentes. Antes hubo una pasada parcial sobre un estado intermedio (1229 mutantes, 83 supervivientes), que es de donde sale «Lo que encontró».

Ningún mutante quedó sin medir.

## Lo que encontró

La medida encontró lo que la muestra del auditor no había tocado. Nada de esto era un defecto que una persona pudiera ver hoy; todo eran reglas que se podían quitar sin que fallara una prueba.

| Dónde | Qué se podía cambiar sin que fallara nada | Qué se hizo |
| --- | --- | --- |
| `Presenter.scanned` | Quitar `!current(ticket)`: el progreso de una lectura cancelada se pintaba en la siguiente si la persona volvía a leer antes de que llegara | Prueba: `progressOfAnEarlierReadingIsNotPaintedInTheNextOne` |
| `Presenter.frame` | Dar por terminada la lectura con cualquier respuesta, no solo con el veredicto: no se analizaba ninguna imagen más | La prueba de progreso envía dos tramas y cuenta las llamadas al núcleo |
| `Presenter.cameraUnavailable` | Quitar `state.screen == SCAN`: un fallo tardío de la cámara borraba el veredicto de su propia lectura | Prueba: `cameraFailureAfterTheVerdictOfItsReadingKeepsTheVerdict` |
| `Presenter.compared` | Nada distinguía un cotejo atrasado de otro recibo con la misma referencia escrita | Prueba: `lateComparisonIsNotShownNextToAnotherReceiptWithTheSameReference` (la guarda existía; faltaba quien la afirmara) |
| `Presenter`, estado inicial | El identificador del estado antes de la primera petición | Prueba: cerrar una pantalla que no pidió nada también vacía el núcleo |
| `Comparison` | Aceptar campos de más en `mismatch` y `unavailable`; el código vacío de lo que no es un rechazo | Casos nuevos en `ComparisonTest` |
| `Report`, `ScanEvent` | Los campos que no son del estado (`kind` de un rechazo, `code` de una entrega comprobada, `received` y `total` de un aviso) podían traer cualquier cosa | Cada prueba afirma todos los campos |
| `ScanEvent.sameProgress` | Comparar solo las tramas recibidas: «1 de 8» y «1 de 9», o dos avisos distintos, eran «lo mismo» y el segundo no se pintaba | Prueba: `progressOfAnotherTransferAndAnotherNoticeAreNotTheSame` |
| `Languages.position` | Tratar «valencia» como variante de cualquier idioma: `es-valencia` habría elegido el valenciano | Prueba: `valenciaOnlyCountsAsAVariantOfCatalan` |
| `Languages.offered` | El bucle podía empezar en el idioma del sistema sin cambiar el resultado | Reescrito con `String.join`: ya no es equivalente y muere |
| `PreviewGeometry.fit` | Cuatro comparaciones con cero que no cambiaban nada, porque la aritmética de después daba lo mismo | Una sola condición sobre la menor de las cuatro medidas, y pruebas con cada medida a cero, negativa y en uno |
| `DocumentReader` | Quitar el aviso de «el proveedor no entrega nada»: el `NullPointerException` siguiente acababa en el mismo fallo | La prueba exige que sea un fallo propio, sin causa envuelta |
| `Fields.Unreadable` | El constructor sin traza | Borrado: era una optimización que nada observaba |
| `ViewState` | El progreso, la referencia y el cotejo de un estado de lectura | `ViewStateTest` afirma todos los campos de cada estado |
| `ReportView`, en dispositivo | Dejar oculto el código del rechazo: la prueba leía su texto, no si se veía | `alteredDeliveryIsShownAsRejectedWithItsCode` afirma que está a la vista |

### Un defecto, y lo que el auditor no pudo reproducir

`CameraFeed` copiaba cada fila del plano de luminancia con `ByteBuffer.get`, que lanza `BufferUnderflowException` si el plano trae menos bytes de los que su tamaño promete. La captura de alrededor solo recogía `IllegalStateException` e `IllegalArgumentException`: la excepción habría cruzado al hilo del núcleo, que es el único que habla con el verificador, y lo habría terminado. No se ha visto ninguna cámara que lo haga (el auditor tampoco lo reprodujo), pero la imagen la entrega código ajeno. La comprobación está ahora en `LumaFrame`, que es Java puro: un plano que no contiene todas las filas, o con filas más cortas que la imagen, se rechaza entero antes de copiar nada, igual que una imagen de otro tamaño, y la lectura termina con su aviso. `LumaFrameTest` lo prueba con planos con relleno, cortos, con filas cortas y con un tamaño que desbordaría un `int`.

## Supervivientes

Dieciocho, todos equivalentes o sin nada que observar. Ninguno es una regla del producto.

| Fuente y línea | Mutación | Por qué sobrevive |
| --- | --- | --- |
| `BoundedInput.java:10` (4) | `8 * 1024` por `7`, `9`, `1023` o `1025` | Es el tamaño del trozo con el que se lee. Cambia cuántas lecturas parciales se hacen, no los bytes que se devuelven ni el tope |
| `DocumentReader.java:41` (2) | El texto de la excepción «No es un documento entregado por otra aplicación» | Diagnóstico. `Presenter` descarta la excepción y pinta el aviso del inicio; la aplicación no registra nada. Que se lanza sí tiene prueba |
| `DocumentReader.java:45` (2) | El texto de «El proveedor no entrega el documento» | Lo mismo |
| `ViewState.java:116` (2) | El texto de «Transición que este estado no admite» | Lo mismo: es el mensaje de un error de programación. Que se lanza tiene prueba, transición a transición |
| `Languages.java:76` | El bucle de `position` empieza en 0 y no en 1 | La posición 0 es «el del sistema», de etiqueta vacía. Solo la encontraría una elección vacía, que ya devuelve 0 al no encontrar nada |
| `Presenter.java:75` (2) | `finishedScan = -1` por `0` o `-2` | Es un centinela: «ninguna lectura ha terminado». Los identificadores de una lectura salen de un contador que empieza en 1, así que ninguno de los tres valores coincide nunca con uno |
| `PreviewGeometry.java:49` | `>` por `>=` al elegir si la imagen se ajusta al ancho o al alto | Solo difieren cuando la imagen y el hueco tienen la misma proporción, y entonces las dos ramas dan el mismo tamaño |
| `ReadPool.java:21` (2) | Los 30 segundos que vive un hilo sin lecturas, por 29 o 31 | Ajuste de recursos sin efecto en lo que se lee ni en el tope. Una prueba tendría que esperar medio minuto para ver morir un hilo |
| `ReadPool.java:27` | Hilos permanentes, 0 por 1 | Un hilo que no muere al quedar libre. El tope y el rechazo, que son la regla, tienen prueba |
| `Shown.java:33` | `2 * segments.size()` por `3 *` | Es la reserva del vector de marcas, que se recorta al número real antes de salir. Con `1 *` desborda y muere |

## Lo que solo cubre el dispositivo

Doce fuentes no se miden por mutación: `MainActivity`, `Screens`, `ReportView`, `Scanner`, `CameraFeed`, `LanguageMenu`, `SensitiveTextView`, `BackNavigation`, `Labels`, `VerifyApplication`, `NativeEngine` y `Core`. Las cubren las pruebas en dispositivo, que la integración continua ejecuta en cada cambio (`android / device`).

De ellas se mutó a mano una muestra dirigida, en un emulador de Android 15 (API 35, ARM64): una regla por mutante, ejecutando solo la prueba que la afirma, con una pasada de control sin mutar antes y otra después.

| Mutante | Fuente | Prueba que lo mata |
| --- | --- | --- |
| Sin `FLAG_SECURE` | `MainActivity` | Las tres `windowIs…` de `MainActivityTest` |
| La ventana vuelve a tener gestor de autorrelleno | `MainActivity` | `ForgottenVerdictTest.noViewOfTheVerdictCanOpenAnAutofillSession` |
| El «Abrir con» repetido desde recientes se abre otra vez | `MainActivity` | `documentReplayedFromRecentsIsNotCheckedAgain` |
| Una respuesta de permiso sin resultados cuenta como denegada | `MainActivity` | `cameraRequestThatWasInterruptedIsNotShownAsDenied` |
| La actividad da por entregado cualquier esquema | `MainActivity` | `pathNamedByAnotherAppInsteadOfADocumentIsNotRead` |
| Al salir del veredicto el recibo se queda en las vistas | `ReportView` | `ForgottenVerdictTest.readingCodesAfterAVerdictStartsWithNothingOfIt` |
| El código del rechazo no se enseña | `ReportView` | Sobrevivía. Muere con la afirmación nueva de `alteredDeliveryIsShownAsRejectedWithItsCode` |
| El carácter señalado no se resalta | `ReportView` | `markedCharactersAreShownAsTheirCodesWithAHighlightAndAName` |
| El progreso de la lectura no se pinta | `Screens` | `ScanScreenTest.progressIsWrittenOnceWhileTheSameFrameIsSeenAgain` |
| Cerrar el lector no suelta la cámara | `Scanner` | `ScanScreenTest.cancellingGivesTheCameraBackAndReturnsHome` |
| Elegir idioma no cambia el de la aplicación | `LanguageMenu` | `languageChosenAtHomeRewritesTheScreenInThatLanguage` |
| El vaciado no llega al núcleo | `NativeEngine` | `CoreContractTest.resetForgetsTheCheckedReceipt` |
| El puente no lee la respuesta del núcleo | `NativeEngine` | `CoreContractTest.initialDeliveryIsVerifiedWithItsReferenceAndPositions` |

Trece de trece mueren, uno de ellos gracias a una afirmación que faltaba. Los dos controles sin mutar pasan.

Una primera tanda ejecutó todas las pruebas de cada mutante, con el equipo muy cargado, y no sirve: junto a la prueba de la regla fallaban otras que necesitan el foco de la ventana o la tecla «atrás», por causas ajenas al mutante. De ahí que la muestra ejecute una sola prueba por regla y lleve controles.

Lo que esa muestra no toca queda afirmado solo por las pruebas en dispositivo tal como están, sin medida de cuánto protegen: la salida a segundo plano (`presenter.leave()`), el cierre de la pantalla (`presenter.close()`), la marca de contenido sensible del portapapeles, la tecla y el gesto de «atrás», los filtros del manifiesto y la geometría de la vista previa en pantalla.

## Dónde están los guiones

En `planning/mutacion/android14/`, fuera del repositorio como el resto de `planning/`:

- `mutar.py`: genera la lista de mutantes (`gen`) y la ejecuta con varios trabajadores (`run`).
- `Runner.java`: lanza las pruebas de la JVM con el lanzador de JUnit que ya trae el proyecto y se detiene en el primer fallo.
- `classpath.gradle`, `preparar.py` y `pruebas.sh`: sacan de Gradle las rutas de compilación y de prueba, copian lo que Gradle reescribe y compilan las pruebas para el arnés.
- `informe.py`: la tabla y la lista de supervivientes.
- `dispositivo.py`: la muestra en dispositivo.
- Los resultados, mutante a mutante, en archivos `.jsonl`.

## Alternativas descartadas

- **PIT.** Es la herramienta habitual para Java. Añade un complemento de Gradle y una veintena de artefactos a la verificación de dependencias, para medir diecisiete archivos. Descartada: el mutador propio son cuatrocientas líneas y no toca la compilación.
- **Robolectric para afirmar `FLAG_SECURE` en la JVM.** Una dependencia de pruebas con su propia imagen de Android para una afirmación de una línea que la prueba en dispositivo ya hace sobre la ventana de verdad. Descartada.
- **Un ejecutor de un solo hilo** para las lecturas, que es lo que proponía el auditor. Con un proveedor que no contesta nunca, todos los archivos siguientes esperarían detrás de él con «Comprobando…» en pantalla, sin fallo. Descartada: con cuatro hilos y sin cola, el que no cabe se dice.
- **Cancelar la lectura al dejar de estar vigente.** La apertura de un documento es una llamada al proveedor que no se puede interrumpir desde fuera con las API que usa la aplicación. No se hace; lo que sí se evita es empezar una lectura que ya nadie espera.
- **Dejar las guardas redundantes con un comentario.** Era la otra salida que ofrecía el auditor. Un comentario no impide que la guarda y la regla se separen; la regla vive ahora en un solo sitio.

## Consecuencias

- **Cambios que una persona puede ver.** Con cuatro lecturas colgadas por proveedores que no contestan, el quinto archivo da «No se pudo abrir ese archivo» en lugar de quedarse comprobando. Una cámara que entregara un plano de luminancia incompleto termina la lectura con «No se pudo usar la cámara» en lugar de cerrar la aplicación. Un progreso «0 de 0», que el núcleo no envía, sería un rechazo `MOBILE_UNREADABLE`. Nada más cambia en pantalla.
- `Presenter.Engine` cambia de firma. Lo implementan `NativeEngine` y los dos verificadores de pega de las pruebas; no es una interfaz pública.
- `Fields.Unreadable` es una excepción corriente: antes se construía sin traza, una optimización que ninguna prueba podía observar y que no se necesita en un camino que solo recorre una respuesta que no se entiende.
- La medida no cubre las doce fuentes de plataforma. Quien las toque tiene las pruebas en dispositivo y la muestra de arriba, no un porcentaje.

## Pruebas

- JVM, `testDebugUnitTest`: 371 pruebas, sin fallos ni omitidas (291 al empezar).
- `sh scripts/android.sh --lint --device`, macOS ARM64, con `ANDROID_SERIAL`: tres bibliotecas, APK, Android Lint con los avisos como errores y sin supresiones, permisos (solo `android.permission.CAMERA`) y las pruebas en dispositivo en un emulador sin ventana de Android 15 (API 35, ARM64) con `-camera-back emulated`: 87 pruebas, 86 ejecutadas y 1 omitida por versión, sin fallos.
- Mutación de las 17 fuentes: 1555 mutantes, 338 no compilan, 1199 muertos, 18 supervivientes justificados.
- Muestra en dispositivo: 13 mutantes, 13 muertos; controles sin mutar antes y después.
- Sin ejecutar: un teléfono real y su cámara; Android 10 a 14, 16 y 17; la integración continua (`android / apk` y `android / device`) sobre estos cambios, que no se han publicado; la mutación de las doce fuentes de plataforma más allá de la muestra.
