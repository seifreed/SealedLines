# 0036 · La sesión antes que nada, la sesión propia en logind y salidas que no llegan a tener destino

Fecha: 24 de diciembre de 2026

## Contexto

La séptima auditoría de Rust (solo lectura, sin Linux) dejó cinco hallazgos y cuatro observaciones:

1. En Linux la sesión se buscaba con `GetSessionByPID`. GNOME y KDE con systemd lanzan las aplicaciones bajo `user@UID.service`, fuera de `session-N.scope`: logind contesta que ese proceso no tiene sesión, la vigilancia no se establece y el núcleo, con razón, no abre ningún almacén.
2. Tras el bloqueo por inactividad, borrar un expediente, compartirlo de nuevo y repetir una salida decían «sin expediente» en vez de «bloqueado»: consultaban el expediente antes de exigir el almacén.
3. El borrado de pánico devolvía éxito si la carpeta no se dejaba listar ni consultar.
4. Cancelar el diálogo de guardar al conceder una petición gastaba la vista y volvía al expediente. La petición no se guarda: había que reabrir el archivo o leer otra vez los códigos.
5. En Linux no se retrasaba la suspensión: la revocación podía ejecutarse al reanudar.

Observaciones: marcar una barrera o fijar el orden de las fechas devolvía a la primera página sin búsqueda; abrir el lector de códigos y «compartir de nuevo» sustituían pantalla o borrador sin decirlo; el diálogo de guardar ofrece reemplazar un archivo que la escritura rechaza; y un error de permiso al mirar si hay almacén contaba como «no hay».

## Decisión

### La sesión propia en logind

La elección de la sesión es una función sin bus (`choose_session`) sobre un puerto mínimo (`Sessions`). Prueba, en orden, y se queda con la primera que exista **y pertenezca al usuario de la conexión**:

1. la que nombra `XDG_SESSION_ID` (lanzada desde una terminal);
2. `Manager.GetSession("auto")`: la sesión de quien llama o, si su proceso no pertenece a ninguna, la gráfica de su usuario;
3. la propiedad `Display` del usuario (`Manager.GetUser` + `org.freedesktop.login1.User`), para un logind que no resuelva la anterior.

Siempre se usa la ruta real que devuelve logind, nunca el alias `session/auto`: las señales salen de la ruta real. El usuario es el que el bus atribuye a la conexión (`GetConnectionUnixUser`), el mismo con el que logind resuelve `auto`. Comprobar el dueño evita vigilar la sesión de otra persona por un entorno heredado (`su`, `sudo -E`), cuyo bloqueo no es el de quien usa la aplicación. Si ninguna vía da una sesión propia no hay vigilancia y no se abre ningún almacén: se falla cerrado, como antes.

Qué vía se usó queda en el registro como palabra fija (`session.found`, `route`), sin identificador ni ruta de sesión.

### Retraso de la suspensión

Establecida la suscripción se toma un inhibidor `delay` de `sleep`. Con `PrepareForSleep(true)` se revoca y después se suelta; con `PrepareForSleep(false)` se toma otro. Revocar no garantizaba entonces que el almacén quedara cerrado antes de soltarlo: si el controlador estaba tomado, y lo estaba mientras hubiera un diálogo nativo abierto, solo quedaba la marca. Lo corrige la [decisión 0037](0037-el-controlador-libre-mientras-la-persona-contesta.md): el candado ya no se retiene durante un diálogo, y ante una suspensión la revocación aguarda, con un plazo, a la acción en curso. Si logind lo niega, la vigilancia sigue y se anota (`session.sleep_delay_unavailable`): el aviso llega igual y se revoca también al reanudar, que era el comportamiento anterior.

La primera lectura de una propiedad de la sesión se hace antes de dar la vigilancia por establecida: es la que suscribe a `PropertiesChanged`, y sin ella un bloqueo inmediato podía llegar antes que la suscripción (lo destapó la prueba con el logind de pega).

