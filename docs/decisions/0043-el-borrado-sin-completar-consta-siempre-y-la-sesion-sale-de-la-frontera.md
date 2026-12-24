# 0043 · El borrado de pánico sin completar consta siempre, la sesión del adaptador sale de la frontera con la vista web y Windows se analiza desde macOS

Fecha: 24 de diciembre de 2026

## Contexto

La décima auditoría de Rust (B: `store`, `desktop`, `verifier`, `mobile`, `ios` y `src-tauri`; solo lectura, en macOS, sobre `7a80d607`) dio 7 en código y 9 en arquitectura, con tres hallazgos que bloqueaban el 10 y nueve menores.

- **B1 (reproducido).** La aplicación no compilaba en Linux: el arreglo de la ronda anterior retiró de `setup.rs` la importación de `MAIN_WINDOW`, que solo usa una línea `cfg(target_os = "linux")`. Ningún control local compila ese código en macOS, y la decisión 0041 lo daba por bueno porque «se razonaron los imports».
- **B2 (reproducido).** `Shared::settle` devolvía `controller.view()` al aplicar una revocación pendiente, y con ello perdía `error`, `error_code` y `help` de la acción. Un borrado de pánico que no pudo terminar y coincidía con una revocación (pantallas apagadas, bloqueo, suspensión) se contestaba con la pantalla de inicio, sin fallo, y el almacén seguía en disco. Además la interfaz, al recibir `privacy-lock`, descarta la respuesta que tenga en curso: corregir solo el núcleo no bastaba para que la persona lo viera.
- **B3 (de la lectura).** `enforce_lock` retiraba el permiso de cámara y después dejaba la marca; `settle` publicaba el permiso y después miraba la marca. Había un orden en el que la cámara quedaba concedida con la sesión revocada, hasta la vuelta siguiente del vigilante. Un comentario decía que no lo había.

B1 y B3 llegaron arreglados en `029d9ac7`. Esta decisión recoge su comprobación, el arreglo de B2 de extremo a extremo, los nueve menores y lo que se hizo con la causa de fondo de B1.

## Decisión

### B2 · El fallo de la acción sobrevive al cierre, y el borrado sin completar es un estado, no una respuesta

Son dos cambios, porque son dos pérdidas distintas.

**El adaptador no borra el fallo.** `Shared::apply_revocation` cierra el almacén y devuelve la vista que queda con el `error`, el `error_code` y la `help` de la acción. Cerrar cambia la pantalla; no cambia lo que le pasó a la acción. Vale para cualquier acción, no solo para el borrado: un desbloqueo con una frase que no abre sale con su motivo aunque coincida con una revocación.

**El núcleo recuerda el borrado sin completar.** Conservar el fallo en la respuesta no garantiza que la persona lo lea: la interfaz la tira si llega después de un `privacy-lock`, y también si la persona pide bloquear o volver al inicio antes de que llegue (decisión 0030). Ninguna de las dos reglas de la interfaz es un error; las dos existen para que no se pinte el contenido de un almacén ya cerrado. Lo que falla es tratar «quedan datos que pediste destruir» como el resultado de una acción, que solo se dice una vez.

El controlador guarda qué dejó sin destruir un borrado de pánico confirmado (`Unwiped::One(modo)` o `Unwiped::Every`) y lo dice en **toda** proyección con el aviso `Notice::WipeUnfinished`, también en la consulta de estado que la interfaz hace cada segundo. Reglas:

- Se anota cuando el borrado confirmado falla al ejecutarse, con cualquier fallo. Un borrado rechazado antes de tocar nada (sin confirmación, o del modo actual sin modo) no anota nada.
- Lo retira un borrado posterior que lo abarque y termine bien: el de todo retira cualquiera; el de un modo, solo el de ese modo. Dos fallos de modos distintos se suman en `Every`.
- No lo retiran ni bloquear, ni volver al inicio, ni elegir modo, ni una revocación, ni el paso del tiempo. Dura lo que el proceso: no se guarda en disco.
- Va antes que cualquier otro aviso. La proyección solo tiene un hueco de aviso, y es lo único que la persona no puede dejar de saber.
- No lo toca la frase de coacción: que el aviso cambiara al escribirla la delataría.

