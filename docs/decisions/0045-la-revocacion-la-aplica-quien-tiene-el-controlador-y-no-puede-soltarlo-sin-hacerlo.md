# 0045 · La revocación la aplica quien tiene el controlador, que no puede soltarlo sin hacerlo

Fecha: 24 de diciembre de 2026

## Contexto

La undécima auditoría de Rust (B: `store`, `desktop`, `verifier`, `mobile`, `ios` y `src-tauri`; solo lectura, sobre `7acae2df`) dio 10 en arquitectura y 9 en código, con un bloqueante y cuatro menores.

El bloqueante (B1), reproducido con una pausa inyectada: una revocación podía perderse y dejar el almacén abierto. `settled_controller` tomaba el candado del controlador y **consumía** la marca `revoked` antes de `begin`. Si la revocación llegaba entre tomar el candado y consumirla, encontraba el candado ocupado, dejaba la marca y se iba; la acción recogía la marca, cerraba un almacén que aún no estaba abierto y, si era un desbloqueo, lo abría después. Ni `settle` ni el vigilante veían ya nada. Si el aviso era una suspensión, el equipo se dormía con el almacén abierto.

Es la tercera auditoría seguida que encuentra una carrera en el mismo protocolo: la 9 (la primera mitad no aplicaba la marca al preguntar), la 10 (el orden entre la marca y el permiso de cámara) y la 11 (la marca consumida antes de abrir). Cada arreglo añadió una mirada más a la marca y un comentario que afirmaba que ya no quedaba ningún orden malo. El patrón dice que el fallo no estaba en ninguna mirada concreta, sino en el diseño: una marca atómica que cualquiera puede borrar, un candado que quien revoca no puede esperar y un vigilante que recoge lo que se escape. Con ese diseño, que no quede ventana depende de revisar a mano todos los órdenes cada vez que se toca.

## Por qué el diseño anterior dejaba ventanas

Tenía tres propiedades que, juntas, no se pueden cerrar con más miradas:

1. **La marca se borraba.** Quien la consumía (`swap`) se comprometía a cerrar, pero nada le impedía abrir después, dentro de la misma toma del candado. Eso es B1.
2. **Mirar la marca y soltar el candado eran dos pasos.** Entre la última mirada y soltar siempre cabía una revocación, que encontraba el candado ocupado por alguien que ya no iba a mirar. Se dejaba al vigilante, hasta un segundo después, o al siguiente que tomara el candado, que podía ser un desbloqueo.
3. **`Busy` no decía quién iba a cerrar.** La revocación no podía saber si el dueño que encontró miraría la marca o ya lo había hecho.

El cambio propuesto en el informe (mirar sin consumir en `settled_controller` y retirar la marca al cerrar con el candado libre) arregla el orden reproducido, pero conserva las propiedades 2 y 3: la revocación posterior a la última mirada seguía dependiendo del vigilante, y un desbloqueo que estuviera en cola detrás de la acción revocada abría el almacén sin que nadie lo cerrara (pulsar dos veces «Abrir» y que el equipo se suspenda durante la primera derivación de clave). No se aplicó.

## Decisión

### 1. Una puerta, una cuenta que solo crece y un único sitio donde se suelta

La marca desaparece. En su lugar hay una **puerta** (`session::hold::Gate`, tras un `Mutex` propio) que guarda dos cosas: cuántas revocaciones han llegado desde el arranque y el permiso de cámara. La puerta se toma un instante y nunca durante un trabajo.

El controlador tomado es un tipo (`session::hold::Hold`): el candado, y `seen`, la cuenta de revocaciones que ese dueño tiene por aplicadas.

Estado y accesos:

| Dato | Vive en | Quién lo escribe | Con qué tomado | Quién lo lee |
|---|---|---|---|---|
| `revocations` | puerta | `enforce_lock` (suma uno; nadie resta) | la puerta | `run` al entrar; `settle_when_free` antes de probar el candado; `Hold::closed_if_revoked`, `Hold::catch_up` y `Hold::leave` |
| `reader_open` | puerta | `enforce_lock` (lo retira); `Hold::leave` (lo que diga la vista); `close_poisoned` (lo retira) | la puerta | `reader_is_open`, para decidir el permiso de la vista web |
| `seen` | cada `Hold` | `Hold::catch_up`, pegado al cierre del almacén | el controlador (es de su dueño) | `Hold::closed_if_revoked`, `Hold::leave` |
| el almacén | `Controller` | `begin`, `resume`, `lock`, `view` | el controlador | lo mismo |

Reglas, en orden:

- **R1. Orden de los candados**: turno, controlador, puerta. Con la puerta tomada no se espera a ningún otro: solo se prueba el controlador (`try_lock`) y se suelta el controlador. No hay ciclo de espera.
- **R2. Quien revoca** (`enforce_lock`), con la puerta tomada: suma uno, retira la cámara y prueba el controlador. Si lo consigue, suelta la puerta, cierra el almacén y sale como cualquier dueño (R4). Si no, responde `Busy` y suelta la puerta.
- **R3. Quien va a tomar el controlador cuenta antes las revocaciones.** Una acción las cuenta al entrar en `run`, antes de pedir turno, y usa esa cuenta en sus dos mitades y en la mirada previa al diálogo. El vigilante, antes de probar el candado. Quien revoca, en su propia anotación. Esa cuenta es el `seen` inicial.
- **R4. El controlador solo se suelta en `Hold::leave`**, con la puerta tomada y si `revocations == seen`; en ese mismo instante se publica la cámara que corresponde a la vista. Si no coinciden, `leave` devuelve el controlador sin soltar; `catch_up` cierra el almacén y avanza `seen`, y se vuelve a intentar.
- **R5. `seen` solo avanza en `catch_up`**, que es privado del módulo, y después de avanzar no se ejecuta nada que pueda abrir un almacén: solo `view` y `leave`.
- **R6. Antes de empezar**, la acción cierra el almacén si la cuenta ya no es la de su entrada (`closed_if_revoked`), sin dar nada por aplicado: así no trabaja sobre un almacén que debía estar cerrado, y si abre uno, R4 lo cierra.

### 2. Por qué no deja ventana

Sea una revocación R, con su tramo de puerta G (anotar, retirar la cámara, probar el controlador). Todas las lecturas y escrituras de la cuenta ocurren con la puerta tomada, así que cualquier otra operación de puerta es entera anterior o entera posterior a G.

- **R encuentra el controlador libre.** Lo tiene ella: cierra y sale por R4.
- **R encuentra el controlador tomado por un dueño H.** H lo tenía en un instante de G. H contó antes de tomarlo (R3), y contar es una operación de puerta: fue anterior a G, así que su `seen` no incluye a R. H solo puede soltar en `leave` (R4), que es otra operación de puerta: posterior a G, y entonces la cuenta ya incluye a R. Para soltar necesita `seen` igual a la cuenta, y `seen` solo avanza en `catch_up`, que cierra el almacén y tras el cual nada lo abre (R5). Luego **H suelta el controlador con el almacén cerrado**. `Busy` significa exactamente eso.
- **La cámara.** Solo se concede en `leave`, con la cuenta igual a `seen` y la vista del lector. Una revocación anterior a ese instante está en la cuenta, luego `catch_up` cerró y la vista que se publica es la del almacén cerrado. Una posterior retira la cámara después, con la misma puerta. No hacen falta dos miradas.
- **La orden que estaba en cola.** Una acción que entró antes que R y toma el controlador después de que otro la aplicara tiene un `seen` anterior a R: cierra antes de empezar (R6) y al soltar (R4). Un desbloqueo en cola no abre una sesión que sobreviva a la revocación.

No queda ninguna revocación «pendiente»: con el controlador libre, todas están aplicadas. El vigilante ya no recoge nada atrasado; sigue aplicando la inactividad, cerrando un controlador envenenado y recordando el estado a la interfaz.

