# 0047 · Android Verify se cierra por mutación de lo que se prueba en la JVM, y lo que solo se ve en un dispositivo se dice

Fecha: 26 de diciembre de 2026. Revisada el 27 de diciembre de 2026, tras la decimoquinta auditoría: el orden entre dos líneas también se mide (abajo, «El orden»).

## Contexto

La decimocuarta auditoría (`planning/AUDITORIA-14-ANDROID-VERIFY.md`) dio a la aplicación de Android (`mobile/android`, [decisión 0023](0023-verificador-android.md)) un 10 en arquitectura y un 9,5 en código. No encontró ningún defecto del producto. Encontró un bloqueante (`FLAG_SECURE` sin ninguna prueba), nueve menores y dos mutantes que sobrevivían de los treinta que hizo a mano: dos textos de rechazo intercambiados.

Es la situación de la que salieron Rust ([decisión 0044](0044-los-rechazos-se-miden-por-mutacion.md)) e iOS ([decisión 0046](0046-la-aplicacion-de-ios-se-cierra-por-mutacion.md)): una muestra a mano no converge, y cerrar la lista de cada auditoría deja sin mirar lo que el auditor no muestreó.

## Decisión

### 1. El criterio de cierre

Una línea de las fuentes de producción de Android que no usan ninguna clase de Android está cerrada cuando cambiarla hace fallar una prueba de la JVM, o cuando consta aquí por qué no puede fallar ninguna. Lo mismo vale para el orden entre dos líneas seguidas: está cerrado cuando intercambiarlas hace fallar una prueba, o cuando consta aquí por qué da igual. Son 17 de las 29 fuentes y todo lo que decide: el estado y sus transiciones, la lectura de las respuestas del núcleo, los textos de cada código, la vida de la cámara y la lectura de documentos.

Las otras 12 son las que hablan con la plataforma (actividad, vistas, cámara, portapapeles, idioma del sistema y el puente JNI). Solo las pueden ejercitar las pruebas en dispositivo (`connectedDebugAndroidTest`), y no se miden por mutación completa: cada mutante es compilar, instalar y ejecutar en un emulador. De ellas se toma una muestra dirigida, una regla por mutante, y se dice cuál es (abajo, «Lo que solo cubre el dispositivo»).

No es parte de `scripts/android.sh` ni de `scripts/check.sh`. Se repite al cerrar una auditoría o al tocar esas fuentes.

### 2. Cómo se mide

No hay herramienta de mutación en el proyecto y no se añade ninguna: PIT necesitaría un complemento de Gradle y sus dependencias, con su entrada en la verificación de dependencias. El mutador es propio, en Python y sin dependencias, y vive fuera del repositorio (abajo, «Dónde están los guiones»).

**Qué se muta.** Cada fuente se lee en piezas (palabras, números, textos y signos; los comentarios no cuentan). Cada mutante es una sola sustitución de texto en una sola fuente. Trece operadores: los once de la medida original y dos de orden (`swap` y `order`), añadidos el 27 de diciembre:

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
| `swap`   | Dos sentencias seguidas del mismo bloque, intercambiadas; también las compuestas (`if`, `try`, `for`, un bloque). En un `switch`, solo dentro del mismo `case`  |
| `order`  | Los dos operandos de cada `&&` y de cada `\|\|`, intercambiados: el orden de dos comprobaciones de la misma condición                                             |

