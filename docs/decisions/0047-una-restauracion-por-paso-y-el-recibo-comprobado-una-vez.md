# 0047 · Una restauración por paso de acción y el recibo comprobado una vez

Fecha: 26 de diciembre de 2026

## Contexto

La primera revisión de rendimiento (sobre `a763a8b0`, solo lectura) midió que el coste de cada acción sobre un expediente crece con el número de ampliaciones que guarda, y el de un intercambio completo, con su cuadrado. Con SQLCipher y disco reales, una ronda de ampliación pasaba de 145 ms a 2,2 s entre las primeras dieciséis ampliaciones y las últimas de 255. El caso extremo es legítimo: un recibo de 256 posiciones pedidas de una en una.

Había tres causas, y ninguna era del formato:

1. **Cada acción restauraba el expediente dos o tres veces.** No hay expediente en memoria entre acciones: cada caso de uso lo carga del almacén, y cargar es restaurar, con toda su verificación. Pedir una posición eran tres restauraciones (comprobar antes de preguntar, crear la petición y abrir el expediente para enseñarlo); incorporar una ampliación, otras tres.
2. **Cada entrega guardada comprobaba dos veces la firma del mismo recibo.** Una al leerlo y otra cuando la biblioteca de SD-JWT, al resolver las revelaciones, pedía comprobarlo de nuevo. Y todas las entregas de un expediente llevan el mismo recibo: con G ampliaciones, restaurar comprobaba 2·(G + 1) veces una firma que no puede dar dos respuestas. Perfilado sobre `cb5fa2b6` con 64 ampliaciones: la verificación de firmas era entre el 52 % y el 57 % de una restauración, y dos de cada tres eran del recibo.
3. **`segments()` reservaba un trozo por separador.** Un texto de 1 MiB hecho solo de puntos reservaba 32 MB antes de rechazarse. Hoy no se alcanza, porque el esquema del sobre exige tres segmentos antes de llegar ahí, pero la defensa dependía solo de ese patrón.

## Decisión

### 1. Quien guarda un expediente lo devuelve, y quien lo enseña no lo carga otra vez

Los casos de uso que guardan un expediente devuelven la copia que guardaron junto a su resultado (`cases::Outcome`): `make_request`, `cancel_request`, `reactivate_request`, `compare_receipt`, `accept_delivery`, `deny_request`, `grant_request` y `commit_initial`. `retry_export`, que no lo cambia, devuelve el que restauró para comprobar la salida. El controlador lo enseña con `cases::opened`, que solo lee del almacén las salidas reservadas, en lugar de abrirlo de nuevo con `open_case`.

La unidad es el **paso**: lo que el controlador hace de una vez. Una acción que no pregunta nada es un paso; una que pregunta dónde guardar o qué abrir son dos, antes y después de la respuesta (decisión 0037). Cada paso restaura el expediente como mucho una vez:

| Acción | Antes | Ahora |
|---|---|---|
| Pedir una posición a un archivo | 1 al comprobar + 2 al contestar | 1 + 1 |
| Pedir una posición como códigos | 3 | 1 |
| Cancelar, reactivar, cotejar | 2 | 1 |
| Incorporar una ampliación, o una entrega ya incorporada | 2 | 1 |
| Incorporar la entrega inicial de un expediente nuevo | 1 | 0 |
| Denegar una petición | 2 | 1 |
| Conceder a un archivo | 0 + 2 | 0 + 1 |
| Repetir una salida reservada a un archivo | 0 + 2 | 0 + 1 |
| Emitir la entrega inicial | 1 | 0 |
| Abrir un expediente, abrir un archivo de intercambio, enseñar una salida reservada | 1 | 1 |

Lo que se comprueba antes de preguntar se sigue comprobando antes de preguntar (decisión 0034), con el expediente de ese momento, y la respuesta trabaja con el de después: mientras la persona contesta el controlador queda libre y el expediente pudo cambiar. Por eso las dos mitades de una acción que pregunta siguen siendo dos restauraciones.

Pedir como códigos no pregunta nada: la petición se crea en el mismo paso, y crearla aplica la misma regla que la comprobación previa. Esa comprobación solo se hace ya cuando hay algo que preguntar.

### 2. El recibo se comprueba una vez por entrega, y una vez por restauración mientras sea el mismo

Que una firma valga depende solo de la clave y de los bytes firmados. La verificación recuerda el recibo que ya comprobó (`viewer::verify::Receipts`): su clave, sus bytes exactos, lo que declara y su contenido.

