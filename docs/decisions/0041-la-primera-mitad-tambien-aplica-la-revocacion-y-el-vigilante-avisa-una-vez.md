# 0041 · La primera mitad también aplica la revocación, el vigilante avisa una vez y el cableado de seguridad se decide sin ventana

Fecha: 24 de diciembre de 2026

## Contexto

La novena auditoría de Rust (B: `store`, `desktop`, `verifier`, `mobile`, `ios` y `src-tauri`; solo lectura, en macOS, sobre `d59e603a`) dio 9 en código y 9 en arquitectura, con tres hallazgos que bloqueaban el 10 y ocho menores. Ninguno estaba reproducido; los tres salían de la lectura.

- **B1.** Una acción que pregunta se parte en dos mitades (decisión 0037). La primera aplicaba la revocación pendiente al terminar, pero no cuando terminaba en una pregunta: una revocación que llegara mientras `begin` tenía el controlador dejaba la marca, la mitad soltaba el candado sin mirarla y el diálogo se abría con el almacén abierto, hasta que el vigilante lo cerraba en su vuelta (un segundo como mucho). Tampoco publicaba el permiso de cámara de la pantalla que dejaba. Dos comentarios y la decisión 0037 decían lo contrario.
- **B2.** Sin monitor de energía, el vigilante emitía `privacy-lock` cada segundo. La interfaz responde a ese aviso vaciando la pantalla y cerrando sus diálogos, así que confirmar un borrado de pánico era casi imposible y el ejemplo ficticio parpadeaba.
- **B3.** Tres decisiones de seguridad del adaptador no tenían prueba porque vivían pegadas a la ventana: qué hace `PowerWatch::attend` con cada aviso, qué hace el vigilante al perder el monitor y a qué direcciones puede navegar la vista web.

## Decisión

### B1 · Las dos salidas de la primera mitad pasan por `settle`

`run_with` entrega lo que deja `begin` a `Shared::settle_step` antes de soltar el controlador:

- si la acción terminó, su vista pasa por `settle`, como antes;
- si pregunta, pasa por `settle` la vista del momento, que es sobre la que se abriría el diálogo. Así se publica el permiso de cámara de esa pantalla (elegir un archivo desde el lector lo cierra, y la cámara se retira ya, no cuando la persona conteste) y se aplica la revocación pendiente. Si el almacén queda cerrado, **no se pregunta**: la acción termina ahí con `resume(pregunta, None)`, que es la respuesta «bloqueado» (`UI_LOCKED`) que el núcleo ya daba a un diálogo contestado tras el cierre, y retira la pregunta.

Queda un resquicio que esa mirada no puede cubrir: una revocación que llega después de ella y antes de que el candado se suelte lo encuentra ocupado y deja la marca. `Shared::ask` la mira otra vez, ya con el candado suelto y antes de abrir el diálogo: con marca no pregunta, y la segunda mitad cierra el almacén y responde «bloqueado». Cualquier revocación posterior encuentra el candado libre y cierra ella. Con las dos miradas no hay orden en el que el diálogo se abra sobre un almacén revocado y abierto.

> **Corrección (decisiones 0043 y 0045).** La última frase no era cierta tal como estaba escrita. La 0043 la rebajó: el diálogo se abre con el controlador suelto y una revocación puede llegar con él ya en pantalla. Y la auditoría 11 reprodujo un orden en el que la marca se perdía (la acción que abre el almacén la consumía antes de empezar). La 0045 sustituye la marca por una cuenta de revocaciones tras una puerta: quien tiene el controlador no puede soltarlo sin aplicar las que hayan llegado, así que este resquicio ya no existe.

El estado compartido (`Shared`: el controlador tras su candado, la marca y el permiso de cámara) pasa de `ipc.rs` a `ipc/shared.rs`. `ipc.rs` conserva los comandos y la ejecución de una acción, y ninguno de los dos archivos pasa de 400 líneas.

Cuando la acción termina sin preguntar, ese mismo resquicio (una marca que llega tras la última mirada y antes de soltar) lo sigue recogiendo el vigilante en su vuelta, a lo sumo un segundo después, y la revocación que precede a una suspensión o a un cierre de sesión lo espera. El comentario de `settle_when_free` lo dice así.

> **Corrección (decisión 0045).** Ese resquicio ya no existe y el vigilante no recoge revocaciones atrasadas: mirar si queda alguna y soltar el controlador ocurren juntos, con la puerta tomada.

### B2 · El aviso sale una vez

La decisión del vigilante sobre el monitor es `watchdog::guard_monitor(shared, lee, leía, avisar)`:

- la vuelta en la que se pierde apaga el testigo, revoca, anota `session.monitor_lost` y `session.revoked`, y avisa a la interfaz: una vez;
- las siguientes solo repiten `enforce_lock()`, sin aviso ni constancia.