Una declaración sin valor (`byte[] bytes;`) no ejecuta nada: `swap` no la intercambia con ninguna sentencia y la salta, de modo que `A; T x; B;` da `T x; B; A;`. Así se generan «leer el archivo y después mirar la vigencia» y «cotejar y después mirar la vigencia», que el auditor hizo a mano.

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
| 2. El puerto `Engine` habla JSON                                        | `Presenter.Engine` devuelve `Report`, `ScanEvent` y `Comparison`. El JSON lo leen `Report.parse`, `ScanEvent.parse` y `Comparison.parse` con `Fields`, que son las cuatro clases que importan `org.json` y la única forma de construir una respuesta. `NativeEngine`, el adaptador del núcleo, les entrega el texto y devuelve lo leído; no lo lee él. `Presenter`, el estado de la aplicación, ya no sabe que existe                                                                                                                                                                                                                                                                                             |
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
| `Presenter.java:75` (2) | `finishedScan = -1` por `0` o `-2` | Es un centinela: «ninguna lectura ha terminado». Con `-2`, equivalente sin más: el contador de peticiones solo crece desde 0 y ningún identificador es negativo. Con `0`, **equivalente solo en producción, no visto desde el puerto**: 0 es el identificador del estado recién creado, y mientras el contador siga en 0 es el vigente, así que `frame(0, …)` llama al núcleo con `-1` y no lo llama con `0`. Ninguna prueba lo fija porque no es una regla: en producción `frame` solo lo llama la cámara de una lectura (`Screens.openCamera`, con el identificador de un estado de lectura), y una lectura nace de `scan()`, que antes incrementa el contador: su identificador es al menos 1. Además `VerifyApplication.newPresenter` llama a `home()` antes de entregar el estado, así que en la aplicación el contador nunca está en 0 con una pantalla enganchada |
| `PreviewGeometry.java:49` | `>` por `>=` al elegir si la imagen se ajusta al ancho o al alto | Solo difieren cuando la imagen y el hueco tienen la misma proporción, y entonces las dos ramas dan el mismo tamaño |
| `ReadPool.java:21` (2) | Los 30 segundos que vive un hilo sin lecturas, por 29 o 31 | Ajuste de recursos sin efecto en lo que se lee ni en el tope. Una prueba tendría que esperar medio minuto para ver morir un hilo |
| `ReadPool.java:27` | Hilos permanentes, 0 por 1 | Un hilo que no muere al quedar libre. El tope y el rechazo, que son la regla, tienen prueba |
| `Shown.java:33` | `2 * segments.size()` por `3 *` | Es la reserva del vector de marcas, que se recorta al número real antes de salir. Con `1 *` desborda y muere |

## El orden

La decimoquinta auditoría (`planning/AUDITORIA-15-ANDROID-VERIFY.md`, menor A-N1) intercambió las dos líneas de `Presenter.next()`, «invalidar la petición» y «encolar el vaciado del núcleo», y pasaron las 371 pruebas. No era equivalente: con el vaciado encolado antes de invalidar, una imagen de la lectura cancelada que el hilo del núcleo atienda justo detrás del vaciado todavía es de la petición vigente, se analiza y deja una trama en la sesión de la petición siguiente. Ninguno de los once operadores intercambiaba dos sentencias, así que la medida no podía verlo, y el criterio de cierre hablaba de una línea, no del orden entre dos.

Se añadieron los dos operadores de orden y se midieron sobre las mismas 17 fuentes, con las 376 pruebas de la JVM de esta revisión:

| Fuente | Mutantes | No compilan | Muertos | Supervivientes |
| --- | --- | --- | --- | --- |
| `BoundedInput.java` | 5 | 3 | 1 | 1 |
| `CameraGate.java` | 9 | 2 | 2 | 5 |
| `CameraLifecycle.java` | 12 | 4 | 5 | 3 |
| `Comparison.java` | 4 | 3 | 0 | 1 |
| `DocumentReader.java` | 3 | 2 | 0 | 1 |
| `Fields.java` | 10 | 10 | 0 | 0 |
| `Languages.java` | 9 | 6 | 1 | 2 |
| `LumaFrame.java` | 8 | 1 | 2 | 5 |
| `Presenter.java` | 37 | 13 | 9 | 15 |
| `PreviewGeometry.java` | 6 | 4 | 1 | 1 |
| `Report.java` | 19 | 9 | 0 | 10 |
| `ScanEvent.java` | 16 | 5 | 0 | 11 |
| `Segment.java` | 30 | 8 | 0 | 22 |
| `Shown.java` | 13 | 4 | 2 | 7 |
| `ViewState.java` | 11 | 4 | 1 | 6 |
| **Total** | 192 | 78 | 24 | 90 |

`ReadPool.java` y `Texts.java` no dan ninguno: no tienen dos sentencias seguidas en un mismo bloque ni un `&&` o un `||`. Por operador: `swap`, 152 mutantes, 78 no compilan, 23 mueren y 51 sobreviven; `order`, 40 mutantes, 1 muere y 39 sobreviven. Ninguno murió por plazo y ninguno quedó sin medir.

Las cifras se leen distinto que las de arriba. Un intercambio que compila y no cambia nada es lo normal, no la excepción: la mayoría de las parejas de sentencias seguidas son independientes (dos asignaciones de un constructor) y los operandos de casi todas las condiciones son comparaciones sin efectos. De los 114 que compilan mueren 24, y los otros 90 son equivalentes, uno a uno, abajo. Lo que la medida aporta no es el porcentaje sino que cada pareja ha sido mirada.

