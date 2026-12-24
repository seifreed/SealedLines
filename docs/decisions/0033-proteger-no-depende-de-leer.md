# 0033 · Proteger no depende de leer: bloqueo, borrado y exportación ante un sistema que falla

Fecha: 24 de diciembre de 2026

## Contexto

La quinta auditoría de Rust no encontró incumplimientos de la regla de dependencias, pero reprodujo cuatro defectos de comportamiento con la misma raíz: una acción que protege a la persona, o una salida que ya está reservada, dependía de un paso previo que puede fallar.

- Con el lector de códigos abierto, bloquear, volver al inicio y el borrado de pánico volvían a leer el almacén antes de ejecutarse. Si la lectura fallaba, no se ejecutaban.
- Un archivo de bloqueo que no fuera regular impedía el borrado y respondía «no se puede abrir».
- Exportar a un volumen exFAT desde macOS fallaba siempre, porque ese volumen no sabe renombrar sin sustituir.
- Indicar el orden de las fechas dejaba la conversación cambiada aunque la respuesta se rechazara, y una fecha con un campo a cero pasaba la lectura.

## Decisión

### 1. Cerrar el lector de códigos no lee nada

El lector guarda, junto a la lectura en curso, la pantalla que tapa (`Reader { scan, behind }`). Cerrarlo la repone. Mientras está abierto ninguna acción cambia el almacén (todas lo cierran antes de ejecutarse), así que esa pantalla sigue siendo la vigente.

La única lectura del lector ocurre **al abrirlo**, y solo si la pantalla no es ya el expediente abierto o la lista: ahí un fallo impide abrir el lector y nada más. `close_reader_before` deja de devolver un error, de modo que el despacho no tiene ningún paso falible antes de la acción.

Cambio visible: cancelar el lector vuelve a la misma página de la lista en la que estaba, no a la primera.

### 2. Lo que protege se ejecuta aunque lo anterior fallara

- **Revocar es idempotente y no toca lo que no protege.** `Controller::lock`, que llaman la inactividad, la suspensión, la pérdida de vigilancia y el cierre de la ventana, no hace nada sin almacén abierto: el aviso del cierre anterior sigue en pantalla y el ejemplo ficticio, que no usa ningún almacén, no se destruye cada segundo cuando falta el monitor de energía. Las acciones de la persona que cierran lo abierto usan `start_over`, que sustituye el aviso como cualquier acción.
- **Una revocación pendiente no espera a la siguiente acción.** Si llega con el candado del controlador ocupado, el vigilante la aplica en su siguiente vuelta (`settle_when_free`).
- **Un controlador envenenado deja bloquear y borrar.** Ante un candado envenenado por un fallo anterior, `src-tauri` cierra el almacén que quedara abierto y deja pasar solo `Action::is_protective` (bloquear, inicio y pánico). El resto se sigue rechazando: el estado de una acción que falló a medias no se da por bueno.

### 3. El borrado solo se detiene si otra sesión tiene abierto el almacén

`destroy_store` (ahora en `store::duress::wipe`) trata el bloqueo de sesión así: si otra sesión lo retiene, no toca nada (`Locked`); con cualquier otro estorbo (una carpeta o un enlace en su sitio, un archivo que no se abre, un bloqueo que el sistema de archivos no admite) anota `vault.wipe_failed` con `step = "lock"` y destruye igual. Dejar intacto el almacén es peor que destruirlo sin exclusión.

Además:

- Una carpeta que ocupe uno de los nombres del almacén se retira si está vacía. Si tiene contenido, es ajeno y no se toca: el borrado lo dice como restos (`WipeResidue`).
- Si la carpeta de datos no se deja listar, se destruyen los archivos que se conocen por nombre y el resultado es `Wipe`, porque puede quedar algún temporal sin ver. Una entrada ilegible no detiene el recorrido.
- El caso de uso devuelve el fallo más grave con un orden explícito y sin depender del orden de los modos: material que aún se abre (`Wipe`), almacén que no se pudo tocar (`Locked` y los demás), restos sobrescritos (`WipeResidue`).

### 4. Exportar a un volumen sin renombrado exclusivo

`DiskFiles::write_new` sigue escribiendo un temporal y renombrándolo sin sustituir, que es atómico. Solo si el volumen responde que no admite ese renombrado (`Unsupported`), el archivo se crea en su sitio con `create_new`, se escribe, se sincroniza y, si algo falla, se retira.

Lo que se conserva: nunca se sustituye un archivo existente ni se sigue un enlace. Lo que se pierde en esos volúmenes: la atomicidad. Un corte a media escritura puede dejar un archivo incompleto, que la verificación rechaza; la salida sigue reservada en el almacén y se exporta otra vez con otro nombre.

Comprobado sobre una imagen exFAT real en macOS (`exchange_file_is_written_once_on_a_real_volume_without_exclusive_rename`, ignorada por defecto porque necesita el volumen). FAT32 y carpetas de red no se han probado.

### 5. Fechas: validar antes de asignar

- La lectura rechaza una cabecera con día, mes o año a cero.
- `check_calendar` valida todas las fechas antes de anotar ningún aviso.
- `set_date_order` valida antes de cambiar el orden, la revisión o el tramo.

### 6. Un ajuste de hora no bloquea la sesión

`policy::CLOCK_SLACK` (5 s) es el retroceso de la hora de pared que se tolera. Un ajuste de NTP solo salta hacia atrás cuando el desfase pasa de décimas de segundo y rara vez de unos segundos; más que eso ya no es un ajuste.