### Guardas por tabla

`handlers/guard.rs` dice, por acción y sin comodín, qué exige antes de empezar: nada, el almacén abierto o el almacén de un modo. El despacho lo aplica antes de llamar al método. El orden de las respuestas ya no depende de cómo esté escrito cada método: tras el autobloqueo toda acción que necesita el almacén contesta «bloqueado». Esta decisión decía aquí que los métodos repetían la comprobación «solo después de un diálogo»; no era cierto, porque diecinueve la repetían al empezar. Desde la [decisión 0037](0037-el-controlador-libre-mientras-la-persona-contesta.md) la tabla es la única comprobación previa, y la sesión solo se mira otra vez al atender la respuesta a un diálogo y al obtener el almacén.

La misma tabla marca las acciones que llevan a otra parte (lista, abrir expediente, elegir archivo de intercambio, lector de códigos, repetir salida, borrar, compartir de nuevo). Con trabajo a medias de la fuente (conversación importada, tramo en revisión o borrador, que solo viven en memoria) se rechazan con un motivo nuevo, `finish_draft`. Así el trabajo a medias siempre tiene delante una de sus pantallas, con su botón de descartar, y «compartir de nuevo» no puede sustituir un borrador. La interfaz ya no ofrecía esas acciones desde esas pantallas; ahora lo garantiza el núcleo.

El lector de códigos tapa la pantalla que haya, sin retirar la vista de consentimiento: cancelarlo devuelve exactamente a lo que había, y cerrarlo no lee el almacén, así que bloquear, volver al inicio o borrar no dependen de que responda. Abrirlo sí lo lee: comprueba antes que el expediente abierto del lector admite intercambios (`require_exchange`, la regla que proyecta `can_exchange`), y si esa lectura falla no se abre y nada cambia. (Corregido tras la auditoría 13: esta frase y dos comentarios del código decían que abrirlo tampoco leía el almacén.) Solo un envío completo la sustituye, igual que un archivo elegido en el diálogo.

### Salidas que no llegan a tener destino

- Conceder exige el medio (`grant_request`); denegar es otra función (`deny_request`). Quien pregunta dónde guardar solo llama cuando tiene la respuesta, así que la vista revisada no puede consumirse en una cancelación.
- Si la persona cancela el guardado de una concesión, la misma vista sigue en pantalla con un identificador nuevo (el anterior se gastó) y **la vigencia que le quedaba** (`Consent::show_again`): reponerla no la rejuvenece, porque la vista previa del dominio que hay detrás caduca cuando caducaba.
- En la entrega inicial y al repetir una salida, cancelar sigue volviendo al borrador o al expediente (decisión 0034): ahí no se pierde nada, porque el borrador y la salida reservada siguen donde estaban. La regla común es volver al sitio más cercano donde no se pierde nada; para una petición, ese sitio es la propia vista.
- Un archivo de destino que ya existe se rechaza al volver del diálogo, antes de firmar o reservar (`destination_taken`, motivo nuevo): la escritura nunca sustituye, y antes dejaba una salida «pendiente» que nadie pidió. La escritura sigue siendo quien decide (`write_new`); esto solo lo dice antes.

### Lo que no se pudo mirar no es «no hay»

- El borrado de pánico trata como presente un nombre por el que no puede preguntar y devuelve `Wipe` si la carpeta no se dejó recorrer, aunque no encontrara nada. «No existe» es solo `NotFound` o `NotADirectory`.
- `VaultGate::exists` da por creado un almacén que no puede comprobar: ofrecer crear uno donde quizá hay otro es peor que ofrecer abrirlo y decir que no se pudo.

### Página y búsqueda

Marcar una barrera o fijar el orden de las fechas vuelve a pintar la revisión en la página y con la búsqueda que el núcleo tenía proyectadas.

## Alternativas