### Lo que encontró

| Dónde | Qué se podía intercambiar sin que fallara nada | Qué se hizo |
| --- | --- | --- |
| `Presenter.next()`, líneas 259 y 260 | Encolar el vaciado del núcleo antes de invalidar la petición (A-N1) | Prueba: `requestIsInvalidatedBeforeTheCoreIsEmptiedForTheNextOne`, con un hilo de núcleo propio que ejecuta cada tarea al recibirla y entrega detrás una imagen de la lectura abierta. Con el código, el núcleo recibe solo `reset`; con el intercambio, `reset` y después `scanFrame` |
| `Presenter.show()`, líneas 271 y 272 | Pintar el estado nuevo antes de guardarlo. **No era equivalente y nadie lo había visto**: el campo de la referencia avisa de cada texto que se le escribe (`ReportView`, `afterTextChanged`), también del que le escribe la pantalla al pintar. Al volver al inicio el campo se vacía; si el estado guardado sigue siendo el veredicto, ese aviso es «la persona corrige la referencia», y el veredicto que se acaba de olvidar se vuelve a pintar encima del inicio | Prueba: `stateChangesBeforeItIsPaintedSoTheViewWritingBackCannotBringTheVerdictBack`, con una pantalla que devuelve al estado lo que le pintan, como el campo de verdad. Comprobado aparte que, sin la afirmación directa `assertSame`, el intercambio falla igual: `expected: <HOME> but was: <RESULT>` |
| `CameraLifecycle.end()`, líneas 55 y 56 | Cerrar el dispositivo antes de dar la lectura por terminada: un dispositivo que avise de un fallo mientras se cierra provocaría un segundo aviso a quien lee | Prueba: `deviceThatFailsWhileItIsBeingClosedFindsTheReadingAlreadyEnded`. En la aplicación los avisos de la cámara llegan encolados en el hilo del núcleo, no dentro de `close()`; la regla está en el comentario de `fail()` («el aviso se da una sola vez») y ahora no depende de eso |

Ninguno de los tres era un defecto que una persona pudiera ver hoy: el código tenía el orden correcto. Los dos primeros eran órdenes de los que depende una garantía del producto y que se podían invertir sin que fallara nada.

Los otros 21 intercambios que mueren ya tenían prueba. Entre ellos, los que hizo a mano el auditor: mirar la vigencia después de leer el archivo (`fileOfARequestAlreadyReplacedIsNotEvenRead`) y después de cotejar (`comparisonOfAReplacedScreenNeverReachesTheCoreOfItsSuccessor`).

### Supervivientes del orden

Noventa, todos equivalentes. Las líneas son la de la primera de las dos sentencias, o la de la condición.