Lo que el compilador sostiene y lo que no: el candado del controlador es un campo privado de `Hold` y solo `leave` lo suelta; `catch_up` es privado. Que `Hold` se suelte sin pasar por `leave` solo ocurre si la acción falla con él tomado, y entonces el candado queda envenenado: el siguiente que lo tome cierra el almacén y ninguna acción que abra pasa (`controller_for`), como antes. Que tras `catch_up` no se abra nada es una regla de dos funciones (`release` y `catch_up`) de un archivo de menos de doscientas líneas, no una propiedad de todo `session.rs`.

### 3. La pregunta se decide en un solo sitio

La decisión 0041 hacía que la primera mitad, si al ir a preguntar encontraba el almacén cerrado, terminara ella la acción con `resume(pregunta, None)`. La 0043 añadió después la mirada previa al diálogo (`still_awaits`), que pregunta al núcleo si sigue esperando la respuesta. Con las dos, el mismo caso se decidía en dos sitios. Queda uno: la primera mitad suelta siempre por `Hold::release_to_ask`, cerrada o no, y es la mirada la que decide que no se pregunta; la segunda mitad recibe del núcleo la misma respuesta «bloqueado» (`UI_LOCKED`). El resultado para la persona es el mismo y `Hold` no necesita saber qué es una pregunta. `ask_unless_revoked` desaparece: la mirada no puede soltar el controlador con una revocación sin aplicar.

### 4. Lo que sigue pudiendo pasar, y no es un fallo

- **El diálogo se abre sobre una sesión recién cerrada.** La revocación que llega después de la mirada previa (`still_awaits`) encuentra el controlador libre y cierra en el acto, con el diálogo en pantalla o a punto de abrirse; el núcleo descarta lo que la persona elija. Impedirlo exigiría retener el candado ante la persona, que es lo que la decisión 0037 quitó.
- **Un desbloqueo posterior a la revocación abre una sesión nueva.** La revocación es un aviso, no un estado: quien pide abrir después de ella abre.
- **Una acción más vieja que una revocación cierra una sesión más nueva.** Si una acción entró antes de la revocación, esperó turno, y entretanto otra posterior volvió a abrir, la vieja cierra esa sesión al llegarle el turno. Falla hacia cerrado; la persona vuelve a abrir.
- **`Busy` tras agotar el plazo** (`session.revoke_pending`) significa que la acción sigue en curso: cerrará al terminar, sin esperar al vigilante. Lo más largo con el candado tomado es derivar una clave.
- **La acción que cruza una revocación termina su trabajo y después cierra.** Una importación cuya segunda mitad ya tenía el controlador se completa; un desbloqueo deriva la clave, abre y cierra sin que nadie llegue a usar el almacén.

### 5. Cruces y su prueba

Todos en `src-tauri/src/session/tests/`, sobre el adaptador real y un almacén SQLCipher, sin ventana. Los puntos de pausa (`session/probe.rs`, solo en pruebas; el producto no compila ni el tipo ni las llamadas) dejan que la prueba intercale la revocación en el mismo hilo, en el punto exacto: no hay `sleep` ni azar. Ninguno está dentro de la puerta.