No hace falta repetir el aviso «cuando de verdad se bloquea»: sin testigo el núcleo no abre ningún almacén (`port_store_is_not_opened_without_a_session_watch`), así que tras la primera vuelta no puede haber un bloqueo nuevo que anunciar; una acción que estuviera a medias al perderse el monitor ve la marca y devuelve ella la vista bloqueada, y `announce_locked` sigue pidiendo refrescar el estado cada segundo. Desaparece el `let _ = handle.emit(…)` que duplicaba `notify` y callaba el fallo.

Queda escrito y probado lo que ya ocurría: un monitor que volviera a leer no enciende el testigo. Solo lo enciende el arranque.

### B3 · Tres decisiones, y dos más, fuera de la ventana

- `lifecycle::attend_events(avisos, pantallas, revocar)`: recorre los avisos del monitor, revoca antes de contestar al sistema y revoca al apagarse las pantallas. `PowerWatch::attend` solo lee el monitor y se la pasa. Las pantallas se leen ahora antes de recorrer los avisos y no después; es el mismo instante a efectos de lo que se decide.
- `watchdog::guard_monitor` (arriba) y `watchdog::announce_locked(shared, llegó, emitir)`. El vigilante sale de `setup.rs` a su módulo: `setup` construye la aplicación y `watchdog` es el hilo.
- `setup::navigation_allowed(url, desarrollo)`: la lista de direcciones, con la compilación de desarrollo como parámetro para poder probar las dos. Se compara el origen entero. Antes, `http://tauri.localhost` valía con cualquier puerto y el servidor de desarrollo con cualquier esquema; ahora el puerto del origen propio es el de por omisión y el servidor de desarrollo es `http://127.0.0.1:1420`, que es lo que declara `tauri.conf.json` (una prueba los casa).
- Al releer los vecinos con el mismo criterio salieron dos decisiones más del mismo tipo, y se extrajeron igual: `camera::reader_is_shown(ventana, lector)` (quién puede recibir la cámara) y `setup::window_change(evento)` (perder el foco tapa, cerrar revoca).

### Menores

1. **Plazo por plataforma.** `reason::patience(motivo, sistema)` sustituye a `system_waits` y a `SLEEP_PATIENCE`. Fuera de Windows, tres segundos (logind concede cinco por omisión; macOS no espera, y aguardar solo aprovecha lo que tarde en dormirse). En Windows, uno antes de suspender (el aviso dispone de unos dos y `rightkit-power` reserva hasta 1,5 a la respuesta, que llega en cuanto se atiende el aviso) y dos antes de cerrar la sesión (el sistema se retiene tres). El sistema es un parámetro, así que los cuatro plazos se prueban en macOS.
2. **`vault/error.rs`** atribuía `vault.create_rollback_failed` a `open.rs`; está en `create.rs`.
3. **Una sola regla para el fallo a media operación**, en `sealedlines-verifier`: `answered` contiene el pánico, olvida la sesión y responde `MOBILE_INTERNAL`. iOS deja de olvidar la sesión por su cuenta (su `catch_unwind` queda para un pánico de la propia frontera, que no toca la sesión) y Android recibe ahora el rechazo en lugar de una excepción de Java con la sesión a medias. El comentario que decía que el estado «sigue siendo coherente» desaparece: ya no hace falta que lo sea.
4. **`session::locked()`** es `pub(super)` y `handlers/codes.rs` la usa en lugar de reconstruir el fallo.
5. **La vigilancia de Linux corre en un hilo propio** (`std::thread::spawn` + `block_on`), no en una tarea del entorno asíncrono: la espera de hasta tres segundos de `revoke` ocupa ese hilo y ninguno más.
6. **`sealedlines-mobile` comprueba sin dispositivo** que exporta exactamente los métodos `native` de `Core.java`, con el nombre que busca la máquina virtual (`Java_` + paquete + clase + método), los mismos tipos y el mismo orden, y que la biblioteca que carga la clase es la que compila el crate.
7. **`UNWRITABLE`** desaparece: era `INTERNAL` con otro nombre.
8. **Pruebas.** `action`, `unlocked`, `store_is_open` y `scanning` viven una vez en `ipc/tests.rs`; sobran y se retiran los dos `let reasons = REASONS;`; `forms.rs` usa `screens::revealed`.

## Alternativas

- **B1: devolver la vista bloqueada sin pasar por `resume`.** Dejaría la pregunta abierta en el controlador hasta la siguiente acción y daría una respuesta distinta (sin `UI_LOCKED`) de la que recibe quien contesta un diálogo tras el cierre. `resume(pregunta, None)` es el camino que ya existía y estaba probado.
- **B1: que `settle` diga si revocó.** No hace falta: al ir a preguntar el almacén estaba abierto (las cinco acciones que preguntan lo exigen), así que una vista bloqueada tras `settle` solo puede venir de una revocación o de la inactividad, y en los dos casos no hay que preguntar.
- **B1: volver a tomar el candado tras soltarlo para cerrar el resquicio.** La mirada de `ask` lo cierra sin un tercer candado y deja el cierre a la segunda mitad, que ya lo hacía.
- **B2: repetir el aviso solo cuando `enforce_lock` cierre un almacén** (lo que el informe dejaba como opción). Obligaría a que el núcleo dijera si cerró algo, para un caso que no puede darse sin testigo.
- **B3: probar con el entorno de pruebas de Tauri** (`tauri::test`). Activaría una característica de la dependencia solo para las pruebas y seguiría sin monitor de energía. Las funciones extraídas no necesitan ventana.
- **Menor 3: que el candado envenenado sea la señal** (olvidar la sesión al encontrarlo así). Dejaría a cada plataforma responder a su manera al fallo, que es lo que se quería unificar.
- **Menor 5: `revoke` asíncrono con `spawn_blocking`.** Cambia la firma de `watch_on`, `watch_linux` y `watch_session` y sus pruebas, en código que no se puede compilar aquí. El hilo propio es el mismo camino por el que las pruebas ya ejecutan la vigilancia (`block_on` en un hilo).