| Fuente y líneas | Intercambio | Por qué da igual |
| --- | --- | --- |
| `Comparison.java:27`; `DocumentReader.java:34`; `Languages.java:36`; `LumaFrame.java:17`, `:18`; `Presenter.java:90`, `:91`, `:92`, `:93`; `Report.java:41`, `:42`, `:62`, `:63`, `:64`, `:65`; `ScanEvent.java:30`, `:31`, `:32`, `:33`; `Segment.java:29`; `Shown.java:22`, `:23`; `ViewState.java:57`, `:58`, `:59`, `:60`, `:61`, `:62` (28) | Dos asignaciones seguidas de un constructor | Cada una copia un parámetro a un campo distinto y ninguna lee un campo. En `LumaFrame.java:18` el tamaño del búfer se calcula con los parámetros, no con los campos |
| `BoundedInput.java:16`; `PreviewGeometry.java:43`; `Presenter.java:219`; `Shown.java:31`, `:32`, `:33` (6) | Dos declaraciones locales seguidas, cada una con su valor | Ninguna usa a la otra ni tiene efectos: un objeto nuevo, la lectura de un campo o una cuenta con los parámetros |
| `Presenter.java:216` | La guarda «referencia en blanco» de `compare()` y `long ticket = state.ticket` | La segunda solo lee un campo; si la guarda sale, el valor no se usa |
| `Presenter.java:190` | `ScanEvent read = event` y el `if` que anota la lectura terminada | La primera solo da otro nombre a `event`, que ya no cambia |
| `Report.java:111` | La guarda «lista vacía» y `new ArrayList<>()` | Crear la lista no tiene efectos; si la guarda lanza, se descarta |
| `Report.java:118` | La guarda de la posición y `boolean revealed = …` | `has` solo consulta el objeto leído |
| `CameraGate.java:34`; `CameraLifecycle.java:43`, `:54` (3) | Dos asignaciones seguidas a campos distintos (`on` y `ticket`; `phase` y `device`) | Ninguna lee el campo de la otra y entre las dos no se llama a nada |
| `Shown.java:39` | Anotar el fin de la marca y añadir lo hablado | La marca se toma de `text` y lo hablado va a `spoken`: dos acumuladores distintos, y `named` no toca ninguno |
| `Shown.java:42` | Añadir el trozo a `text` y a `spoken` | Dos acumuladores distintos |
| `Presenter.java:307` (sentencias) | En `scanned`, «ya no es la lectura vigente» y «es el mismo progreso» | Las dos salen sin pintar y ninguna tiene efectos: se sale si se cumple cualquiera, en cualquier orden. `state.progress` existe en todos los estados |
| `Report.java:117`; `ScanEvent.java:60`, `:61`; `Segment.java:48` (4) | Dos comprobaciones seguidas de una respuesta del núcleo (`only`, `integer`, la guarda siguiente) | Las dos rechazan con la misma excepción, `Fields.Unreadable`, sin mensaje ni dato: la respuesta se rechaza si falla cualquiera, y quien la recibe no puede saber cuál |
| `Segment.java:49` | La guarda «texto o código, uno solo» y añadir el trozo a la lista | Si la guarda falla, añadir antes o lanza la misma excepción (falta el campo) o añade a una lista local que la excepción siguiente descarta |
| `Presenter.java:103` | En `attach`, guardar la pantalla y pintarle el estado | Solo se distinguirían si pintar volviera a entrar en el estado y este cambiara. La única vuelta es el campo de la referencia, que avisa del texto que le acaban de pintar: es la referencia del estado, y `reference()` no hace nada con la misma |
| `Presenter.java:191` | En `frame`, anotar la lectura terminada y encolar el resultado para el hilo principal | `finishedScan` solo se lee en el hilo del núcleo, que es el que está ejecutando las dos sentencias; lo encolado se ejecuta en otro hilo y no lo lee |
| `CameraGate.java:14`, `:22` (2), `:31`; `CameraLifecycle.java:67`; `Languages.java:73`; `LumaFrame.java:31` (2), `:43`; `Presenter.java:174`, `:181`, `:205`, `:307`, `:326`; `Report.java:122`; `ScanEvent.java:64` (2), `:81`, `:82`, `:83`; `Segment.java:97`, `:100` a `:116` (17), `:121` (39) | Los dos operandos de un `&&` o de un `\|\|` | Los dos operandos son comparaciones o consultas sin efectos que no pueden lanzar: ninguno protege al otro. Comparan enteros, enumerados o textos que nunca son `null` (`state.reference`, `code`), o llaman a funciones puras (`current`, `reading`, `within`, `has`, `holds`). En `ScanEvent.java:81` a `:83`, `other` se desreferencia en los dos operandos. El único `&&` en que un operando protege al otro es `ViewState.java:111` (`report` es `null` fuera del veredicto), y ese muere |

### Lo que el orden no mide

- **Solo parejas seguidas.** No se mueve una sentencia dos puestos, ni fuera de su bloque, ni se intercambian dos `case` de un `switch` o dos `catch`. En estas fuentes no hay cadenas `else if`.
- **El orden de los miembros de una clase** (campos con valor inicial) no se intercambia.
- **Los que no compilan son muchos, 78 de 192**, y entre ellos hay órdenes que importan y que el compilador protege: no se puede abrir el documento antes de mirar su esquema (`DocumentReader.java:40`) ni devolver un resultado antes de exigir el estado (`ViewState`) sin que quede código inalcanzable. El auditor hizo el primero a mano (su mutante A3), y muere.
- **Las doce fuentes de plataforma** siguen sin mutar. Sus parejas se revisaron a mano (abajo).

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

### El orden en las doce fuentes de plataforma, a mano

No se mutaron. El 27 de diciembre se leyeron enteras buscando parejas de sentencias seguidas cuyo orden importa, y para cada una se buscó la prueba en dispositivo que fallaría con el intercambio. **Esas pruebas no se ejecutaron en esta revisión, ni con el código ni con ningún intercambio**: es lectura, no medida.

