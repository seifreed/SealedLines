# 0037 · El controlador libre mientras la persona contesta, el nombre del archivo por clave y un almacén que no queda a medias

Fecha: 24 de diciembre de 2026

## Contexto

La octava auditoría de Rust (B: `store`, `desktop`, `mobile` y `src-tauri`; solo lectura, en macOS) dejó seis hallazgos que bloqueaban la nota y dieciséis menores. Los que piden una decisión:

- **B1.** El adaptador retenía el candado del controlador mientras un diálogo nativo estaba abierto, que es lo que la persona tarde en contestar. Bloquear la pantalla, suspender, cerrar la ventana o cumplir el plazo de inactividad dejaban solo una marca: el almacén, su clave, el borrador y la importación seguían en memoria hasta que el diálogo volvía. En Linux, además, el retraso de la suspensión se soltaba nada más revocar, hubiera cerrado o no. Era el hallazgo 5 de la auditoría 7, resuelto solo para el controlador libre, y los comentarios y la decisión 0036 decían lo contrario.
- **B2.** Repetir una petición o una ampliación proponía `entrega.slines`. Y los tres nombres propuestos los escribía el núcleo en castellano, contra las decisiones 0026 y 0030.
- **B3.** La decisión 0036 y `handlers/guard.rs` decían que los métodos repetían la guarda «solo después de un diálogo». Diecinueve la repetían al empezar: dos fuentes para la misma regla.
- **B4 a B6.** Sin prueba que leyera la lista de control de acceso de Windows; dos pruebas del registro que emitían ellas mismas el evento que comprobaban; y tres caminos de la vigilancia de Linux sin probar.
- **Menor 13.** Un proceso que muere mientras crea un almacén dejaba un archivo vacío o a medias que contaba como almacén, no se abría con ninguna frase y ya no dejaba crearlo.

## Decisión

### Una acción que pregunta se parte en dos

El controlador tiene dos entradas además de `dispatch`: `begin(acción)` termina con la proyección o con una **pregunta** (`Step::Ask`), y `resume(pregunta, respuesta)` sigue. Las cinco acciones que abren un diálogo (`import`, `choose_exchange`, `commit`, `decide` al conceder y `request`) hacen antes de preguntar todo lo que puede rechazarse (decisión 0034) y dejan lo que les queda por hacer **dentro del controlador** (`Questions`), no en manos de quien pregunta. La pregunta que sale lleva solo qué preguntar, un número de serie y la operación del diagnóstico, que es una sola para las dos mitades.

Consecuencias de guardarlo dentro:

- Cerrar la sesión (`lock`, inactividad, volver al inicio, cambiar de modo, pánico) retira la pregunta y **descarta en ese momento** lo que la acción dejó a medias: la vista previa con sus mensajes no sobrevive al cierre en la pila de otro hilo.
- `resume` comprueba la sesión antes que nada. Si se cerró, la respuesta es «bloqueado» y la ruta elegida no recibe nada. Volver a abrir el almacén no resucita la pregunta: su número ya no es el de ninguna abierta.
- El sondeo (`status`, `interact`, las imágenes de la cámara) no retira la pregunta. Cualquier otra acción sí: su respuesta no puede aplicarse a un estado que ya es otro. El adaptador no deja llegar ahí más que a las acciones que protegen.

`dispatch(acción, diálogos)` se conserva como composición de las dos mitades para quien usa el controlador desde un solo hilo (las pruebas y el ejemplo de interoperabilidad).

### El adaptador suelta el candado y da turno

`run_action` toma el candado del controlador dos veces, una por mitad, y **lo suelta mientras el diálogo está abierto**. En ese rato:

- revocar (`enforce_lock`) encuentra el candado libre y cierra el almacén en el acto;
- el vigilante (`settle_when_free`) aplica la inactividad y lo pendiente;
- las acciones que protegen (`lock`, `home`, `panic`) se ejecutan sin esperar;
- las demás acciones de la persona guardan **turno** (un segundo candado, `turn`, que no protege ningún dato): van de una en una, igual que cuando el candado del controlador duraba toda la acción.