La interfaz no cambia de reglas. Pinta `wipe_unfinished` como cualquier aviso, con su texto en los siete idiomas, y lo recibe por el camino que ya tenía: tras un bloqueo anunciado por el núcleo, la primera consulta que responde bloqueada vuelve a pintar la vista (`restores`), y esa consulta ya trae el aviso.

**Cambio del contrato IPC:** una clave nueva de aviso, `wipe_unfinished`, sin datos. Cambian `crates/desktop/tests/golden/text.json`, `ui/src/ipc/text.ts`, `ui/src/test/coreMessages.ts` y `core.ts` de los siete catálogos. No cambia ninguna acción, ninguna pantalla ni ningún otro campo.

### B3 · Dos miradas a la marca, y la carrera reproducida

El orden de `enforce_lock` (marca, después permiso) era el arreglo propuesto y es correcto: o `settle` ve la marca, o la retirada del permiso es la última escritura. Se añade una mirada: `settle` mira la marca antes de publicar el permiso y otra vez después (`apply_revocation`, `publish`, `apply_revocation`). Con una sola mirada, posterior, una acción que terminara en el lector con la marca ya puesta publicaba el permiso un instante antes de retirarlo. Con las dos, la marca que ya estaba se aplica antes de publicar nada.

Queda escrito lo que sí puede pasar y no es un fallo: la revocación que llega después de la segunda mirada, con el controlador aún tomado, deja la marca y retira el permiso ella; el almacén lo cierra el siguiente que tome el controlador, una acción o el vigilante en su vuelta (un segundo como mucho), y la que precede a una suspensión o a un cierre de sesión lo espera con su plazo.

La marca no se retira cuando `enforce_lock` cierra el almacén en el acto. Se probó a retirarla y se descartó: esa escritura podía borrar la marca de otra revocación posterior que hubiera encontrado el candado ocupado. Quien recoge una marca ya aplicada cierra un almacén cerrado, que no hace nada, y lo hace antes de empezar la acción.

La carrera, que el informe no pudo reproducir, queda reproducida: `settle_racing_a_revocation_never_leaves_the_camera_granted` cruza `settle` y `enforce_lock` 200 000 veces con dos hilos que esperan sin dormirse y un desfase que cambia en cada vuelta. Con el orden anterior de `enforce_lock` falla en las tres ejecuciones que se hicieron (vueltas 56 440, 57 261 y 138 774); con el actual pasa.

> **Corrección (decisión 0045).** Este apartado describe un protocolo que la auditoría 11 demostró incompleto. Tres de sus afirmaciones no se sostenían: que el orden «marca, después permiso» bastara (la acción que abre el almacén consumía la marca antes de `begin`, y la revocación se perdía con el almacén abierto); que la marca que llega tras la segunda mirada la recogiera siempre «el siguiente que tome el controlador» sin daño (si el siguiente era un desbloqueo, la recogía antes de abrir); y que retirar la marca al cerrar en el acto fuera siempre inseguro. La 0045 retira la marca, las dos miradas y el papel del vigilante en esto: hay una cuenta de revocaciones que nadie borra y el controlador solo se suelta, con la puerta tomada, cuando su dueño las ha aplicado todas. La prueba de los 200 000 cruces sigue, ahora sobre la salida del dueño (`release_racing_a_revocation_never_loses_it_nor_leaves_the_camera_granted`).

### Menor 1 · La pregunta se guía por el núcleo, y después por la marca

`Shared::ask` leía la marca sin candado. Si el vigilante la recogía entre las dos mitades, o una acción que protege cerraba la sesión, la marca ya no decía nada y el diálogo se abría sobre una sesión cerrada (la respuesta se descartaba bien). Ahora `ask` mira dos cosas, en este orden:

1. `still_awaits`: vuelve a tomar el controlador un instante, aplica lo pendiente y pregunta al núcleo, con `Controller::awaits`, si la pregunta sigue esperando respuesta. Un controlador envenenado no espera nada.
2. `ask_unless_revoked`: ya con el controlador suelto, lee la marca. La que se ve ahí es la de una revocación que llegó mientras se miraba: encontró el controlador tomado y no pudo cerrar.

Con las dos, una revocación anterior al diálogo o está aplicada, o está marcada y vista, o llega con el controlador libre y cierra ella. Si no se pregunta, la segunda mitad aplica lo pendiente y responde «bloqueado».

Se rebaja además lo que afirmaban `ipc.rs` y la decisión 0041 («no hay orden en el que el diálogo se abra sobre un almacén revocado»). El diálogo se abre con el controlador suelto, así que una revocación puede llegar con él ya en pantalla o a punto de estarlo: encuentra el candado libre, cierra el almacén en el acto y el núcleo descarta lo que la persona elija. Lo que se garantiza es que no se pregunta por una sesión que estaba cerrada, o a punto de cerrarse, la última vez que se miró. Queda un caso sin cubrir, y se deja escrito: que en ese instante tenga el controlador el vigilante o una acción que protege y la revocación llegue después de su última mirada; la marca espera entonces a la vuelta siguiente del vigilante, un segundo como mucho, con el diálogo abierto.

> **Corrección (decisión 0045).** El caso sin cubrir ya no existe: el vigilante y las acciones que protegen sueltan el controlador como cualquier otro dueño, aplicando antes la revocación que les llegó. `ask_unless_revoked` desaparece, porque la mirada de `still_awaits` no puede soltar el controlador con una revocación sin aplicar. Sigue siendo cierto, y es lo único que queda, que una revocación puede llegar con el diálogo abierto o a punto de abrirse: encuentra el controlador libre y cierra en el acto.

### Menor 9 · `session` es un módulo propio y `setup` compone

`Shared` vivía en `ipc`, el adaptador de entrada, y `lifecycle`, `watchdog`, `camera` y `setup` dependían de `ipc` para revocar.

- `src-tauri/src/session.rs` (antes `ipc/shared.rs`) y `session/revoke.rs` (antes `ipc/revoke.rs`): el estado, cómo se ejecuta una acción (`Shared::run`, antes `ipc::run_with`) y cuándo se aplica una revocación. No importa `tauri` ni `ipc`. Sus campos son privados; `ipc` ya no toca el candado ni la marca.
- `Shared::revoke(motivo, avisar)` recibe cómo avisar. Quien tiene la ventana pasa `ipc::announce_lock`.
- `ipc` queda en lo que es la frontera con la vista web: los dos comandos, quién puede llamarlos, los diálogos nativos y los avisos a la interfaz.
- `setup::compose(carpeta, documentos)` construye el controlador sobre los adaptadores reales y la sesión sobre él. `Shared::new` desaparece: la sesión se construye con `Shared::over(controlador, testigo, documentos)`.
- `MAIN_WINDOW` pasa a la raíz del adaptador (`main.rs`): la usan `ipc`, `camera` y `setup`, y `camera` deja de depender de `ipc`.

Las pruebas de la sesión se mudan con ella a `session/tests/`. Las de registro se parten sin cambiar lo que comprueban: cuatro eventos en `ipc/tests/log.rs` y tres en `session/tests/log.rs`, los mismos siete.

### Los demás menores