| Fuente | Pareja | Qué pasaría al intercambiarla | Prueba en dispositivo |
| --- | --- | --- | --- |
| `MainActivity.onResume` | `foreground = true` y pintar | Tras girar, la pantalla se pintaría «en segundo plano» y la cámara no volvería a abrirse | `ScanScreenTest.previewFitsTheUprightImageInTheFourOrientationsAndTheReadingGoesOn`, `halfTurnKeepsTheSameScreenAndTheSameCamera` |
| `MainActivity.onPause` | `foreground = false` y pintar o salir | Al girar no se soltaría la cámara de la pantalla que se va | Las mismas dos; ninguna afirma por separado «se soltó antes de girar» |
| `MainActivity.onCreate` | Crear `screens` y `back` antes de `presenter.attach(this)` | `attach` pinta: fallo al arrancar | Todas |
| `MainActivity.onCreate` | `presenter.attach(this)` y abrir lo que trae el `Intent` | Nada: el estado se pinta al engancharse | — (equivalente) |
| `MainActivity.onCreate` | `FLAG_SECURE` antes de `setContentView` | Nada observable: las dos ocurren antes de que la ventana se muestre | — (las tres `windowIs…` leen el indicador después) |
| `MainActivity.onDestroy` | `detach()` antes de `close()` | El inicio se pintaría en una actividad que se destruye | **Ninguna** |
| `MainActivity.onRequestPermissionsResult` | La guarda «sin resultados» antes de leer `results[0]` | Excepción al retirarse la petición de permiso | `cameraRequestThatWasInterruptedIsNotShownAsDenied` |
| `MainActivity.openFromIntent` | La guarda de la acción y la del historial | Un `Intent` explícito con otra acción y un documento se abriría | **Ninguna**: las pruebas solo envían `ACTION_MAIN` sin datos y `ACTION_VIEW` |
| `MainActivity.onEditorAction` | La guarda «Hecho» antes de cotejar | Cualquier acción del teclado cotejaría | **Ninguna**: solo se prueba «Hecho» |
| `Screens.render` | Soltar la cámara al principio y encenderla al final | Solo se distinguen si una lectura sustituye a otra en el mismo pintado, y la aplicación pasa siempre por el inicio. La regla está en `CameraGate`, medida en la JVM | — |
| `ReportView.clear` | La guarda «nada pintado» antes de `shown = null` | No se vaciaría nunca | `ForgottenVerdictTest.backLeavesNothingOfTheReceiptInAnyView` y las demás de esa clase |
| `ReportView.showVerdict` | El `switch` que escribe el veredicto antes del título del panel | La accesibilidad anunciaría el veredicto anterior | `verdictIsThePaneTitleThatAccessibilityAnnounces` |
| `ReportView.showReceipt` | Vaciar la lista antes de llenarla | No quedaría ninguna posición | `deliveryOfferedByAnotherAppIsCheckedAndShownWithEveryPosition` |
| `ReportView.showReference` | Escribir la referencia y llevar el cursor al final | El cursor quedaría al principio | **Ninguna** |
| `Scanner.open` | La guarda «no hay cámara» antes de crear `CameraFeed` | Excepción en un dispositivo sin cámara | **Ninguna**: las pruebas de cámara se omiten sin cámara trasera |
| `Scanner.close`, `surfaceChanged` | La guarda (`closed`, `started`) antes de marcar | No se cerraría o no se abriría nunca | `ScanScreenTest.cancellingGivesTheCameraBackAndReturnsHome`, `CameraReleaseTest`, las tres |
| `CameraFeed.start` | Crear el lector de imágenes antes de darle quien las analiza | Excepción al empezar la lectura | `CameraReleaseTest.readingDeliversImagesAndGivesTheCameraBackWhenItEnds` |
| `CameraFeed.stop`, `fail` | Cerrar el dispositivo antes que el lector de imágenes | Avisos de la cámara en el registro del sistema; nada en pantalla | **Ninguna** |
| `CameraFeed.analyse` | La guarda «imagen nula» antes de leerla; «no cabe» antes de entregar | Excepción en el hilo del núcleo; o una imagen a medias entregada antes del aviso | La primera, quizá `readingDeliversImages…` (depende de que la cámara entregue un aviso sin imagen); la segunda, **ninguna** (`LumaFrameTest` prueba el rechazo, no que no se entregue) |
| `LanguageMenu.attach` | El adaptador antes de la selección; la selección antes del oyente | Sin adaptador la selección no tiene dónde aplicarse y el selector quedaría en «el del sistema» con otro idioma elegido (por lectura de `Spinner`, no ejecutado). El oyente antes de la selección da igual: ignora la posición ya elegida | `languageChosenAtHomeRewritesTheScreenInThatLanguage` (afirma la posición tras recrearse) |
| `SensitiveTextView.onTextContextMenuItem` | La guarda «nada seleccionado» antes de copiar; marcar el contenido como sensible antes de entregarlo al portapapeles | Se copiaría un texto vacío; o el contenido llegaría sin la marca | `copyingWithNothingSelectedLeavesTheClipboardAlone`; `copyingRevealedTextMarksItAsSensitiveAndNeverCarriesTheCharacter` |
| `BackNavigation.setEnabled` | Crear el aviso de «atrás» antes de registrarlo; retirarlo antes de olvidarlo | Se registraría o retiraría `null` | **Ninguna ejecutada**: esa rama es de API 36 y el emulador de la integración continua es API 35 |
| `VerifyApplication.onCreate` | Arrancar el hilo del núcleo antes de pedir su `Looper` | La aplicación no arranca | Todas |
| `Labels`, `NativeEngine`, `Core` | — | No tienen parejas cuyo orden importe | — |