El candado solo puede encontrarse ocupado lo que dura una acción sin nadie esperando: lo más largo es derivar la clave al abrir. Por eso, cuando el sistema espera a la aplicación para **suspender o cerrar la sesión**, la revocación aguarda a que esa acción termine y solo entonces se suelta el retraso o se contesta al aviso. El plazo es el que cabe en lo que concede cada sistema: tres segundos fuera de Windows (por debajo de los cinco que logind concede por omisión a un retraso) y, en Windows, uno antes de suspender y dos antes de cerrar la sesión (decisión 0041). Si el plazo se agota queda anotado (`session.revoke_pending`) y la acción cierra antes de soltar el controlador. Las demás revocaciones no esperan.

Una revocación que encuentra el candado ocupado deja una marca, y la acción que lo tiene la aplica **antes de soltarlo, en sus dos mitades**: al terminar y también al ir a preguntar. Si la primera mitad ve la marca, el diálogo no llega a abrirse y la respuesta es «bloqueado». Hasta la decisión 0041 la primera mitad no la miraba cuando terminaba en una pregunta: el diálogo se abría con el almacén abierto y lo cerraba el vigilante en su vuelta siguiente, a lo sumo un segundo después. Este texto y los comentarios del adaptador decían lo contrario.

### Guardas: una sola comprobación previa

La tabla de `guard.rs` es la única comprobación antes de empezar; los métodos no la repiten. La sesión se mira otra vez en dos sitios, y ninguno es una segunda regla: en `answer`, que atiende la respuesta a una pregunta, y en los accesos al almacén (`store`, `source`, `viewer`, los puertos de intercambio), que comprueban inactividad y modo porque sin ellos no hay almacén que devolver. `interact` desaparece como método: la guarda exige el almacén y el despacho ya anotó la actividad.

### El nombre del archivo lo redacta la interfaz, por clave

- La vista de consentimiento lleva `output`: la clase de salida que deja confirmarla (`initial`, `request`, `grant`) o nulo si es una entrada. Al repetir una salida es la clase de esa salida, que es lo que faltaba.
- `commit`, `decide` y `request` llevan `file`, opcional: el nombre que la interfaz propone, **sin extensión**, de su catálogo (`files.initial`, `files.request`, `files.grant`, en los siete idiomas). El núcleo lo acota (`OutputName`: una línea escrita, 64 caracteres, sin separadores de ruta ni punto inicial) y le añade `.slines`. No lo guarda, no lo registra y no lo proyecta.
- Sin `file`, el diálogo no propone ningún nombre. El núcleo ya no escribe ninguno.

### El expediente proyecta objetos, no listas paralelas

`case.requests` es una lista de `{position, state, cancellable, reactivable}` y `case.operations` una de `{name, kind, written, retryable}`. Desaparecen `cancellable`, `reactivable`, `operation_kinds` y `retryable` como campos sueltos que había que casar por posición o por nombre.

### Un almacén que se está creando lleva una marca

Antes de crear el archivo del almacén se crea, con el bloqueo de sesión ya tomado, una marca vacía a su lado (`<almacén>.unfinished`), y se retira cuando el almacén queda terminado. Mientras exista:

- `VaultGate::exists` dice que no hay almacén, así que se ofrece crearlo;
- abrirlo se rechaza (`vault.open_rejected`, `reason = "unfinished"`);
- la siguiente creación retira lo que quedó (el archivo y su diario) y empieza de nuevo;
- el borrado de pánico se la lleva, como todo lo que empieza por el nombre del almacén.

La marca se crea solo si no hay almacén, y bajo el bloqueo: nunca puede aparecer junto a un almacén que alguien llegó a recibir. Si no se puede retirar, la creación falla y se deshace. En Unix la carpeta se sincroniza al crearla y al retirarla, para que un corte de corriente no las desordene.

### Lo demás

- **Cerrar fija el modo antes de calcular la pantalla** (`start_over(modo)`): un ejemplo ficticio que no arranca deja la pantalla de inicio, no la de desbloqueo de un modo que ya no hay.
- **Leer antes de mutar**: la lista de expedientes se lee antes de soltar el expediente abierto, y descartar no tira el borrador si no puede enseñar la lista.
- **Borrado de pánico**: una segunda mirada a la carpeta que falla se anota (`step = "enumerate"`) y deja el recorrido incompleto; cada entrada que no se deja leer deja su evento (`step = "entry"`).
- **`Failure`** recoge también el esquema no admitido. `vault/error.rs` dice qué constancia queda fuera a propósito y dónde.
- **`GuardError`** desaparece: cuatro causas que nadie observaba y que no pueden registrarse. Queda `GuardUnsaved`.
- **Windows**: las dos llamadas nativas que publican un archivo reciben la ruta en su forma sin límite de longitud, obtenida del sistema al resolver la carpeta.
- **`Segment`** pasa al dominio (`sealedlines_protocol::shown`): una sola definición para el escritorio, el móvil y el contrato compartido.
- **`clippy.toml` de `desktop`** prohíbe también las consultas al disco por `Path` y el tiempo transcurrido.

