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
| `revocations` | puerta | `enforce_lock` (suma uno; nadie resta) | la puerta | `run` al entrar; `Hold::if_free` (el vigilante) en el mismo tramo de puerta en que prueba el candado; `Hold::closed_if_revoked`, `Hold::catch_up` y `Hold::leave` |
| `reader_open` | puerta | `enforce_lock` (lo retira); `Hold::leave` (lo que diga la vista, o retirada si el dueño sale sin vista) | la puerta | `reader_is_open`, para decidir el permiso de la vista web |
| `seen` | cada `Hold` | `Hold::catch_up`, pegado al cierre del almacén | el controlador (es de su dueño) | `Hold::closed_if_revoked`, `Hold::leave` |
| el almacén | `Controller` | `begin`, `resume`, `lock`, `view` | el controlador | lo mismo |

Reglas, en orden:

- **R1. Orden de los candados**: turno, controlador, puerta. Con la puerta tomada no se espera a ningún otro: solo se prueba el controlador (`try_lock`) y se suelta el controlador. No hay ciclo de espera.
- **R2. Quien revoca** (`enforce_lock`), con la puerta tomada: suma uno, retira la cámara y prueba el controlador. Si lo consigue, suelta la puerta, cierra el almacén y sale como cualquier dueño (R4). Si no, responde `Busy` y suelta la puerta.
- **R3. Quien va a tomar el controlador cuenta antes las revocaciones.** Una acción las cuenta al entrar en `run`, antes de pedir turno, y usa esa cuenta en sus dos mitades y en la mirada previa al diálogo. El vigilante, en el mismo tramo de puerta en que prueba el candado (`Hold::if_free`), como quien revoca: así no aplica a una sesión posterior una revocación que ya cerró (cruce 25). Quien revoca, en su propia anotación. Esa cuenta es el `seen` inicial.
- **R4. El controlador solo se suelta al destruirse su `Hold`**, con la puerta tomada y `revocations == seen`. `Hold::leave` lo comprueba con la puerta tomada, publica la cámara que corresponde a la vista y deja la puerta tomada dentro del `Hold`; al destruirse este se sueltan, en ese orden, el controlador y la puerta. Si la cuenta no coincide, `leave` responde que no; `catch_up` cierra el almacén y avanza `seen`, y se vuelve a intentar. Un `Hold` que se destruye sin haber pasado por `leave` (su dueño falló, o volvió sin `release`) lo hace en su `Drop` (`Hold::abandon`): cierra el almacén, aplica las revocaciones llegadas y sale por `leave` con la cámara retirada.
- **R5. `seen` solo avanza en `catch_up`**, que es privado del módulo, y después de avanzar no se ejecuta nada que pueda abrir un almacén: solo `view` y `leave`.
- **R6. Antes de empezar**, la acción cierra el almacén si la cuenta ya no es la de su entrada (`closed_if_revoked`), sin dar nada por aplicado: así no trabaja sobre un almacén que debía estar cerrado, y si abre uno, R4 lo cierra.

### 2. Por qué no deja ventana

Sea una revocación R, con su tramo de puerta G (anotar, retirar la cámara, probar el controlador). Todas las lecturas y escrituras de la cuenta ocurren con la puerta tomada, así que cualquier otra operación de puerta es entera anterior o entera posterior a G.

- **R encuentra el controlador libre.** Lo tiene ella: cierra y sale por R4.
- **R encuentra el controlador tomado por un dueño H.** H lo tenía en un instante de G. H contó antes de tomarlo (R3), y contar es una operación de puerta: fue anterior a G, así que su `seen` no incluye a R. H solo puede soltar tras un `leave` que diga que sí (R4), que es otra operación de puerta: posterior a G, y entonces la cuenta ya incluye a R. Para soltar necesita `seen` igual a la cuenta, y `seen` solo avanza en `catch_up`, que cierra el almacén y tras el cual nada lo abre (R5). Luego **H suelta el controlador con el almacén cerrado**. `Busy` significa exactamente eso.
- **La cámara.** Solo se concede en `leave`, con la cuenta igual a `seen` y la vista del lector. Una revocación anterior a ese instante está en la cuenta, luego `catch_up` cerró y la vista que se publica es la del almacén cerrado. Una posterior retira la cámara después, con la misma puerta. No hacen falta dos miradas.
- **La orden que estaba en cola.** Una acción que entró antes que R y toma el controlador después de que otro la aplicara tiene un `seen` anterior a R: cierra antes de empezar (R6) y al soltar (R4). Un desbloqueo en cola no abre una sesión que sobreviva a la revocación.