## Dónde están los guiones

En `planning/mutacion/android14/`, fuera del repositorio como el resto de `planning/` (los del orden, en `planning/mutacion/android15/`: el mismo `mutar.py` con `swap`, `order` y la orden `gen-orden`, más `orden.sh`, que lo mide de una vez):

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
- La medida no cubre las doce fuentes de plataforma. Quien las toque tiene las pruebas en dispositivo, la muestra de arriba y la lista de parejas revisadas a mano, no un porcentaje. Varias de esas parejas no tienen ninguna prueba; la tabla dice cuáles.
- La medida original (los once operadores) no se repitió entera el 27 de diciembre: las fuentes de producción no han cambiado y solo se añadieron pruebas, así que lo que moría sigue muriendo. Se repitieron sus 18 supervivientes con las 376 pruebas y siguen siendo los 18.

## Pruebas

Las cuatro primeras líneas son del 26 de diciembre; las tres siguientes, de la revisión del 27.

- JVM, `testDebugUnitTest`: 371 pruebas, sin fallos ni omitidas (291 al empezar).
- `sh scripts/android.sh --lint --device`, macOS ARM64, con `ANDROID_SERIAL`: tres bibliotecas, APK, Android Lint con los avisos como errores y sin supresiones, permisos (solo `android.permission.CAMERA`) y las pruebas en dispositivo en un emulador sin ventana de Android 15 (API 35, ARM64) con `-camera-back emulated`: 87 pruebas, 86 ejecutadas y 1 omitida por versión, sin fallos.
- Mutación de las 17 fuentes: 1555 mutantes, 338 no compilan, 1199 muertos, 18 supervivientes justificados.
- Muestra en dispositivo: 13 mutantes, 13 muertos; controles sin mutar antes y después.
- 27 de diciembre. JVM, `testDebugUnitTest`: 376 pruebas, sin fallos ni omitidas. Las cinco nuevas: las tres de «Lo que encontró» del orden y dos casos de `LanguagesTest.regionalSettingSelectsItsLanguage` con una extensión o un uso privado detrás de la variante (`ca-valencia-u-nu-latn`, `ca-ES-valencia-x-privat`). Cierran el hueco que el auditor señaló sin contarlo: tratar «valencia» solo como última subetiqueta pasaba todas las pruebas, y ahora falla (comprobado con ese mutante).
- 27 de diciembre. Mutación del orden en las 17 fuentes: 192 mutantes, 78 no compilan, 24 muertos, 90 supervivientes justificados. Los 18 supervivientes de la medida original, repetidos con las 376 pruebas: 18.
- 27 de diciembre. `sh scripts/android.sh --lint` (tres bibliotecas, APK, Android Lint, permisos). **Sin `--device`: ninguna prueba en dispositivo se ejecutó en la revisión**, tampoco para la tabla del orden en las fuentes de plataforma.
- Sin ejecutar: un teléfono real y su cámara; Android 10 a 14, 16 y 17; la integración continua (`android / apk` y `android / device`) sobre estos cambios, que no se han publicado; la mutación de las doce fuentes de plataforma más allá de la muestra.