2. `lifecycle/tests.rs` decía que la vigilancia de Linux se lanza «en segundo plano» y que el futuro «se entrega a otro hilo». Desde la 0041 se crea dentro del hilo: se corrige el comentario y se retira `assert_send`, que ya no protegía nada.
3. `ipc_golden_views.rs` citaba `rows[].invisible`, que `ReviewRow` no tiene desde `55061018`. El comentario dice ahora que existió y qué lo sustituye.
4. `verifier/src/session/tests.rs`: `MOBILE_INTERNAL` sale también tras un fallo a media operación y desde la frontera de cada plataforma.
5. `verifier/src/session.rs`: fuera el `#![forbid(unsafe_code)]` que repetía el de `lib.rs`.
6. `logind/tests.rs`: `watch_without_a_session_of_the_user_fails_at_the_session_step` era un subconjunto de `watch_that_is_never_established_revokes_as_lost`. Queda una prueba con las aserciones de las dos.
7. El envenenado del candado se escribe una vez (`poison_mutex` y `poison` en `session/tests.rs`) y lo usan las tres pruebas que lo repetían.
8. `diag_unreadable_import_records_the_code_of_the_import_layer` admitía cualquier `IMP_*` o `APP_INPUT`. Esos bytes solo pueden dar `IMP_ENCODING`: se exige ese código en el registro y en la vista, y el motivo `ImportEncoding`.

### La causa de fondo de B1: qué se puede comprobar aquí