No queda ninguna revocación «pendiente»: con el controlador libre, todas están aplicadas. El vigilante ya no recoge nada atrasado; sigue aplicando la inactividad, cerrando un controlador envenenado y recordando el estado a la interfaz.

Lo que el compilador sostiene (auditoría 12, menor 1). El `Mutex` del controlador es un campo privado de `session::hold::Kept`: fuera de `hold.rs` no hay forma de obtener su guarda, solo un `Hold` (`Hold::waiting`, `Hold::if_free`, `Hold::revoke`). Las tres tomas del candado están escritas en ese archivo: `lock` en `Hold::waiting` y `try_lock` en `Hold::taken_if_free`, que usan el vigilante y quien revoca (auditoría 13, menor 1: antes la revocación lo probaba en `revoke.rs`). La guarda es un campo privado de `Hold` y `Hold` implementa `Drop`, así que no puede desmontarse ni soltarse por partes: deja de existir por su `Drop`, que no suelta sin un `leave` afirmativo. Por tanto soltar el controlador sin la puerta o con una revocación sin aplicar no es algo que un cambio en `session.rs` pueda escribir, ni con un `return`, un `?` o un `drop` de más. Vale igual en los tres casos que antes quedaban fuera:

- **El dueño falla con el controlador tomado.** Al deshacerse la pila, el `Drop` cierra el almacén, aplica las revocaciones y retira la cámara antes de soltar. El candado queda envenenado, como antes, y ninguna acción que abra pasa después. Ya no hay un rato con el almacén abierto a la espera del vigilante.
- **El dueño vuelve sin `release`.** Lo mismo, sin envenenar nada: sale cerrado.
- **El candado estaba envenenado.** Se toma igual (`Hold::recovered` cierra lo que quedara abierto y anota el fallo una vez) y sale como cualquier dueño: la acción rechazada, la vuelta del vigilante y la revocación, que pasa por el mismo `Hold::recovered` y responde `Recovered` (auditoría 13, menor 2). El `Hold` se construye antes de cerrar y de anotar: un fallo ahí no suelta la guarda desnuda. `close_poisoned` y `controller_for` desaparecen.

Lo que sigue sin poder garantizarse, y es lo único: que falle el propio cierre del almacén (`Controller::lock`) dentro del `Drop`. Si ocurre mientras ya se deshace otro fallo, Rust termina el proceso, y con él la memoria del almacén. Si ocurre en un `Hold` soltado sin fallo previo, el candado se suelta envenenado y sin puerta, y el almacén puede seguir abierto hasta que alguien tome el controlador: como mucho el vigilante en su siguiente vuelta, un segundo. Tomar la puerta no falla (se recupera envenenada). Que tras `catch_up` no se abra nada sigue siendo una regla de tres funciones (`release`, `abandon` y `catch_up`) de un solo archivo, no una propiedad de todo `session.rs`. Las pruebas `#[cfg(test)]` tienen un acceso al candado sin protocolo (`Kept::unguarded`) para mirar el almacén y envenenarlo; el producto no lo compila.

### 3. La pregunta se decide en un solo sitio

La decisión 0041 hacía que la primera mitad, si al ir a preguntar encontraba el almacén cerrado, terminara ella la acción con `resume(pregunta, None)`. La 0043 añadió después la mirada previa al diálogo (`still_awaits`), que pregunta al núcleo si sigue esperando la respuesta. Con las dos, el mismo caso se decidía en dos sitios. Queda uno: la primera mitad suelta siempre por `Hold::release_to_ask`, cerrada o no, y es la mirada la que decide que no se pregunta; la segunda mitad recibe del núcleo la misma respuesta «bloqueado» (`UI_LOCKED`). El resultado para la persona es el mismo y `Hold` no necesita saber qué es una pregunta. `ask_unless_revoked` desaparece: la mirada no puede soltar el controlador con una revocación sin aplicar.

### 4. Lo que sigue pudiendo pasar, y no es un fallo