| # | La revocación llega… | Encuentra | Qué pasa | Prueba |
|---|---|---|---|---|
| 1 | antes de que la acción entre | libre | cierra ella; el desbloqueo posterior abre una sesión nueva | `crossings::revocation_before_an_action_does_not_close_the_session_it_opens` |
| 2 | con la acción ya entrada, sin turno ni controlador (`Entered`) | libre | cierra ella; el desbloqueo no deja abierto lo que abre | `crossings::revocation_after_the_action_entered_closes_what_it_opens` |
| 3 | con la acción en cola detrás de otra que la aplica | tomado por la otra | la otra cierra; la de la cola cierra lo que abre | `crossings::unlock_queued_behind_a_revoked_action_does_not_stay_open` |
| 4 | antes que una acción que luego encuentra una sesión más nueva | libre | la acción vieja cierra antes de empezar y responde `UI_LOCKED` | `crossings::action_older_than_a_revocation_does_not_work_on_a_later_session` |
| 5 | con el controlador tomado y `begin` sin empezar (`Taken`): **B1** | tomado | el desbloqueo cierra lo que abrió | `crossings::revocation_between_taking_the_controller_and_unlocking_is_not_lost`; con lector, `crossings::revocation_during_an_action_never_leaves_the_camera_granted` |
| 6 | dentro de `begin` (reloj con trampa) | tomado | la acción cierra; sin diálogo; el fallo de la acción se conserva | `crossings::revocation_while_the_store_is_being_opened_is_not_lost`, `first_half::revocation_during_the_first_half_never_opens_the_dialog`, `unfinished_wipe::*` |
| 7 | tras `begin`, antes de poner al día (`Begun`) | tomado | la acción cierra | `crossings::revocation_after_unlocking_and_before_settling_is_not_lost`, `first_half::revocation_after_begin_and_before_settling_opens_no_dialog` |
| 8 | cuando el dueño ya va a soltar (`Leaving`) | tomado | `leave` no suelta; cierra y la cámara no se concede. La cámara se retira al revocar, sin esperar al dueño | `crossings::revocation_racing_the_release_of_the_unlock_is_not_lost`, `crossings::revocation_during_an_action_never_leaves_the_camera_granted`, `crossings::revocation_withdraws_the_camera_at_once_even_with_the_controller_taken` |
| 9 | cuando la primera mitad va a soltar para preguntar (`Leaving`) | tomado | sale cerrada; la mirada lo ve, no se pregunta, `UI_LOCKED` | `first_half::revocation_racing_the_end_of_the_first_half_is_applied_before_releasing` |
| 10 | a la vez que `leave` (los dos tramos de puerta) | uno u otro | la puerta los ordena: es el cruce 8 o el 11/12 | `races::release_racing_a_revocation_never_loses_it_nor_leaves_the_camera_granted` (200 000 cruces con hilos) |
| 11 | con la acción terminada | libre | cierra en el acto | `crossings::revocation_after_an_action_closes_at_once` |
| 12 | entre la primera mitad y la mirada (`Released`) | libre | cierra ella; el núcleo ya no espera respuesta; sin diálogo | `first_half::revocation_between_the_first_half_and_the_look_opens_no_dialog` |
| 13 | durante la mirada (`Looking`) o cuando la mirada va a soltar (`Leaving`) | tomado | la mirada cierra; sin diálogo | `first_half::revocation_arriving_during_the_look_before_asking_opens_no_dialog`, `first_half::revocation_racing_the_end_of_the_look_opens_no_dialog` |
| 14 | tras la mirada, antes de abrir el diálogo (`Asking`) | libre | cierra ella; el diálogo se abre sobre la sesión cerrada y la respuesta se descarta | `asking::revocation_just_before_the_dialog_opens_discards_the_answer` |
| 15 | con el diálogo abierto | libre | cierra en el acto; la respuesta se descarta | `asking::revocation_with_a_dialog_open_closes_the_store_at_once` |
| 16 | con el diálogo contestado, antes de la segunda mitad (`Answered`) | libre | cierra ella; `UI_LOCKED` | `asking::revocation_after_the_answer_and_before_the_second_half_discards_it` |
| 17 | durante la segunda mitad (`Resuming`, `Leaving`) | tomado | la segunda mitad termina y cierra; su fallo y su ayuda se conservan | `asking::revocation_during_the_second_half_is_applied_before_releasing`, `asking::refused_import_racing_a_revocation_keeps_its_help` |
| 18 | con el vigilante a punto de tomar el controlador (`Watching`) | libre | cierra ella; el vigilante lo ve cerrado | `crossings::revocation_before_the_watchdog_takes_the_controller_closes_at_once` |
| 19 | con el vigilante a punto de soltarlo (`Leaving`) | tomado | el vigilante cierra | `crossings::revocation_during_the_watchdog_round_is_applied_by_it` |
| 20 | — (el vigilante llega con una acción a medias) | — | no toca nada | `crossings::watchdog_does_not_touch_a_session_with_an_action_in_progress` |
| 21 | mientras otra revocación cierra (`Leaving`) | tomado por la primera | la primera no suelta sin verla | `crossings::revocation_during_another_revocation_finds_it_closing` |
| 22 | dos seguidas durante una acción | tomado las dos | la acción cierra | `crossings::revocations_in_a_row_during_an_action_are_both_applied` |
| 23 | con el candado envenenado | envenenado | cierra igualmente (`Recovered`) | `revoke::revoke_locks_a_real_poisoned_controller`, `open_store::poisoned_*`, `first_half::poisoned_controller_before_asking_opens_no_dialog` |
| 24 | antes de suspender, con una acción en curso | tomado | espera; cierra la acción, no el vigilante | `asking::revocation_before_sleep_waits_for_the_action_in_progress`, `asking::revocation_before_sleep_gives_up_after_its_patience_and_says_so` |