- **Dentro de una entrega**, la biblioteca de SD-JWT recibe el contenido del recibo que se acaba de comprobar, en vez de comprobar su firma otra vez. Si pidiera otro JWS, no se le daría por bueno.
- **Dentro de una restauración**, una entrega guardada cuyo recibo es byte a byte el ya comprobado, con la misma clave, no lo comprueba de nuevo. Si el recibo es otro, o la clave es otra, se comprueba entero y se rechaza donde se rechazaba.
- **Fuera de una restauración no se recuerda nada.** Cada entrega que llega se verifica con un registro vacío, y el expediente no guarda ningún recibo «ya comprobado» entre acciones.

Todo lo demás de cada entrega guardada se sigue verificando una por una: el sobre, la firma exterior con la clave del expediente, la clase y la versión, que el identificador sea el resumen del recibo que trae, las revelaciones contra el recibo y que las posiciones declaradas sean las reveladas. La comprobación propia de la fuente (firmar la emisión completa y verificarla como quien la recibe) no hereda nada: empieza con un registro vacío.

Se compara por bytes y no por identificador: el identificador es un resumen, y lo comprobado son unos bytes concretos. La clave forma parte de lo recordado porque en la fuente no es la misma por construcción: la entrega inicial se verifica con la clave de su sobre, y las ampliaciones, con la del expediente.

### 3. `segments()` pide un trozo más de los que caben

`splitn(SEGMENTS + 1, …)`: con cuatro trozos ya se sabe que sobra uno. El veredicto es el mismo y lo que se reserva no depende del texto.

## Alternativas descartadas

- **Guardar el expediente restaurado en la sesión, entre acciones.** Quitaría todas las restauraciones menos la primera, pero deja en memoria, mientras el almacén está abierto, la clave privada de emisión y todo el tramo, y obliga a decidir cuándo lo guardado deja de valer. Hoy nada del expediente sobrevive a la acción que lo usa.
- **Llevar el expediente comprobado a través del diálogo de guardar.** Ahorraría la segunda restauración de pedir a un archivo, pero mientras la persona elige el expediente puede cambiar (otra acción, una revocación): la respuesta trabajaría con una copia vieja.
- **Recordar el recibo comprobado dentro del expediente.** Ahorraría la comprobación del recibo al incorporar una ampliación nueva, a cambio de que un `ViewerCase` cargue con una copia del recibo y de una afirmación («ya se comprobó») que viviría más que la restauración que la respalda.
- **No reservar dos veces los bytes de cada ampliación** (la instantánea y la salida reservada) y **no leer la instantánea anterior al guardar**. La primera cambia la forma de lo guardado; la segunda es una lectura cifrada de lo que se va a sustituir, pequeña frente a una restauración. No se han tocado: quedan dichas en «Lo que sigue creciendo».

## Cambios de comportamiento

- **Ningún rechazo cambia de código ni de paso.** Las 458 pruebas del dominio que había pasaron sin tocar ninguna aserción (una llamaba a una función privada cuya firma cambia, y ahora usa la entrada pública).
- **Tras una acción que guarda, lo que se enseña es la copia que se guardó**, no una leída de nuevo. Antes, un almacén que no devolviera lo recién escrito se notaba en esa misma acción; ahora, al abrir el expediente la vez siguiente. La escritura sigue siendo una transacción con control de revisión, y el almacén sigue comprobando al cargar que lo restaurado es lo que dice haber guardado.
- **Menos eventos `document.read` del recibo (TRACE):** uno por entrega verificada en vez de dos, y uno por restauración del lector en vez de dos por entrega guardada. En la fuente, tres por restauración, tenga las ampliaciones que tenga.
- **Menos eventos `case.restored` y `case.load` (DEBUG) por acción**, los de la tabla de arriba.
- Formatos, esquemas, ejemplos, textos y la API IPC no cambian. `examples/interop/` no se ha tocado. Cambia la API Rust de `sealedlines-app`: los casos de uso citados devuelven `Outcome` o el expediente.

## Pruebas

Ninguna mide tiempo.

- `crates/desktop/src/tests/restores.rs`: cuenta los eventos `case.restored` de cada paso del controlador, con las dos mitades de una acción que pregunta por separado, y compara el expediente que queda en pantalla con el que da abrirlo del almacén. También fija lo que queda en pantalla cuando la salida comprometida no llega a escribirse y cuando no se puede dibujar como códigos: el expediente que la guarda, que nada probaba antes.
- `crates/app/src/tests/once.rs`: cada caso de uso restaura una vez y devuelve, byte a byte, lo que quedó guardado; enseñar un expediente ya restaurado da lo mismo que abrirlo y no restaura nada.
- `crates/protocol/src/source/tests/receipt_once.rs`: restaurar el lector lee el recibo una vez y la fuente tres, con cero, una o tres ampliaciones, y en los dos se verifica cada entrega guardada (`signature.verified`); cada entrega que llega de fuera lee su recibo una vez. Y los dos casos en que lo recordado no vale: una ampliación guardada con el recibo firmado por otra clave falla en la firma del recibo, en la fuente y en el lector; y un expediente guardado con la clave privada de otro, cuyo recibo ya comprobó la entrega inicial con la clave de su sobre, falla en la ampliación y no más tarde.
- `crates/protocol/tests/bounded.rs`: rechazar un compacto de 12 MiB de separadores reserva menos de 16 kB, contados con un asignador que solo suma. `crates/protocol/src/document/tests.rs` fija el borde: con dos separadores hay tres segmentos y con tres ya sobra uno.