- **El diálogo se abre sobre una sesión recién cerrada.** La revocación que llega después de la mirada previa (`still_awaits`) encuentra el controlador libre y cierra en el acto, con el diálogo en pantalla o a punto de abrirse; el núcleo descarta lo que la persona elija. Impedirlo exigiría retener el candado ante la persona, que es lo que la decisión 0037 quitó.
- **Un desbloqueo posterior a la revocación abre una sesión nueva.** La revocación es un aviso, no un estado: quien pide abrir después de ella abre.
- **Una acción más vieja que una revocación cierra una sesión más nueva.** Si una acción entró antes de la revocación, esperó turno, y entretanto otra posterior volvió a abrir, la vieja cierra esa sesión al llegarle el turno. Falla hacia cerrado; la persona vuelve a abrir.
- **El vigilante no cierra por una revocación anterior a su vuelta.** Si llega una revocación, cierra, y la persona vuelve a abrir antes de que el vigilante pruebe el candado, la vuelta encuentra esa revocación ya contada y no toca la sesión nueva (cruce 25). Antes contaba primero y probaba después, y podía cerrarla con la cuenta vieja; fallaba hacia cerrado, pero no era lo que dice el punto anterior.
- **`Busy` tras agotar el plazo** (`session.revoke_pending`) significa que la acción sigue en curso: cerrará al terminar, sin esperar al vigilante. Lo más largo con el candado tomado es derivar una clave.
- **`session.revoke_pending` puede constar con el almacén ya cerrado y vuelto a abrir** (auditorías 12 y 13, menor 3). La espera de la suspensión sondea con `settle_when_free`, que dice si el almacén está cerrado *ahora*. Si la acción que tenía el controlador aplica la revocación y lo suelta, y antes del siguiente sondeo (20 ms) otra acción posterior a la revocación vuelve a abrir, el sondeo encuentra un almacén abierto, la espera agota su plazo y consta `session.revoke_pending` («el almacén se cerrará cuando termine»), que para esa sesión nueva no es cierto: es el caso de «un desbloqueo posterior a la revocación abre una sesión nueva». Exige que la persona desbloquee mientras el equipo va a suspender. La revocación sí se aplicó; lo impreciso es la constancia. No se corrige: distinguirlo pediría a la espera saber si *su* revocación fue aplicada (comparar la cuenta que `seen` alcanzó), un dato que hoy no sale de `Hold`, para afinar un mensaje de un cruce que la persona provoca a mano.
- **La acción que cruza una revocación termina su trabajo y después cierra.** Una importación cuya segunda mitad ya tenía el controlador se completa; un desbloqueo deriva la clave, abre y cierra sin que nadie llegue a usar el almacén.

### 5. Cruces y su prueba