**Windows.** `cargo check --target x86_64-pc-windows-msvc` no funciona desde macOS: el almacén compila OpenSSL y SQLCipher, y la configuración de OpenSSL para `VC-WIN64A` falla sin el compilador de Microsoft («build file wasn't produced»). Con el destino `x86_64-pc-windows-gnu` y mingw-w64 sí: `cargo clippy --target x86_64-pc-windows-gnu --workspace --all-targets --locked -- -D warnings` termina con 0 en este equipo, y compila todo el código `cfg(windows)` del espacio de trabajo, pruebas incluidas. Hay que fijar el compilador por destino (`CC_x86_64_pc_windows_gnu` y los demás): con un `CC` del entorno apuntando a clang, OpenSSL no compila.

Queda como `sh scripts/windows-lint.sh`, **fuera** de `scripts/functional.sh`. Engancharlo obligaría a instalar mingw-w64 en cada equipo y en el contenedor de Linux, una herramienta que el proyecto no usa para nada más, y en Windows repetiría con otro entorno lo que el propio control ya compila con MSVC. Es el mismo criterio que dejó `scripts/shellcheck.sh` fuera. Sin mingw-w64 o sin el destino de Rust el guion no analiza nada y lo dice. No enlaza ni ejecuta, y es el entorno GNU: no sustituye a los trabajos de Windows de GitHub. En el espacio de trabajo no hay ningún `cfg(target_env)`, así que el código que ve es el mismo.

**Linux.** No hay forma de comprobar tipos para Linux desde macOS: `webkit2gtk` y sus bibliotecas de sistema se resuelven con `pkg-config` al compilar. El control local es `sh scripts/linux-container.sh` (Docker), que ejecuta la etapa funcional entera en Ubuntu.

Se repasó a mano todo el código de plataforma de `src-tauri`. Casi todo lo de Windows es `cfg(any(macos, windows))` y casi todo lo de Linux (`logind.rs`, `watch_session`) se compila también en las pruebas de macOS. Lo que solo compila Linux son tres trozos: `lifecycle::start`, las dos líneas de `setup::install` que preparan la cámara y `camera::enable`. Los dos primeros se comprobaron con el truco del auditor, cambiando el `cfg` en una copia de trabajo para que entraran en la compilación de pruebas de macOS: sin errores ni avisos. `camera::enable` (webkit2gtk) no se puede comprobar así; no se ha tocado.

## Alternativas

- **B2: que la interfaz no descarte la respuesta del borrado.** Habría que distinguir en `exchanges.ts` unas respuestas que sobreviven a un bloqueo, y seguiría perdiéndose si la persona pide volver al inicio antes de que llegue. Decide la interfaz lo que es del núcleo.
- **B2: repetir el fallo en `error` hasta la siguiente acción de la persona.** No cambia el contrato, pero `error` es «el fallo de la última acción» y la interfaz lo trata así (lo sustituye el resultado siguiente). Y «hasta la siguiente acción» no garantiza nada: esa respuesta también puede descartarse.
- **B2: una acción para darse por enterado.** Es la única forma de retirar el aviso sin completar el borrado, y cambia más el contrato. Se prefiere que el aviso diga un hecho que deja de ser cierto cuando el borrado termina.
- **B2: que el aviso ceda ante los demás.** Una acción con aviso propio en el primer segundo lo taparía antes de que nadie lo leyera. La contrapartida se acepta: mientras dure, los demás avisos no se ven.
- **Menor 9: dejar `Shared` en `ipc` y mover solo la composición.** `lifecycle` y `watchdog` seguirían dependiendo del adaptador de entrada para revocar.
- **Windows: enganchar el análisis en `functional.sh` cuando haya mingw-w64.** Un control que se salta en silencio donde falta la herramienta parece más de lo que es. Mejor una orden aparte, que falla si no puede hacer su trabajo.

## Consecuencias

- Tras un borrado de pánico que no termina, la aplicación muestra «Hay un borrado de pánico sin completar…» en todas las pantallas hasta que otro borrado lo completa o se cierra la aplicación, y mientras tanto no se ven los demás avisos de estado (almacén abierto, archivo creado). Los fallos siguen viéndose.
- El aviso no sobrevive a un reinicio. Tras reiniciar, lo que quede en disco se ve como siempre: el modo ofrece desbloquear en vez de crear.
- Una vista bloqueada puede llevar ahora un fallo que no es `UI_LOCKED`: el de la acción que se cruzó con la revocación.
- `ask` toma el controlador una tercera vez por acción que pregunta. Si en ese momento una acción que protege lo tiene (un borrado sobrescribiendo archivos), el diálogo espera a que termine y después no se abre.
- La afirmación de la decisión 0041 sobre el diálogo queda sustituida por la de esta.

## Pruebas

- `crates/desktop/src/tests/coercion/unfinished.rs` (8): el aviso en la consulta de estado; sobrevive a inicio, modo, bloqueo y revocación; precede a los demás avisos; lo retira el borrado que termina; un modo no salda el de todo ni el del otro; dos modos piden el de todo; un rechazo previo no anota nada. `tests/asking.rs` comprueba `Controller::awaits` abierta, tras revocar, tras el sondeo y tras otra acción. `ipc_golden_text.rs` y la dorada llevan la clave nueva.
- `src-tauri/src/session/tests/unfinished_wipe.rs` (5): la reproducción del informe (reloj que revoca dentro de `begin`, otra sesión con el lector abierto) da ahora `VAULT_LOCKED`, el motivo y el aviso, con `viewer.db` en disco; la consulta siguiente y el vigilante lo mantienen; repetido cuando puede terminar, se retira; un desbloqueo rechazado conserva su motivo; una acción aceptada no inventa ninguno.
- `session/tests/races.rs` (5): la carrera de B3 con 200 000 cruces; una acción entera y una acción que pregunta contra una revocación, con hilos y barrera, que acaban siempre con el almacén cerrado, la cámara retirada y la marca recogida; dos revocaciones seguidas no se pisan; la marca de una revocación ya aplicada no cierra la sesión siguiente.
- `session/tests/open_store.rs`: la revocación entre las dos miradas y la posterior a la última, cada una por su camino. `session/tests/first_half.rs`: el vigilante recoge la marca, una acción que protege cierra, el controlador se envenena o la revocación llega mientras se mira, y el diálogo no se abre en ninguno de los cuatro; sin nada de eso, se abre una vez.
- `src-tauri/src/setup/tests.rs`: la sesión compuesta arranca cerrada y sin vigilancia, y no abre ningún almacén hasta que el testigo se enciende.
- `ui/src/components/protection.test.tsx` y `ui/src/state/useController.test.tsx`: la respuesta del borrado se descarta por un `privacy-lock` y el aviso se pinta con la consulta siguiente; sin carrera, se ve el motivo y el aviso sigue tras la consulta.
- `sh scripts/windows-lint.sh` en macOS ARM64 con mingw-w64: 0. `sh scripts/shellcheck.sh`: sin avisos.

No verificado: nada en un Windows o un Linux reales; `camera::enable`; el aviso en la ventana real.