Con hilos de verdad siguen las pruebas de estrés de `races.rs`: la de 200 000 cruces (ahora sobre la salida del dueño, que es lo único que ningún punto de pausa puede partir; exige además que alguna revocación haya encontrado el controlador tomado), una acción entera, una acción que pregunta y, nueva, un desbloqueo contra una revocación.

### 6. Los menores

1. **Comentario falso para `Status`** (`crates/desktop/src/handlers/mod.rs`): se separa por acción. El sondeo no exige el almacén abierto ni cuenta como actividad; `Interact` sí.
2. **`help: view.help` sin prueba**: `asking::refused_import_racing_a_revocation_keeps_its_help` importa un archivo ilegible cuya segunda mitad coincide con una revocación y afirma el fallo, el código y la ayuda. Borrada la línea, falla.
3. **`v21_ordinary_sqlite_cannot_read_the_store` podía pasar en vacío**: ya no busca un `sqlite3` instalado. El lector es el propio motor abierto sin clave, que trata el archivo como una base ordinaria: está siempre disponible. Afirma que el almacén se rechaza con `NotADatabase` y, para que el rechazo no pueda deberse al lector, que la misma lectura sí devuelve la fila de una base en claro.
4. **`wipe(scope)` duplicada**: sube a `tests/coercion.rs`.

## Resultado de la mutación

Se midió lo tocado y sus vecinos: `src-tauri/src/session.rs`, `session/hold.rs` y `session/revoke.rs`, contra las pruebas de `sealedlines`.

### `cargo-mutants` 27.1.0

| Mutantes | Cazados | Se cuelgan | Inviables | Supervivientes |
|---:|---:|---:|---:|---:|
| 75 | 44 | 8 | 22 | 1 |

Los inviables no compilan (sustituir un `MutexGuard` o un `Hold` por un valor por omisión).

Los ocho que agotan el plazo (150 s, con una línea base de 9 s) no pasan las pruebas, y se repasaron uno a uno:

- Siete son cuelgues de verdad: `Shared::revocations` y `Gate::revocations` sustituidas por 0 o por 1, `Hold::catch_up` sustituida por `true` o por `false`, y `!=` por `==` en `Hold::leave`. En todos, `seen` deja de poder igualar la cuenta y el dueño no llega a soltar el controlador: la prueba no termina. Es la forma en que este diseño falla cuando se rompe, y falla hacia cerrado (nadie más entra).
- Uno (`Hold::close` vacía) agotó el plazo por la carga de cuatro trabajos a la vez sobre las pruebas de espera activa. Repetido a mano y solo, falla en 19 s con trece pruebas en rojo.

El superviviente:

- `session.rs`, `enforce_lock_within`: `Instant::now() < deadline` por `<=`. Equivalente: solo difieren si el reloj da exactamente el instante del plazo, y entonces se mira una vez más si el controlador quedó libre. No decide si se cierra, sino cuánto se espera.

### Mutantes a mano

`cargo-mutants` no borra sentencias ni cambia de sitio una lectura, que es donde vivían las tres carreras. Se probaron diecinueve, cada una contra todas las pruebas de `sealedlines`:

| Mutante | Resultado |
|---|---|
| `run` cuenta las revocaciones al tomar el controlador y no al entrar | muere (3: los cruces 2, 3 y 4) |
| `close_poisoned` sin cerrar el almacén | muere (4) |
| `close_poisoned` sin retirar la cámara | muere (2) |
| `still_awaits` sin la cláusula `awaited` | **sobrevivía**; muere con `first_half::question_withdrawn_with_the_store_still_open_is_not_asked` |
| `still_awaits` sin la cláusula del almacén cerrado | muere (2: cruce 13) |
| `closed_if_revoked` sin cerrar | muere (1: cruce 4) |
| `catch_up` sin cerrar | muere (18) |
| `catch_up` siempre `true`, sin cerrar ni avanzar | se cuelga |
| `leave` sin publicar la cámara | muere (15) |
| `Gate::revoke` sin retirar la cámara | muere (1), solo por `crossings::revocation_withdraws_the_camera_at_once_even_with_the_controller_taken`, que se escribió para él: sin ella lo tapaba la retirada del dueño al soltar |
| `Hold::close` sin cerrar | muere (13) |
| `Hold::close` vacía | muere (13) |
| `release` sin la vista de después del cierre | muere (18) |
| `after_closing` sin `error` | muere (3) |
| `after_closing` sin `error_code` | muere (13) |
| `after_closing` sin `help` | muere (1: el menor 2) |
| `Shared::revoke` vacía (de `cargo-mutants`, primera pasada) | **sobrevivía**; muere con `revoke::revoke_closes_the_store_and_then_announces` |
| la segunda mitad, o la mirada, vuelven a contar en lugar de usar la cuenta de entrada (2 mutantes) | sobreviven, justificados abajo |
| `release_to_ask` publica siempre «sin cámara» | sobrevive, justificado abajo |

Supervivientes justificados:

- **Volver a contar en la segunda mitad o en la mirada.** Equivalente mientras exista el turno: entre las dos mitades solo pueden tomar el controlador una revocación, el vigilante o una acción que protege, y ninguno abre un almacén. Con el almacén cerrado, `resume` responde «bloqueado» cuente quien cuente. Se usa la cuenta de entrada porque es una regla más corta (la acción cuenta una vez) y porque no depende de esa propiedad del turno.
- **`release_to_ask` y la cámara.** Hoy las cinco acciones que preguntan cierran antes el lector (`Controller::close_reader_before`), así que la vista con la que se sale a preguntar nunca concede la cámara y publicarla o publicar «sin cámara» da lo mismo. Se publica la de la vista para que el adaptador no dependa de esa regla del núcleo: si mañana una acción preguntara con el lector abierto, la cámara seguiría a la pantalla. `first_half::camera_follows_the_screen_before_the_dialog_opens` fija el caso que existe.

Lo que la mutación no mide: el orden entre contar y tomar el controlador en `settle_when_free` y `enforce_lock` (R3). Cambiarlo no es borrar una sentencia, y el cruce que lo distinguiría cae dentro del tramo de puerta, donde no puede haber un punto de pausa. Lo sostienen el razonamiento del apartado 2 y la prueba de 200 000 cruces.

## Discrepancias con el informe

- **El cambio propuesto para B1 no se aplicó**, por lo dicho arriba: arregla el orden reproducido y conserva la dependencia del vigilante y el caso del desbloqueo en cola. La reproducción del informe es el cruce 5.
- **Las dos aserciones que el informe pedía actualizar** (`revoke.rs:61` y `races.rs:184`) describían la marca, que ya no existe. Sus pruebas afirman ahora lo observable: almacén cerrado, cámara retirada y, en la segunda, que una revocación ya aplicada no cierra la sesión siguiente (cruce 1).

## Alternativas descartadas