Todos en `src-tauri/src/session/tests/`, sobre el adaptador real y un almacén SQLCipher, sin ventana. Los puntos de pausa (`session/probe.rs`, solo en pruebas; el producto no compila ni el tipo ni las llamadas) dejan que la prueba intercale la revocación en el mismo hilo, en el punto exacto: no hay `sleep` ni azar. Ninguno está dentro de la puerta, salvo `Unlatching` (auditoría 12), que avisa cuando el controlador ya se soltó y la puerta va a soltarse y solo sirve para comprobar ese orden.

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
| 10 | a la vez que la salida del dueño (los dos tramos de puerta) | uno u otro | la puerta los ordena: antes de que el dueño ponga al día su cuenta (cruce 8), entre poner al día y `leave`, que entonces se niega y el dueño cierra en su segundo intento, o con el controlador ya suelto (cruce 11/12) | `races::release_racing_a_revocation_never_loses_it_nor_leaves_the_camera_granted` (50 000 cruces con hilos; exige que se hayan dado las tres clases, contadas por vuelta) |
| 11 | con la acción terminada | libre | cierra en el acto | `crossings::revocation_after_an_action_closes_at_once` |
| 12 | entre la primera mitad y la mirada (`Released`) | libre | cierra ella; el núcleo ya no espera respuesta; sin diálogo | `first_half::revocation_between_the_first_half_and_the_look_opens_no_dialog` |
| 13 | durante la mirada (`Looking`) o cuando la mirada va a soltar (`Leaving`) | tomado | la mirada cierra; sin diálogo | `first_half::revocation_arriving_during_the_look_before_asking_opens_no_dialog`, `first_half::revocation_racing_the_end_of_the_look_opens_no_dialog` |
| 14 | tras la mirada, antes de abrir el diálogo (`Asking`) | libre | cierra ella; el diálogo se abre sobre la sesión cerrada y la respuesta se descarta | `asking::revocation_just_before_the_dialog_opens_discards_the_answer` |
| 15 | con el diálogo abierto | libre | cierra en el acto; la respuesta se descarta | `asking::revocation_with_a_dialog_open_closes_the_store_at_once` |
| 16 | con el diálogo contestado, antes de la segunda mitad (`Answered`) | libre | cierra ella; `UI_LOCKED` | `asking::revocation_after_the_answer_and_before_the_second_half_discards_it` |
| 17 | durante la segunda mitad (`Resuming`, `Leaving`) | tomado | la segunda mitad termina y cierra; su fallo y su ayuda se conservan | `asking::revocation_during_the_second_half_is_applied_before_releasing`, `asking::refused_import_racing_a_revocation_keeps_its_help` |
| 18 | con el vigilante a punto de contar y probar el controlador (`Watching`) | libre | cierra ella; el vigilante lo ve cerrado | `crossings::revocation_before_the_watchdog_takes_the_controller_closes_at_once` |
| 19 | con el vigilante a punto de soltarlo (`Leaving`) | tomado | el vigilante cierra | `crossings::revocation_during_the_watchdog_round_is_applied_by_it` |
| 20 | — (el vigilante llega con una acción a medias) | — | no toca nada | `crossings::watchdog_does_not_touch_a_session_with_an_action_in_progress` |
| 21 | mientras otra revocación cierra (`Leaving`) | tomado por la primera | la primera no suelta sin verla | `crossings::revocation_during_another_revocation_finds_it_closing` |
| 22 | dos seguidas durante una acción | tomado las dos | la acción cierra | `crossings::revocations_in_a_row_during_an_action_are_both_applied` |
| 23 | con el candado envenenado | envenenado | cierra igualmente (`Recovered`) | `revoke::revoke_locks_a_real_poisoned_controller`, `open_store::poisoned_*`, `first_half::poisoned_controller_before_asking_opens_no_dialog` |
| 24 | antes de suspender o de cerrar la sesión, con una acción en curso | tomado | espera; cierra la acción, no el vigilante. Un bloqueo de pantalla no espera | `asking::revocation_before_sleep_waits_for_the_action_in_progress`, `asking::revocation_before_sleep_gives_up_after_its_patience_and_says_so`, `revoke::revoke_does_not_wait_for_an_operation_in_progress`: las tres por `revoke_unannounced`, la función de producción (auditoría 13, B1) |
| 25 | antes de la vuelta del vigilante, y otra sesión se abre también antes (`Watching`) | libre | cierra ella; el vigilante cuenta con el candado ya probado y no cierra la sesión posterior | `crossings::revocation_before_the_watchdog_round_does_not_close_a_later_session` |
| 26 | con una acción que después falla con el controlador tomado (`Begun`) | tomado | la acción, al deshacerse, cierra y retira la cámara antes de soltar; el candado queda envenenado | `abandoned::failure_after_a_busy_revocation_closes_the_store_before_releasing`; sin revocación, `abandoned::failure_with_the_controller_taken_closes_the_store` |
| 27 | mientras se destruye un dueño que no soltó con `release` (`Leaving`) | tomado | no suelta sin verla: lo intenta dos veces y sale cerrado | `abandoned::revocation_racing_a_hold_dropped_without_releasing_is_seen_by_it`; sin revocación, `abandoned::hold_dropped_without_releasing_closes_the_store` |
| 28 | mientras sale quien encontró el candado envenenado: la acción rechazada o el vigilante (`Leaving`) | tomado | sale por la puerta como cualquier dueño: no suelta sin verla | `abandoned::refusal_on_a_poisoned_controller_leaves_through_the_gate`, `abandoned::watchdog_round_on_a_poisoned_controller_leaves_through_the_gate` |

Con hilos de verdad siguen las pruebas de estrés de `races.rs`: la de los cruces apretados (sobre la salida del dueño, que es lo único que ningún punto de pausa puede partir), una acción entera, una acción que pregunta y un desbloqueo contra una revocación. Desde la auditoría 13 (B3 y menor 5) exigen los cruces que dicen ejercitar. En la primera los dos hilos salen con un desfase que barre el cruce en los dos sentidos, cada vuelta se clasifica por cómo encontró la revocación el controlador y por cuántas veces fue alguien a soltar, y la prueba falla si alguna de las tres clases de la fila 10 no se dio. Medido con 200 000 vueltas y la máquina muy cargada, dos veces: de 119 000 a 130 000 antes de poner al día, de 16 500 a 17 100 con `leave` negado y de 53 000 a 63 000 con el controlador ya suelto. Con las tres clases dándose en cada ejecución los candados se disputan de verdad y cada vuelta cuesta unas cuatro veces más que cuando casi todas caían en la primera clase, así que la prueba queda en 50 000 vueltas: cada clase sigue dándose miles de veces. Las otras tres alternan vueltas en que acción y revocación salen a la vez con vueltas en que la revocación sale cuando la acción ya tiene el controlador, y exigen al menos una vuelta con el controlador tomado y otra libre; si a las ocho vueltas falta alguna, siguen hasta 64. Qué orden se da dentro de cada clase lo sigue decidiendo el planificador: estas pruebas no sustituyen a los cruces deterministas de la tabla.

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