### Lo que la auditoría A dejó para después de esta

- **C1.** `commit_initial`, `make_request` y `retry_export` reciben el medio ya elegido (`Output`), como `grant_request`. Recibían `Option<Output>` y devolvían `Cancelled` sin él: una rama que el escritorio nunca recorría, porque trata la cancelación antes de llamar, y que solo ejercitaban sus pruebas. `ExportResult::Cancelled` desaparece: la cancelación la conoce quien pregunta (`Controller::cancel_export`), no los casos de uso. Se retiran las pruebas que solo recorrían esa rama.
- **Menor 13.** `app/src/ports.rs` y `test_support.rs` se parten por puerto (`store`, `gate`, `files`, `codes`; y los dobles `store`, `gate`, `files`, `clock`). Las rutas públicas no cambian: el módulo padre reexporta.

## Alternativas

- **Entregar la continuación al adaptador** (un valor con todo lo pendiente). El adaptador se lo queda mientras espera: tras revocar, la vista previa con sus mensajes seguiría viva hasta que el diálogo volviera, y haría falta una época de sesión para no aplicarla a otra sesión.
- **Cerrar el diálogo desde fuera al revocar.** `rfd` no ofrece cancelar un diálogo síncrono abierto, y en macOS es del sistema.
- **Esperar siempre a la acción en curso al revocar.** Bloquearía el hilo de eventos de la ventana por un bloqueo de pantalla; solo merece la pena cuando el sistema espera la respuesta.
- **Rechazar con un motivo nuevo cualquier acción que llegue con una pregunta abierta.** Otra clave en siete idiomas para algo que el turno del adaptador ya impide.
- **Derivar el nombre del archivo en el núcleo** (`operation_id.kind(mode)` y tres constantes). Corrige el nombre equivocado y deja el castellano en el núcleo.
- **Que `file` sea obligatorio.** Al denegar o al salir por códigos no hay archivo; sin nombre, un diálogo sin propuesta es mejor que un rechazo.
- **Crear el almacén con un nombre temporal y renombrarlo al terminar** (lo que proponía el informe). SQLite guarda el nombre con el que abrió el archivo para su diario: renombrar con la conexión abierta deja el diario con el nombre viejo, y cerrar y volver a abrir duplica la derivación de la clave, que es además lo que mide el canal de tiempo de la frase de coacción. La marca no toca ni el nombre ni el coste.

## Discrepancias con el informe

- **Menor 9, segunda parte** («`examine` repite la clasificación de `app::import`; usar el caso de uso»). No se cambia. El caso de uso del escritorio (`open_exchange`) decide qué abre cada modo sobre un almacén abierto; el verificador móvil no tiene almacén ni modo y su regla es otra: solo una entrega inicial se comprueba por sí sola. Lo que comparten, leer el sobre y verificar, ya son funciones del dominio. Queda dicho en el comentario de `examine`. La primera parte (el tipo `Segment` duplicado) sí se resuelve.
- **Menor 12.** Se unifica lo que tenía la misma forma (`vault.open_rejected` por esquema). Los rechazos que solo ocurren en un sitio y llevan evento propio se quedan donde están: meterlos en `Failure` sería una variante por evento sin nada que compartir, y cambiarlos tocaría eventos que las pruebas fijan. `error.rs` los enumera.
- **Menor 13.** Se resuelve con la marca y no con el renombrado, por lo dicho en las alternativas.

## Consecuencias

- **Contrato IPC** (doradas `actions.json` y `views.json`, `ui/src/ipc/types.ts`): `preview.output`; `file` en `commit`, `decide` y `request`; `case.requests` y `case.operations` como listas de objetos. La sección nueva `files` de los siete catálogos necesita la misma revisión de hablantes que el resto.
- **API del controlador**: `Controller::begin`, `Controller::resume`, `Step`, `Asking`, `Question`; `Dialogs::save` recibe `Option<&str>`. `WatchFlag::is_set`.
- **Registro**: evento nuevo `session.revoke_pending` (WARN, `reason`); `vault.open_rejected` admite `reason = "unfinished"`; `vault.wipe_failed` admite `step = "entry"`. Si la sesión se revoca con el diálogo de importar abierto ya no se anota `import.started`: no se importa nada.
- **Comportamiento visible**: con un diálogo abierto, bloquear, volver al inicio y el pánico responden al momento; el diálogo de guardar propone el nombre en el idioma de la interfaz y el que corresponde a la salida; una creación interrumpida se puede repetir sin pasar por el borrado de pánico.
- La decisión 0036 se corrige donde decía que los métodos repiten la guarda tras un diálogo y donde daba el almacén por cerrado antes de suspender sin condición.
- `tempfile` entra en las dependencias de desarrollo de `src-tauri`.