- **El cambio del informe** (`load` en lugar de `swap`, y retirar la marca al cerrar con el candado libre). Ver arriba.
- **La marca dentro del estado que protege el candado del controlador.** Quien revoca no puede esperar ese candado, así que no podría escribirla cuando más falta hace.
- **Solo la cuenta, sin puerta** (un atómico que cada acción compara al terminar). Sigue habiendo dos pasos entre comparar y soltar: la revocación que cae en medio encuentra el candado ocupado y nadie la ve.
- **Solo la puerta, con una marca que se borra.** Cierra la ventana de soltar, pero un desbloqueo en cola abre después de que otro dueño haya borrado la marca.
- **Cerrar el almacén con la puerta tomada.** Dejaría a quien revoca, que corre en el hilo de un aviso del sistema, y a la decisión del permiso de cámara esperando a un cierre de SQLCipher. La puerta no cubre ningún trabajo.
- **Un `Drop` en `Hold` que aplique lo pendiente.** Solo actuaría cuando una acción falla con el controlador tomado, y ejecutaría el cierre sobre un controlador a medias; el candado envenenado ya cubre ese caso.
- **Conservar el vigilante como red por si quedara algo pendiente.** Exigiría guardar «hasta dónde se ha cerrado» como segundo dato que mantener coherente con la cuenta, para un caso que la puerta hace imposible.

## Consecuencias

- **Comportamiento observable**: una revocación que encuentra el controlador tomado deja siempre el almacén cerrado cuando ese dueño lo suelta, sin esperar al vigilante. Un desbloqueo que se cruza con una revocación termina bloqueado y sin error, como ya ocurría cuando la revocación caía dentro de `begin`. Una revocación ya aplicada no deja nada que afecte a la sesión siguiente.
- **Registro**: sin eventos nuevos ni cambios en los existentes.
- **IPC y núcleo**: sin cambios. `Shared` conserva su interfaz (`run`, `enforce_lock`, `revoke`, `revoke_unannounced`, `settle_when_free`, `reader_is_open`).
- **`reader_is_open`** toma la puerta un instante en lugar de leer un atómico.
- **Estructura**: `session.rs` baja de 382 a 339 líneas; el protocolo vive en `session/hold.rs`. Desaparecen `settled_controller`, `apply_revocation`, `settle`, `publish`, `settle_step` y `ask_unless_revoked`.
- **Pruebas**: `sealedlines` pasa de 101 a 120 pruebas. Las que tomaban el candado a mano para simular una acción en curso usan ahora una acción real detenida en un punto de pausa: un candado tomado a mano no es un dueño y no aplica nada.
- **Código de Linux y Windows**: no se tocó nada bajo `cfg`. `lifecycle` y `watchdog` llaman a las mismas funciones de `Shared`.

## Pruebas

- `sh scripts/check.sh`: termina con 0 (macOS, 24 de diciembre de 2026). Rust: 1339 pruebas pasan, 0 fallan, 4 ignoradas con motivo; `sealedlines`, 120. Interfaz: 360 en 42 archivos. Formato, Clippy con `-D warnings`, `cargo audit`, `cargo machete` y la medida de arquitectura (0 incumplimientos), dentro del mismo control.
- `sh scripts/windows-lint.sh`: termina con 0. No se tocó código bajo `cfg(windows)`; el análisis compila `session` para Windows.
- Linux: no se tocó código bajo `cfg(target_os = "linux")`. Se repasaron a mano los usos de `Shared` desde `lifecycle.rs` y `lifecycle/logind.rs` (`revoke`, `set_monitor_ready`), cuyas firmas no cambian, y que nada de lo nuevo quede sin uso fuera de macOS: lo único condicional añadido es `cfg(test)`.
- Mutación: `cargo mutants -p sealedlines -f src-tauri/src/session.rs -f src-tauri/src/session/hold.rs -f src-tauri/src/session/revoke.rs --gitignore false --jobs 4 --timeout 150 -o <carpeta fuera del repositorio>`. `--gitignore false` hace falta para que la copia lleve `ui/dist`, sin la que `src-tauri` no compila. Las pruebas de espera activa se alargan mucho con cuatro trabajos a la vez: un plazo agotado se repite a solas antes de darlo por cuelgue. No se confirma `mutants.out`.
- **No ejecutado**: nada en un Linux ni en un Windows reales. `scripts/linux-container.sh` no se pudo ejecutar: Docker no estaba en marcha en este equipo (`docker info` falla). Tampoco la aplicación con ventana, emuladores ni simuladores.