Lo que la mutación no mide: el orden entre contar y tomar el controlador en `settle_when_free` y `enforce_lock` (R3). Cambiarlo no es borrar una sentencia, y el cruce que lo distinguiría cae dentro del tramo de puerta, donde no puede haber un punto de pausa. Lo sostiene el razonamiento del apartado 2. La prueba de los cruces apretados (200 000 entonces, 50 000 ahora) no lo mide (auditoría 13, B3): su dueño cuenta siempre antes de tomar el controlador, así que no ejercita ese orden en el vigilante ni en quien revoca; lo que comprueba es R4 en las tres clases de cruce de la fila 10, y esta decisión ya dejó escrito que no cazó el mutante del orden de los campos, que caza `every_way_out_releases_the_controller_before_the_gate`. Para el vigilante el orden tiene su cruce determinista (25).

## Discrepancias con el informe

- **El cambio propuesto para B1 no se aplicó**, por lo dicho arriba: arregla el orden reproducido y conserva la dependencia del vigilante y el caso del desbloqueo en cola. La reproducción del informe es el cruce 5.
- **Las dos aserciones que el informe pedía actualizar** (`revoke.rs:61` y `races.rs:184`) describían la marca, que ya no existe. Sus pruebas afirman ahora lo observable: almacén cerrado, cámara retirada y, en la segunda, que una revocación ya aplicada no cierra la sesión siguiente (cruce 1).

## Alternativas descartadas

- **El cambio del informe** (`load` en lugar de `swap`, y retirar la marca al cerrar con el candado libre). Ver arriba.
- **La marca dentro del estado que protege el candado del controlador.** Quien revoca no puede esperar ese candado, así que no podría escribirla cuando más falta hace.
- **Solo la cuenta, sin puerta** (un atómico que cada acción compara al terminar). Sigue habiendo dos pasos entre comparar y soltar: la revocación que cae en medio encuentra el candado ocupado y nadie la ve.
- **Solo la puerta, con una marca que se borra.** Cierra la ventana de soltar, pero un desbloqueo en cola abre después de que otro dueño haya borrado la marca.
- **Cerrar el almacén con la puerta tomada.** Dejaría a quien revoca, que corre en el hilo de un aviso del sistema, y a la decisión del permiso de cámara esperando a un cierre de SQLCipher. La puerta no cubre ningún trabajo.
- **Un `Drop` en `Hold` que aplique lo pendiente.** Se descartó al principio porque solo actuaría cuando una acción falla con el controlador tomado y ejecutaría el cierre sobre un controlador a medias, que el candado envenenado ya cubría. La auditoría 12 mostró que no lo cubría del todo (el almacén seguía abierto hasta que alguien tomara el candado, un segundo como mucho) y que sin él la regla R4 la sostenían las pruebas y no los tipos. Se adopta (apartado 2 y «Auditoría 12»). El cierre sobre un controlador a medias es el mismo que ya hacía el siguiente en tomar el candado envenenado, solo que antes.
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

- `sh scripts/check.sh`: termina con 0 (macOS, 25 de diciembre de 2026). Rust: 1339 pruebas pasan, 0 fallan, 4 ignoradas con motivo; `sealedlines`, 120. Interfaz: 360 en 42 archivos. Formato, Clippy con `-D warnings`, `cargo audit`, `cargo machete` y la medida de arquitectura (0 incumplimientos), dentro del mismo control.
- `sh scripts/windows-lint.sh`: termina con 0. No se tocó código bajo `cfg(windows)`; el análisis compila `session` para Windows.
- Linux: no se tocó código bajo `cfg(target_os = "linux")`. Se repasaron a mano los usos de `Shared` desde `lifecycle.rs` y `lifecycle/logind.rs` (`revoke`, `set_monitor_ready`), cuyas firmas no cambian, y que nada de lo nuevo quede sin uso fuera de macOS: lo único condicional añadido es `cfg(test)`.
- Mutación: `cargo mutants -p sealedlines -f src-tauri/src/session.rs -f src-tauri/src/session/hold.rs -f src-tauri/src/session/revoke.rs --gitignore false --jobs 4 --timeout 150 -o <carpeta fuera del repositorio>`. `--gitignore false` hace falta para que la copia lleve `ui/dist`, sin la que `src-tauri` no compila. Las pruebas de espera activa se alargan mucho con cuatro trabajos a la vez: un plazo agotado se repite a solas antes de darlo por cuelgue. No se confirma `mutants.out`.
- **No ejecutado**: nada en un Linux ni en un Windows reales. `scripts/linux-container.sh` no se pudo ejecutar: Docker no estaba en marcha en este equipo (`docker info` falla). Tampoco la aplicación con ventana, emuladores ni simuladores.