## Pruebas

- `desktop::tests::asking`: revocar con cada uno de los diálogos abiertos cierra el almacén y descarta el trabajo antes de la respuesta, y lo elegido después no se importa, no se escribe ni se decide; reabrir no resucita la pregunta; `lock`, `home` y `panic` con la pregunta abierta; la inactividad con el diálogo abierto; el sondeo no la retira y otra acción sí; las dos mitades comparten operación.
- `ipc::tests::asking` (adaptador real, almacén SQLCipher, sin ventana): un diálogo de pega que revoca mientras está «abierto» obtiene `RevokeLock::Locked` y ve el almacén cerrado; el vigilante aplica lo pendiente con el diálogo abierto; `lock` no espera turno y `list` sí; la revocación previa a la suspensión aguarda a la acción en curso y, si se agota el plazo, lo anota.
- `desktop::tests::output_names`: las tres clases de salida al repetir dicen su clase y proponen su nombre; sin nombre no se propone ninguno; por códigos no hay diálogo; el nombre acotado; ni se registra ni se proyecta. En la interfaz, `PreviewScreen.test.tsx` y `LanguageSelect.test.tsx`: el nombre por clase y por idioma, y los de los siete catálogos son los que el núcleo admite.
- `desktop::tests::kept_state`: lista y descarte que no se pueden leer, y ejemplo que no arranca.
- `tests::guards` (ya existente) sigue cubriendo todo el catálogo tras el autobloqueo con la tabla como única guarda.
- `lifecycle::logind::tests`: perder el flujo termina en `stream_ended`, apaga el testigo y revoca con `monitor_lost`; una vigilancia que no llega a establecerse también; `Inhibit` denegado deja la vigilancia en marcha y anota `session.sleep_delay_unavailable`. Corren contra el logind de pega, en macOS y en Linux. La prueba `watch_without_a_session_of_the_user_fails_at_the_session_step` se colgaba de forma intermitente (más de trece minutos en una ejecución de `main`). Causa: el logind de pega creaba su flujo de mensajes dentro de la tarea que lo sirve, después de arrancar la vigilancia; si la primera llamada llegaba antes, nadie la oía, zbus no tiene plazo para la respuesta y `block_on` esperaba para siempre. Se reprodujo de forma determinista retrasando 300 ms el inicio de la escucha. Ahora se escucha (`listen`) antes de lanzar la vigilancia, y además ninguna espera de esas pruebas carece de límite: la vigilancia, el saludo de la conexión, el cierre y el envío de señales corren en su hilo y la prueba falla, diciendo el paso, si no terminan en el margen. No se subió ningún plazo ni se añadió ningún reintento. El módulo se ejecutó 300 veces seguidas sin un fallo.
- `setup::tests`: `log_started` y `log_start_failed`, las funciones que usa el arranque.
- `privacy::windows::tests` (`cfg(windows)`): la lista que deja `restrict`, leída con `Get-Acl`: protegida, una sola entrada con el SID del usuario y control total, heredable en la carpeta y heredada por lo que se crea dentro. `files::tests` (`cfg(windows)`): un destino de más de 260 caracteres.
- `vault::tests::create`: lo que deja una creación interrumpida no cuenta como almacén, no se abre, se sustituye al crear de nuevo y se lo lleva el pánico. `duress::wipe::tests`: la segunda mirada fallida y las entradas ilegibles.
- **No ejecutado**: nada de `cfg(windows)` (la compilación cruzada del crate no funciona desde macOS por OpenSSL; el código de Windows tocado se comprobó de tipos aparte, y sus pruebas corren en la CI de Windows), ni el `cfg(target_os = "linux")` de `lifecycle::start`. Tampoco los diálogos nativos reales: `docs/VERIFICACION-MANUAL.md`, sección 7, recoge los pasos.