## Medida

Antes es `cb5fa2b6` y después `b8d63768`, con las mismas sondas (que no entran en el repositorio), compiladas en publicación, cada copia con su propia carpeta de compilación. Recibo v1 o v2 de 256 mensajes de unos 200 bytes, una posición entregada de inicio y una ampliación por ronda. La máquina estuvo muy cargada por otros trabajos durante toda la medida, así que se da **tiempo de procesador del proceso** (usuario más sistema), que no depende de esa carga; el tiempo de reloj fue entre dos y seis veces mayor en las dos columnas.

Restaurar un expediente, en memoria (ms de procesador por restauración):

| Ampliaciones guardadas | Fuente, antes | Fuente, después | Lector, antes | Lector, después |
|---:|---:|---:|---:|---:|
| 0 | 6,5 | 5,5 | 1,6 | 1,1 |
| 16 | 32,8 | 14,5 | 27,5 | 9,8 |
| 64 | 113,1 | 44,7 | 105,7 | 40,5 |
| 128 | 209,7 | 82,8 | 201,6 | 75,5 |
| 255 | 404,4 | 154,6 | 395,4 | 149,8 |

De 1,56 ms por ampliación guardada a 0,59: 2,6 veces menos.

Una ronda completa por el controlador, con SQLCipher y disco reales (pedir a un archivo, abrir la petición en la fuente, conceder a un archivo, abrir la ampliación en el lector e incorporarla; ms de procesador por ronda, sin contar los cambios de modo):

| Ampliaciones | Antes | Después | Restauraciones por ronda |
|---:|---:|---:|---|
| 1–16 | 182 | 72 | de 10 a 7 |
| 17–32 | 491 | 160 | |
| 33–64 | 1005 | 306 | |
| 65–128 | sin dato | 658 | |

Entre 2,5 y 3,3 veces menos. El tramo de 65 a 128 no tiene dato de antes: esa ejecución terminó con un rechazo de escritura del almacén (`VAULT_WRITE`) en alguna ronda de ese tramo. Repetida con el diagnóstico activado, llegó a 128 sin ningún rechazo, y la de después también. No se ha reproducido ni se conoce su causa: ver «Lo que no se ha verificado».

La misma ronda por los casos de uso, sin controlador, que es lo que midió la revisión (cuatro restauraciones por ronda antes y después; aquí solo cuenta el punto 2):

| Ampliaciones | Antes | Después |
|---:|---:|---:|
| 1–16 | 92 | 57 |
| 17–32 | 219 | 123 |
| 33–64 | 434 | 234 |
| 65–128 | 905 | 450 |
| 129–255 | 1823 | 945 |

Cargar del almacén un expediente con 255 ampliaciones: de 450 a 182 ms la fuente y de 449 a 178 ms el lector. El tamaño de los almacenes no cambia (23,8 MB y 15,8 MB con 255 ampliaciones): lo guardado es lo mismo.

`segments()`: rechazar 1 MiB de separadores reservaba 67 MB contando cada petición al asignador (la revisión midió 32 MB de pico); ahora, menos de 16 kB con 12 MiB.

## Lo que no se ha verificado

- **El rechazo de escritura visto una vez.** Una de las tres ejecuciones largas de la sonda del controlador sobre el código de antes terminó con `VAULT_WRITE` entre las rondas 65 y 128, con la máquina a carga media de más de 150. No dejó más rastro que el código, no se repitió en las otras dos ejecuciones (una de antes, con diagnóstico, y una de después) y no apunta a nada de lo que aquí cambia. Queda sin explicar.
- Solo macOS ARM64. Nada de Windows ni de Linux, ni la aplicación con ventana.
- Los tiempos de reloj con la máquina libre: no la hubo.

## Lo que sigue creciendo

El coste de una acción sigue siendo proporcional al número de ampliaciones guardadas, y el de un intercambio completo, a su cuadrado: restaurar verifica cada entrega guardada, y eso no se ha debilitado. Lo que cambia es la constante. Quedan, sin tocar:

- Cada ampliación guardada lleva el recibo entero (unos 30 kB con 256 posiciones), y el almacén de la fuente guarda los mismos bytes otra vez como salida reservada.
- Cada guardado lee antes la instantánea anterior para comparar la revisión, y escribe la nueva completa.
- Las dos mitades de una acción que pregunta restauran cada una el expediente.