## Auditoría 12

La auditoría 12 (Rust, B) no encontró ningún camino sin fallo interno en el que una revocación se pierda, y dejó tres menores. Los tres se cierran aquí.

### Menor 1. La invariante se hace cierta en vez de rebajar el texto

Lo que el texto decía y el código no sostenía: (a) con un fallo tras responder `Busy`, el almacén seguía abierto hasta la siguiente vuelta del vigilante; (b) el compilador no impedía soltar un `Hold` sin `leave`; (c) los dos caminos con el candado envenenado soltaban la guarda sin `leave`.

Cambio (apartado 1, R4, y apartado 2):

- El `Mutex<Controller>` pasa a `session::hold::Kept`, con el campo privado. `session.rs` ya no puede obtener una guarda: solo un `Hold`, por `Hold::waiting` (acciones), `Hold::if_free` (vigilante) o `Hold::revoke` (revocación).
- `Hold` implementa `Drop`. `leave` ya no suelta: comprueba la cuenta con la puerta tomada, publica la cámara y deja la puerta dentro del `Hold` (`Latch`). El `Drop`, si no hubo un `leave` afirmativo, cierra el almacén, aplica lo pendiente y sale por `leave` con la cámara retirada (`abandon`). Después los campos se sueltan en su orden: el controlador y luego la puerta.
- El candado envenenado se toma como cualquier otro (`Hold::recovered`), con el almacén cerrado y el fallo anotado una vez. La acción rechazada suelta su `Hold` y es el `Drop` quien sale por la puerta.

Qué garantiza ahora, exactamente: **el candado del controlador solo se suelta con la puerta tomada, con todas las revocaciones anotadas aplicadas y con la cámara publicada en ese mismo tramo**, sea cual sea la forma en que el dueño deja de existir: salida ordenada, `return`, `?`, `drop`, fallo que deshace la pila o candado que ya estaba envenenado. Un `Hold` que sale sin `release` deja además el almacén cerrado.

Qué no garantiza: el caso en que el propio cierre del almacén falle dentro del `Drop` (apartado 2). No hay más salvedades. `std::mem::forget` sobre un `Hold` no suelta nada: el candado queda tomado para siempre, y con él las acciones, pero ninguna revocación se da por aplicada.

Sobre el fallo dentro del `Drop`: `abandon` solo llama a `Controller::lock`, a tomar la puerta (que no falla: se recupera envenenada) y a comparar dos enteros. Si `Controller::lock` falla durante un deshacer, el proceso termina (dos fallos anidados); eso cierra el almacén por la vía más dura y se prefiere a seguir con un almacén abierto que no se pudo cerrar.

### Menor 2. El vigilante cuenta en el mismo tramo de puerta en que prueba el candado

Se corrige en vez de documentarlo. `Hold::if_free` toma la puerta, lee la cuenta, prueba el controlador y suelta la puerta, igual que R2 hace para quien revoca; no espera a nadie con la puerta tomada, así que R1 se mantiene. La revocación anterior a ese tramo ya cerró y está en la cuenta: no se aplica a la sesión que se abriera después. La posterior encuentra el controlador tomado por el vigilante, que la ve al soltar (cruce 19). El punto `Watching` queda antes de contar. Fila 25 de la tabla.

### Menor 3. Las pruebas de borrado ya no pasan en vacío

Las ocho pruebas de `crates/store/src/duress/tests` que provocan el fallo quitando permisos ya no se omiten como superusuario: fallan (`require_unprivileged`). Y `scripts/linux-container.sh` crea un usuario sin privilegios, con el identificador de quien lanza el guion, y ejecuta con él Rust, las dependencias, la etapa funcional, el paquete y la evidencia; el superusuario del contenedor solo instala paquetes del sistema y Node. El volumen de cargo se monta en `/cargo` (antes `/root/.cargo`, que otro usuario no puede leer) y los dos volúmenes cambian de dueño al empezar, porque pueden venir de una ejecución anterior.

