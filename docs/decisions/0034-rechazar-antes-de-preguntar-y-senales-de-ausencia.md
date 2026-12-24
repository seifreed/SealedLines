# 0034 · Rechazar antes de preguntar, no destruir al cancelar y revocar solo por ausencia

Fecha: 24 de diciembre de 2026

## Contexto

La sexta auditoría de Rust reprodujo dos defectos con la misma raíz y razonó otros sobre Windows y Linux que no se habían ejecutado:

- «Exportar otra vez» se ofrecía para todas las salidas. Con la petición cancelada, ya satisfecha o con el cotejo discrepante se enseñaba la vista de consentimiento, se abría el diálogo de guardar y solo entonces fallaba.
- La etiqueta repetida de un destinatario se descubría al emitir, después del diálogo de guardar. La vista quedaba en pantalla con su tique gastado y el único botón útil, «cancelar», descartaba borrador e importación.
- En Windows la entrega escrita conservaba `FILE_ATTRIBUTE_TEMPORARY`, y enchufar el cargador revocaba la sesión y descartaba el borrador.
- En Linux, bloquear la pantalla desde GNOME o KDE no pasa por la señal `Lock` de logind.

## Decisión

### 1. Una sola regla para «exportar otra vez»

`sealedlines_app::retry::reissued` devuelve los bytes que el expediente volvería a emitir para una salida, sin firmar nada. La fuente repite lo que firmó (`SourceCase::retry_export`); el lector, solo una petición que sigue activa (`ViewerCase::retry_request`: ni cancelada, ni satisfecha, ni con cotejo discrepante). La usan los tres sitios:

- la proyección: `case.retryable` lista las salidas de `operations` que se pueden exportar otra vez, y la interfaz solo pinta el botón para ellas;
- `preview_retry`, antes de enseñar la vista de consentimiento;
- `retry_export`, antes de escribir.

Que los bytes guardados no coincidan con los que el expediente emitiría sigue siendo un fallo de integridad (`delivery.retry_mismatch`); que el expediente no los emita es su estado y no deja constancia.

### 2. Lo que se puede rechazar se rechaza antes de abrir un diálogo nativo

- `preview_initial` comprueba la etiqueta antes de firmar el recibo; `commit_initial` la repite antes de guardar, porque el almacén pudo cambiar.
- `commit`, `decide` y `request` comprueban antes del diálogo lo que ya se sabe: `check_initial` (etiqueta y confirmación de todo el tramo), `check_decision` (confirmación) y `check_request` (la misma regla que proyecta `requestable`). La regla de la confirmación es una sola, `SourcePreview::check_consent`, que también aplica `SourceCase::approve`.
- Los diálogos de elegir (`import`, `choose_exchange`) ya exigían antes el modo y el cotejo. Lo que depende del contenido del archivo no puede saberse antes.

### 3. Ni cancelar ni un rechazo destruyen trabajo

- Acción nueva `cancel_preview`: deja la vista de consentimiento sin decidir y vuelve a aquello de lo que salió. De la vista de una entrega inicial, al borrador, que sigue en memoria; de cualquier otra, al expediente abierto, o a la lista si no hay ninguno. La pantalla de revisión la usa en lugar de `discard`, que queda para descartar el borrador y la importación desde sus propias pantallas, donde el botón lo dice.
- Una decisión que gastó su vista y no salió adelante (un rechazo que solo puede saberse tras firmar, como una entrega que no cabe en códigos, o una vista caducada mientras el diálogo estaba abierto) vuelve al mismo sitio con el motivo del rechazo. La vista gastada no se queda en pantalla. Una vista que sigue vigente, porque el rechazo llegó antes de canjearla, se queda.
- Cancelar el diálogo de guardar devuelve al expediente y no a la lista.

### 4. La sesión se revoca por ausencia, no por cualquier aviso

Revocar cierra el almacén y descarta la importación y el borrador. La decisión 0008 revocaba «ante cualquier cambio notificado de energía/sesión»; esta la acota a lo que dice que la persona deja el equipo o que otra puede tenerlo delante.

- macOS y Windows (`revoking_reason`): bloqueo, sesión que deja de ser la activa, cierre de sesión, suspensión (por su aviso inmediato) y pantallas apagadas. Reanudar, desbloquear, volver a ser la sesión activa, enchufar el cargador y el ahorro de energía no revocan. Un aviso que esta versión no conoce revoca.
- Linux (`revoking_signal`): `PrepareForSleep`, `Lock`, `Active=false` y `LockedHint=true`. GNOME y KDE bloquean por su cuenta y anotan `LockedHint` en la sesión de logind.

Las dos funciones no dependen del sistema y tienen pruebas. Los motivos nuevos del registro son `session_end` y `display_off`; `power_monitor` queda para el aviso desconocido.

### 5. Controlador envenenado y cámara

Un controlador cuyo candado envenenó un fallo anterior cuenta como bloqueado: la acción rechazada también retira la cámara y el vigilante cierra lo que tuviera abierto. El permiso de cámara se publica antes de mirar si hay una revocación pendiente, de modo que ningún orden entre una revocación y el final de una acción deja la cámara concedida con la sesión revocada.