La tolerancia no reinicia la cuenta de inactividad: retrasa el bloqueo, como mucho, el propio margen. Tampoco da a nadie una capacidad nueva: quien puede atrasar el reloj ya podía detenerlo, y la inactividad se mide en hora de pared precisamente para contar el tiempo en suspensión.

La vista de consentimiento sigue siendo estricta: un reloj que retrocede la caduca. Ahí el coste de un falso positivo es revisar otra vez, no perder la sesión.

### 7. Estados que no existen, fuera de los tipos

- **Vista de consentimiento.** `Consent::redeem_early` canjea la vista **antes** de preguntar dónde guardar y entrega lo pendiente con su `Validity`, que se confirma cuando la persona contesta. Cada decisión clasifica lo pendiente una sola vez (`Emission` solo admite entrega inicial o salida repetida), y desaparecen `Consent::check`, `ticket_purpose` y las ramas que repetían la clasificación tras el diálogo. `redeem` hace `take` primero.
- **Ejemplo ficticio.** La petición vive dentro de la etapa (`Progress::Requested`) y las entregas son «la inicial más las ampliaciones». Desaparecen `DemoError::NoRequest` y `NoDelivery`, el código `DEMO_INTERNAL` y las claves `demo_no_request` y `demo_no_delivery` del contrato IPC y de los siete catálogos.
- **Clave del borrador ausente.** `Refusal::NoDraft` se serializa como `no_draft`; antes viajaba como `no_range`.

### 8. Menores

- Cancelar el diálogo de guardar la entrega inicial devuelve al borrador, que sigue en memoria. Las demás cancelaciones siguen volviendo a la lista.
- `Record::barred` sustituye a `manual_barrier`: también lo fijan los avisos de iOS y el contenido no textual de Telegram.
- Las claves repetidas de un mensaje de Telegram se buscan en un `HashSet`. Con una lista, un mensaje de 200 000 claves tardaba 155 s en la prueba; ahora, menos de un segundo.
- `TokenUserBuffer` envuelve el búfer de `TOKEN_USER` en Windows; solo lo construye quien lo leyó y `sid_text` no acepta otra cosa. La lectura comprueba además que en el búfer cabe la estructura.
- La clave que nadie conoce del registro de guarda son 32 bytes de `getrandom`, sin pasar por UUID. `sealedlines-store` ya solo usa `uuid` en pruebas.
- `attempt` y `screen` salen de `SAFE_FIELDS`: nadie los emitía.
- `stored_text` y el cálculo de posiciones reveladas tienen una sola definición.

## Alternativas descartadas

- **Reponer la pantalla leyendo, pero ignorar el fallo.** Es lo que proponía la auditoría. Deja una pantalla de lector sin lector cuando la lectura falla, y la cámara concedida. Guardar la pantalla tapada elimina la lectura.
- **Destruir siempre, también con el almacén abierto en otra sesión.** Rompería la otra sesión sin que nadie lo haya pedido en ella. Se mantiene `Locked`.
- **Escribir siempre en su sitio.** Se perdería la atomicidad donde sí la hay.
- **Tolerar el retroceso del reloj también en la vista de consentimiento.** No compensa: el dominio ya limita la vista previa con el reloj monótono.

## Lo que no se cambia y por qué

- **`ports.rs` en tres archivos y `mode`/`index` repetidos en `OpenStore` y `AnyStore`.** El archivo cabe en el límite y partirlo solo mueve líneas mientras otras ramas tocan sus imports.
- **`has_next` desde el puerto.** La segunda consulta es una lectura acotada; cambiar el puerto toca tres adaptadores.
- **Identificadores de correlación y de vista fuera del puerto de azar.** No son material del dominio. Pasarlos por `Entropy` añadiría un fallo posible antes de despachar cualquier acción, justo lo que esta decisión retira.
- **`WatchFlag` en la presentación.** Es parte del contrato con quien arranca la ventana, y la prueba dorada lo fija junto al resto.
- **El pánico capturado de `rqrr` que también anota el gancho.** Silenciarlo exige que el adaptador de códigos conozca el crate de diagnóstico. Queda pendiente.

## Consecuencias

- Cambia el contrato IPC en tres claves de `Refusal` (dos menos, una renombrada). Doradas, tipos de la interfaz y catálogos cambian a la vez. Android no usa esas claves.
- El formato de los archivos, `examples/`, `schemas/` y la persistencia no cambian.
- Sin verificar en este equipo: todo lo `cfg(windows)` (`privacy/windows.rs`, la variante `LockRefusal::Unrestricted`) y lo `cfg(target_os = "linux")`. Solo la CI los compila.

## Pruebas

- `desktop`: `tests/qr/broken_store.rs` (almacén que deja de leer con el lector abierto), `notice_of_an_external_lock_survives_a_repeated_lock`, `external_lock_with_nothing_open_keeps_the_demo`, `port_ticket_that_expires_while_the_save_dialog_is_open_saves_nothing`, `port_cancelled_save_of_the_initial_delivery_returns_to_the_draft`.
- `src-tauri`: `ipc/tests/open_store.rs` (revocación pendiente y controlador envenenado, sobre un almacén real).
- `store`: `duress/tests/wipe_lock.rs`, `files/tests.rs`.
- `app`: `panic_wipe_reports_the_gravest_failure_whatever_the_order`, las tres de `clock_adjusted_*` y las de `ticket_redeemed_early_*`.
- `protocol`: `imp05_date_with_a_zero_field_is_rejected_when_read`, `imp21_answer_that_gives_an_impossible_date_changes_nothing`, `imp24_telegram_message_with_very_many_keys_is_read_as_a_barrier`.