### Pruebas nuevas

`src-tauri/src/session/tests/abandoned.rs`, deterministas, sobre el adaptador real:

- `failure_after_a_busy_revocation_closes_the_store_before_releasing` y `failure_with_the_controller_taken_closes_the_store`: fallo con el controlador tomado.
- `hold_dropped_without_releasing_closes_the_store` y `revocation_racing_a_hold_dropped_without_releasing_is_seen_by_it`: salida sin `release`.
- `refusal_on_a_poisoned_controller_leaves_through_the_gate` y `watchdog_round_on_a_poisoned_controller_leaves_through_the_gate`: candado envenenado.
- `every_way_out_releases_the_controller_before_the_gate`: en las cuatro salidas (acción, vigilante, `Hold` soltado, revocación) el controlador ya está libre cuando la puerta va a soltarse.
- `taking_a_poisoned_controller_is_noted_once`: `ipc.controller_poisoned` consta una vez entre la acción rechazada, el vigilante y la revocación. (Hasta la auditoría 13 la revocación no lo anotaba, y la prueba pasaba porque iba la tercera; ahora lo anota quien lo encuentra primero, y la prueba lo comprueba con cada uno de los tres en cabeza.)

`crossings::revocation_before_the_watchdog_round_does_not_close_a_later_session`: el cruce 25.

`sealedlines` pasa de 120 a 129 pruebas.

### Mutación a mano

Diecinueve mutantes sobre `session/hold.rs` (borrado de sentencias y condiciones del `Drop`, de `abandon`, de `leave`, de `recovered` y de `if_free`) y `Shared::hold`, cada uno contra todas las pruebas de `sealedlines` (`cargo test -p sealedlines --locked`), con un plazo de 150 s frente a los 25 s que tardan sin mutar. **19 cazados, 0 supervivientes.**

| Mutante | Resultado |
|---|---|
| `Drop`: no llama a `abandon` | cazado |
| `Drop`: llama a `abandon` siempre | cazado (no termina: toma dos veces la puerta) |
| `abandon`: no cierra el almacén | cazado |
| `abandon`: no llama a `catch_up` | cazado (no termina) |
| `abandon`: un solo intento de `leave` | cazado |
| `abandon`: concede la cámara | cazado |
| `abandon`: condición de `leave` negada | cazado (no termina) |
| `leave`: no mira la cuenta | cazado |
| `leave`: `!=` por `==` | cazado (no termina) |
| `leave`: no publica la cámara | cazado |
| `leave`: no deja la puerta tomada | cazado |
| `leave`: con la cuenta distinta responde que sí | cazado |
| campos: la puerta se suelta antes que el controlador | cazado |
| `if_free`: cuenta atrasada en una | cazado |
| `recovered`: no cierra | cazado |
| `recovered`: no marca el envenenado | cazado |
| `recovered`: no anota el fallo | cazado |
| `release`: no llama a `catch_up` | cazado (no termina) |
| `Shared::hold`: el envenenado deja pasar cualquier acción | cazado |

Dos sobrevivieron en la primera pasada y se cerraron. El orden de los campos no lo cazaba ni la prueba de 200 000 cruces: de ahí `Latch`, el punto `Unlatching` y `every_way_out_releases_the_controller_before_the_gate`. La anotación del candado envenenado solo se probaba llamando a la función, no desde quien toma el candado: de ahí `taking_a_poisoned_controller_is_noted_once`. Un tercero, borrar el `close` explícito de la acción rechazada, era equivalente (el `Drop` hace lo mismo): se quitó la sentencia.

### Linux y Windows

- **Linux, ejecutado**: `sh scripts/linux-container.sh` sobre esta rama (Ubuntu 26.04, arm64, Docker Desktop) termina con 0, con la etapa funcional entera ejecutada por el usuario sin privilegios: las ocho pruebas de borrado se ejercitan (como superusuario habrían fallado) y pasan, igual que las de `session`. La ejecución es del commit que cierra el menor 3, anterior a `Latch` y a sus dos pruebas, que no tocan código condicional.
- **Linux, a mano**: `lifecycle.rs`, `lifecycle/logind.rs` y `watchdog.rs` usan de `Shared` solo `revoke`, `revoke_unannounced`, `enforce_lock`, `set_monitor_ready` y `settle_when_free`, cuyas firmas no cambian. Lo nuevo no añade nada bajo `cfg` salvo `cfg(test)`.
- **Windows**: `sh scripts/windows-lint.sh` termina con 0. No se ejecutó nada en un Windows real.
- **Registro**: sin eventos nuevos. `ipc.controller_poisoned` se anota en los mismos casos; ningún campo nuevo.