## Discrepancias con el informe

Ninguna de fondo. Dos matices:

- **B1.** El informe proponía una mirada, antes de soltar el candado. Se añade la segunda (`ask`), porque con una sola el comentario «el diálogo no se abre sobre un almacén revocado» seguiría sin ser cierto en un orden posible.
- **B3.** `attend_events` recibe las pantallas como un valor (`Display { was_off, is_off }`) y no como dos booleanos sueltos: en la llamada no se pueden cruzar.

## Consecuencias

- **Contrato IPC**: sin cambios. No se tocan las doradas ni `ui/src/ipc/types.ts`.
- **Registro**: sin eventos nuevos. Sin monitor, `session.revoked` (`reason = "monitor_lost"`) y `session.monitor_lost` siguen saliendo una vez.
- **Comportamiento visible**: sin monitor de energía, la interfaz recibe `privacy-lock` una vez y no cada segundo; una acción con diálogo interrumpida por una revocación en su primera mitad responde «bloqueado» sin abrir el diálogo; en Windows la espera previa a suspender o cerrar sesión es más corta; en Android un fallo del núcleo llega como `MOBILE_INTERNAL`.
- **Navegación**: `http://tauri.localhost:<puerto>` y el servidor de desarrollo por otro esquema ya no se admiten. Tauri no usa ninguno de los dos.
- `sealedlines-app` entra en las dependencias de desarrollo de `src-tauri`, por el puerto del reloj de una prueba.
- La decisión 0037 se corrige donde daba la revocación por aplicada «al terminar» y el plazo por único.

## Pruebas

- `ipc::tests::first_half` (adaptador real, almacén SQLCipher, sin ventana). Un reloj de pega revoca la sesión en el momento en que el núcleo lo consulta dentro de `begin`: la revocación encuentra el candado ocupado (`RevokeLock::Busy`), el diálogo no se abre, la vista es «bloqueado» y el almacén queda cerrado; sin revocación la misma acción pregunta una vez; tras reabrir, la acción se repite y pregunta; la marca que llega tras la mirada y antes de soltar se ve en `ask`; y elegir un archivo desde el lector retira la cámara antes de que el diálogo se abra. Con la rama `Ask` como estaba, tres de ellas fallan (comprobado deshaciendo el cambio).
- `watchdog::tests`: treinta vueltas sin monitor avisan una vez, anotan dos eventos del adaptador y dejan el almacén cerrado y el testigo apagado; una vuelta posterior revoca en silencio; con el monitor leyendo no se toca nada y uno que vuelve no enciende el testigo; el recordatorio de estado no sale con el almacén abierto y anota un solo fallo por racha.
- `lifecycle::tests`: el cierre de sesión se revoca antes de contestar al sistema (`Ack::is_done` es falso al revocar y cierto al volver); la suspensión se contesta sin revocar otra vez; los avisos revocan en su orden y volver no revoca; las pantallas que se apagan revocan después de los avisos, una vez.
- `setup::tests`: las direcciones propias, las del servidor de desarrollo solo al desarrollar y dieciséis rechazadas (`https://tauri.localhost.ejemplo`, otro puerto, otro esquema, `file:`, `data:`…); el puerto es el de `tauri.conf.json`; los eventos de la ventana. `camera::tests`: solo la ventana principal con el lector abierto.
- `ipc::tests::asking`: los plazos por sistema caben en lo que cada uno concede.
- `sealedlines-verifier` (`tests`): una operación que falla a medias responde `MOBILE_INTERNAL`, no envenena el candado y deja la sesión olvidada; la siguiente funciona. `sealedlines-ios`: un pánico de la frontera no cruza y no toca la sesión. `sealedlines-mobile` (`tests`): los seis métodos nativos y el nombre de la biblioteca.
- **No ejecutado**: nada de `cfg(windows)` ni el `cfg(target_os = "linux")` de `lifecycle::start` (el hilo propio de la vigilancia), que no se compilan desde macOS; se razonaron los imports y las variables de cada plataforma y corren en la CI. Los plazos de Windows salen de la lectura de `rightkit-power` 0.2.0, no de una medición. Tampoco la ventana real: que `privacy-lock` ya no cierre el diálogo de pánico cada segundo se comprueba en la decisión del vigilante, no en la interfaz.