### 6. Archivos de intercambio

- Windows: al temporario se le quita `FILE_ATTRIBUTE_TEMPORARY` antes de moverlo. Si no se puede, no se publica.
- Windows: leer abre primero el nombre sin resolverlo (`FILE_FLAG_OPEN_REPARSE_POINT`) y rechaza un enlace simbólico o un punto de unión; después abre de la forma corriente y exige que las dos aperturas sean del mismo archivo (volumen e índice). Se lee con la apertura corriente para no entregar el marcador en lugar del contenido de un archivo en la nube o comprimido.
- Volúmenes sin renombrado exclusivo ni enlaces duros (FUSE, exFAT o FAT en Linux): la biblioteca devuelve `PermissionDenied`, y también ahí el archivo se crea en su sitio de forma exclusiva, como en la decisión 0033.

### 7. Coacción y restos de borrado

Bajo la frase de coacción, unos restos ya sobrescritos (`VAULT_WIPE_RESIDUE`) dejan de cortar el flujo. La decisión 0014 presenta cualquier fallo de la destrucción como una frase que no abre, y eso no cambia para lo que deja contenido: material que aún puede abrirse (`VAULT_WIPE`) o un almacén que no se pudo tocar. Con solo restos, el contenido está destruido, que es lo que la frase prometía; negar el almacén vacío no protege nada más y cambia lo que ve quien coacciona, de un desbloqueo corriente a un rechazo que invita a insistir. Si los restos ocupan el sitio del almacén nuevo, crearlo falla y consta igualmente como una frase que no abre. En los dos casos el registro es el de un desbloqueo corriente o el de una frase que no abre; los restos en disco son los mismos que antes y siguen en los límites de la 0014.

### 8. El ejemplo ficticio en el idioma de la interfaz

La acción `demo` lleva la conversación sintética y sus dos etiquetas, que salen del catálogo del idioma activo. La aplicación pone el guion (quién habla, qué se entrega y qué se pide) y no escribe ninguna frase. Con otro número de mensajes que el del guion se rechaza como un borrador que no vale.

### 9. El registro dice si está incompleto

Al cerrarse, el registro anota `log.incomplete` con las escrituras rechazadas, los eventos descartados por ráfaga y las líneas que el archivo no recibió, solo si alguna cuenta no es cero.

## Alternativas descartadas

- _Comprobar «exportar otra vez» solo en la interfaz._ Duplica una regla del núcleo y no evita la acción enviada a mano.
- _Dar a `discard` un significado según la pantalla._ Evita una acción nueva, pero un mismo nombre descartaría el borrador o lo conservaría según el estado.
- _No gastar la vista cuando la decisión falla._ Una vista vale una vez (decisión 0003); lo que se evita es que quede en pantalla.
- _En Windows, leer con la apertura que no resuelve el nombre._ Para un archivo que el sistema guarda de otro modo entregaría el marcador y no el contenido.
- _Seguir revocando por cualquier aviso y corregir solo el comentario._ Mantiene la pérdida del borrador al enchufar el cargador.
- _Extraer `mode`/`index` de `OpenStore` y `AnyStore` a un rasgo común (opcional 12) y pasar el puerto de códigos a la sesión del móvil (opcional 13)._ No se hicieron: son tres funciones de una línea sobre dos formas de propiedad distintas, y la sesión del móvil no tiene un segundo adaptador que justifique el parámetro.

## Consecuencias

- Contrato IPC, aditivo: `case.retryable`, acción `cancel_preview`; la acción `demo` pasa a llevar `label`, `other_label` y `texts`. Doradas en `crates/desktop/tests/golden/`.
- `app::initial::preview_initial` recibe los puertos de la fuente; `SourceCase::retry_export` presta los bytes en lugar de copiarlos.
- Sin variantes nuevas de `Error`, `VaultError` ni `Refusal`: el contrato de Android no cambia. Sin cambios de formato ni de persistencia.
- Registro: motivos `session_end` y `display_off` en `session.revoked`; evento `log.incomplete`.

## Pruebas

- `crates/desktop/src/tests/before_dialogs.rs`: las cinco primeras fallaban antes del cambio (commit `25b34537`). Usan diálogos que hacen fallar la prueba si llegan a abrirse.
- `crates/app/src/tests/initial.rs`, `session/duress.rs`; `crates/store/src/files/tests.rs`; `src-tauri/src/lifecycle/tests.rs`, `ipc/tests/open_store.rs`; `crates/diagnostics/tests/sealedlines_burst.rs`.
- Windows: el código `cfg(windows)` de `files.rs` y sus dos pruebas se compilaron con Clippy para `x86_64-pc-windows-msvc` y `x86_64-pc-windows-gnu` en una copia aislada, y las pruebas pasaron bajo Wine. Wine no conserva `FILE_ATTRIBUTE_TEMPORARY`, así que la prueba del atributo solo distingue el defecto en Windows real: queda para la CI de Windows.
- Linux: `sh scripts/linux-container.sh` (Ubuntu 26.04). La regla de `LockedHint` está probada; que GNOME y KDE la cambien al bloquear no se ha comprobado en un escritorio real.