## Auditoría 13

La auditoría 13 (Rust, B) confirmó la invariante y señaló que varias pruebas de esta decisión no podían fallar por lo que prometían. Lo que cambia en `src-tauri`:

- **B1. La espera antes de suspender se prueba por producción.** Las dos pruebas de la fila 24 llamaban a `enforce_lock_within` a mano, y la segunda escribía ella misma `session.revoke_pending`. Ahora llaman a `revoke_unannounced` con `suspend` y `session_end` y con una acción real detenida con el controlador tomado: la primera exige `Locked` y una espera; la segunda, `Busy` tras el plazo de la plataforma y la constancia escrita por producción. El contraste (`session_lock` responde `Busy` sin esperar) está en `revoke::revoke_does_not_wait_for_an_operation_in_progress`. Cambiar `Some(patience) => self.enforce_lock_within(patience)` por `Some(_) => self.enforce_lock()` hace fallar las dos primeras.
- **B2. El retraso de logind se mira mientras se revoca.** La clausura `revoke` del logind de pega avisa a la prueba y no vuelve hasta que esta lo permite: `sleep_is_delayed_until_the_session_is_revoked` afirma que el retraso sigue tomado en ese instante y suelto después. Soltarlo antes de revocar hace fallar tres pruebas.
- **B3 y menor 5.** Lo dicho arriba sobre `races.rs`, la fila 10 y lo que la mutación no mide.
- **Menor 1.** `lock_on_revoke` desaparece de `revoke.rs`; la revocación prueba el candado en `hold.rs` (`Hold::taken_if_free`, que comparte con el vigilante). `Hold::recovered` construye el `Hold` antes de cerrar y de anotar.
- **Menor 2.** La revocación sobre un candado envenenado pasa por `Hold::recovered`: anota `ipc.controller_poisoned` si es la primera en encontrarlo, además de su `session.revoke_after_poison`. Es el único cambio observable: antes, si lo primero que encontraba el candado envenenado era una revocación, `ipc.controller_poisoned` no constaba hasta la siguiente acción o vuelta del vigilante (un segundo como mucho).
- **Menor 3.** Anotado en el apartado 4.
- **La revocación que encuentra libre el controlador ya no llama a `Hold::close`** (decisión 0048). La medida de mutación mostró que borrar esa llamada no cambiaba nada: el `Drop` del `Hold` hace lo mismo (cierra, aplica lo llegado y sale por la puerta con la cámara retirada). Se quitó la llamada y la función; `Hold::revoke` toma el controlador, dice si estaba envenenado y lo suelta. Donde este documento dice que quien revoca «cierra el almacén y sale como cualquier dueño», lo hace por esa vía. Las filas `Hold::close` de las tablas de mutación de arriba son de entonces.
- **Menores 4 a 12.** El cruce 14 cuenta que el diálogo se abrió; las pruebas del borrado sin completar afirman que la trampa saltó y cómo encontró el controlador; las negaciones por `try_recv` de las pruebas de logind se sustituyen por un orden observable o por un margen; logind gana pruebas para el aviso de suspensión ilegible, la sesión que deja de ser la activa, la suscripción que falla, el retraso que se vuelve a tomar al reanudar y las tres vías con sesiones distintas; la prueba que llamaba al bus real del sistema se sustituye por dos sobre `watch_bus`, deterministas (`connect` sin bus, `session` con un bus que no conoce a quien llama); `start_error_token` se prueba para `Setup`, `Json` y las variantes sin texto; los comentarios de «los siete eventos» dicen lo que cada prueba fija; el apoyo duplicado se comparte.

`sealedlines` pasa de 129 a 134 pruebas. Mutantes a mano de esta revisión (cada uno contra las pruebas de `sealedlines` sin `races`): 20 aplicados, 20 cazados; uno (`unwrap_or(true)` por `unwrap_or(false)` en el aviso ilegible) sobrevivió a la primera versión de su prueba, porque pedir otro retraso también suelta el anterior, y muere desde que la prueba comprueba que no se pidió ninguno.

Sin probar: la rama `Runtime` de `start_error_token` (su contenido es de `tauri-runtime`, que el paquete no declara, y no hay forma de obtener uno sin ventana) y `watch_linux`, que ya solo lee la variable de entorno y abre el bus del sistema y solo compila en Linux.