- **Solo `GetSession("auto")`.** Basta en systemd reciente, pero deja sin vía a un logind que no lo resuelva y no aprovecha el entorno, que es exacto cuando se lanza desde una terminal.
- **`/org/freedesktop/login1/session/auto` como ruta.** Las propiedades se leen, pero las señales salen de la ruta real y no se recibirían.
- **Obtener el usuario del sistema (`getuid`).** Exige `unsafe` o una dependencia; el bus ya lo sabe y es la identidad que usa logind.
- **Inhibidor `block`.** Impediría suspender; la aplicación solo necesita un instante para revocar.
- **`require_open()` como primera línea de los tres métodos.** Arregla el síntoma y deja el orden a la disciplina de cada método nuevo.
- **Descartar en silencio el trabajo a medias al navegar.** Es justo lo que se quería evitar.
- **Mantener la vista también al cancelar la entrega inicial.** Cambiaría lo fijado en la 0034 sin ganancia: el borrador ya conserva todo.

## Consecuencias

- Contrato IPC: dos motivos nuevos, `finish_draft` y `destination_taken`, en `Refusal`, en `ui/src/ipc/text.ts`, en los siete catálogos y en la dorada `text.json`. Las traducciones a catalán, valenciano, euskera, gallego y aranés necesitan revisión de hablantes, como el resto.
- Puerto `ExchangeFiles`: método nuevo `is_taken`. Casos de uso: `decide_request` se parte en `deny_request` y `grant_request`; `Drafting::in_progress`, `Consent::show_again` y `destination_taken` son nuevos.
- Registro: eventos nuevos `session.found` (INFO, `route`) y `session.sleep_delay_unavailable` (WARN); `file.overwrite_refused` admite `step = "choose"`; `vault.wipe_failed` admite `step = "inspect"`.
- Una carpeta de datos ilegible hace que el borrado de pánico devuelva error donde antes decía éxito.
- `zbus` lleva la característica `p2p` solo en pruebas.

## Pruebas

- `lifecycle::logind::tests`: la elección por las tres vías, entorno caducado o ajeno, ninguna sesión propia; y la vigilancia de producción (`watch_on`) contra un logind de pega por conexión directa: cada vía revoca con las señales de su ruta real, el bloqueo de otra sesión no revoca, sin sesión falla en el paso `session`, y el inhibidor se toma, se suelta tras revocar y se vuelve a tomar al reanudar. Corren en macOS y en el contenedor de Ubuntu.
- `tests::guards`: todas las acciones del catálogo tras el autobloqueo, las del otro modo, y el trabajo a medias.
- `tests::undecided`: cancelar y destino ocupado en concesión, entrega inicial, petición y repetición.
- `tests::qr::reader`, `tests::messages::forms`, `duress::tests::wipe_failures`, `gate::tests`.
- Sonda con `busctl` contra un logind real (systemd 259 como PID 1 en un contenedor de Ubuntu 26.04, sesión de clase `user` y tipo `x11` creada por PAM, proceso lanzado con `systemd-run --user`, es decir, bajo `user@UID.service`): `GetSessionByPID` falla («Caller does not belong to any known session»), que es el defecto; `GetSession("auto")` devuelve la ruta real de la sesión; `User.Display` es `(so)` con esa misma sesión; `Session.User` es `(uo)`; un identificador que no existe falla; y ese proceso no tiene `XDG_SESSION_ID` en su entorno. Con una sesión de clase `background` ni `auto` ni `Display` dan sesión: no hay vigilancia y se falla cerrado. `Inhibit` desde ese proceso fue denegado en el contenedor, que no tiene polkit: es el camino de `session.sleep_delay_unavailable`; en un escritorio, la acción `org.freedesktop.login1.inhibit-delay-sleep` la concede polkit por omisión, y eso queda por comprobar.
- No ejecutado: el binario de la aplicación contra un logind real, ni GNOME ni KDE. Los pasos están en `docs/VERIFICACION-MANUAL.md`, sección 7.1.
