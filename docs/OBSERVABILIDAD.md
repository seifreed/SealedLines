# Registro y diagnóstico

SealedLines es una herramienta de privacidad sin red. Su registro sirve para diagnosticar fallos en el propio equipo, no para vigilar el uso: **no hay telemetría, no se envía nada y, por defecto, no se escribe nada en disco**. Un registro nunca contiene mensajes, alias, etiquetas, rutas, frases de acceso, claves ni identificadores de expedientes.

Motivos y alternativas: [decisión 0012](decisions/0012-registro-y-diagnostico.md).

## Arquitectura

```text
ui (React)            report_ui_error(tipo fijo)  ─┐
src-tauri (adaptador) eventos de proceso, sesión e IPC ─┤
crates/{protocol,app,store,desktop}  eventos del núcleo (fachada tracing) ─┤
                                                        ▼
crates/diagnostics    capa única: normaliza, correlaciona, redacta, limita
                                                        ▼
                      stderr (siempre)   archivo diario JSONL (solo si se pide)
```

- **Instrumentación y destino están separados.** El núcleo y el adaptador solo dependen de la fachada [`tracing`](https://docs.rs/tracing); no saben dónde se escribe. `sealedlines-diagnostics` es el único crate que conoce formatos y destinos, y no depende del núcleo.
- **Bibliotecas**: `tracing` 0.1.45, `tracing-subscriber` 0.3.24 (registro de spans), `tracing-appender` 0.2.6 (archivo rotado y escritura en segundo plano) y `time` 0.3.55 (marca UTC). No hay framework propio: la capa `DiagnosticsLayer` es una `Layer` estándar de `tracing-subscriber`.
- **Ampliar destinos**: un destino es un `Sink` (formato + función de escritura). Añadir journald, syslog u otro consiste en construir otro `Sink` en `init`; la instrumentación no cambia.
- **Verify** (`verify/`) es un comando independiente de Node y no usa este sistema: su contrato es la salida exacta por stdout/stderr y un código de error estable. Ver [verify/README.md](../verify/README.md).
- **Verify Android e iOS** usan el registro local del sistema solo para fallos de lectura, cámara y llamadas al núcleo. Android escribe eventos de una enumeración cerrada en Logcat; iOS usa `OSLog` mediante `SystemDiagnostics`, que solo acepta `DiagnosticEvent`. Ningún adaptador acepta cadenas, rutas, identificadores, excepciones ni contenido. El permiso de cámara denegado no se registra: es una elección de la persona. No hay archivo ni retención propios: Android/Logcat y iOS/OSLog aplican su política de conservación y visibilidad. Consultas locales:
  - Android: `adb logcat -s SealedLinesVerify`
  - iOS: `xcrun simctl spawn <udid> log show --style compact --last 10m --predicate 'subsystem == "org.sealedlines.verify" && category == "diagnostics"'`
  - La interfaz mantiene sus estados y códigos localizados; Verify CLI conserva su contrato exacto de stdout, stderr y código de salida. No hay métricas, tracing distribuido ni transmisión remota.

## Configuración

Variables de entorno, leídas al arrancar. Un valor no válido se ignora, se usa el predeterminado y se anota `config.invalid` con el nombre de la variable.

| Variable                 | Valores                                          | Predeterminado                                            |
| ------------------------ | ------------------------------------------------ | --------------------------------------------------------- |
| `SEALEDLINES_LOG_LEVEL`  | `off`, `error`, `warn`, `info`, `debug`, `trace` | `info` en la aplicación instalada, `debug` al desarrollar |
| `SEALEDLINES_LOG_FORMAT` | `json`, `text`                                   | `json` instalada, `text` al desarrollar                   |
| `SEALEDLINES_LOG_DIR`    | ruta absoluta de un directorio                   | sin definir: **no se escribe en disco**                   |
| `SEALEDLINES_LOG_FILES`  | 1 a 30 archivos diarios que se conservan         | 7                                                         |

«Al desarrollar» significa una compilación de depuración (`npm run tauri -- dev`); los paquetes usan los valores de «instalada». El campo `environment` de cada evento vale `development` o `production` según esa misma distinción.

Ejemplo, para diagnosticar un problema guardando una semana de registro:

```sh
SEALEDLINES_LOG_DIR="$HOME/sealedlines-registro" SEALEDLINES_LOG_LEVEL=debug ./SealedLines
```

## Destinos, rotación y retención

- **stderr**: siempre activo. En Windows la aplicación instalada no tiene consola, así que allí solo resulta útil el archivo.
- **Archivo**: solo si se define `SEALEDLINES_LOG_DIR`. Un archivo por día (`sealedlines.AAAA-MM-DD.jsonl`), un objeto JSON por línea. Se conservan los `SEALEDLINES_LOG_FILES` más recientes y se borran los anteriores. Cada archivo admite 64 MiB como mucho (ver «Rendimiento y resiliencia»). Si la aplicación crea el directorio, lo hace con permisos solo para el propietario (`0700` en macOS y Linux); a uno que ya existía no le cambia los permisos.
- **Si el archivo no puede abrirse**, la aplicación arranca igual, sigue con stderr y anota `log.file_unavailable`.
- No se usa el registro del sistema operativo (journald, registro unificado de macOS, Visor de eventos): quedaría fuera del control de la persona y con otra retención.

Por qué el archivo es opcional: una línea como «se creó una entrega a las 10:32» no contiene el mensaje, pero ya es un metadato delicado en el equipo de una fuente. Quien lo active debe saber que el directorio no está cifrado y borrarlo cuando termine.

## Qué contiene cada evento

Campos presentes siempre:

| Campo         | Contenido                                                           |
| ------------- | ------------------------------------------------------------------- |
| `timestamp`   | Instante UTC en RFC 3339                                            |
| `level`       | `TRACE`, `DEBUG`, `INFO`, `WARN` o `ERROR`                          |
| `service`     | `sealedlines`                                                       |
| `environment` | `development` o `production`                                        |
| `component`   | Módulo que emite: `desktop`, `vault`, `app`, `viewer`, `lifecycle`… Los eventos del propio registro (`log.*`, `config.invalid`, `process.panic`) salen con `diagnostics`. Un evento lo emite quien toma la decisión: las negativas por falta de confirmación (`case.delete_refused`, `vault.wipe_refused`) y la apertura solicitada (`vault.unlock_requested`) salen de `app`. |
| `event_name`  | Nombre estable `área.acción`, por ejemplo `vault.open`              |
| `message`     | Frase fija en castellano; nunca lleva datos interpolados            |

Campos según el evento: `operation`, `correlation_id`, `outcome`, `duration_ms`, `error_code`, `error_type`, `mode`, `kind`, `reason`, `step`, `result`, `bytes`, `count`, `entries`, `positions` (siempre una **cantidad**), `rows`, `revision`, `schema_from`, `schema_to`, `version`, `platform` y pocos más. La lista completa y cerrada es `SAFE_FIELDS` en `crates/diagnostics/src/sanitize.rs`.

No hay `trace_id`, `span_id` ni `request_id`: la aplicación es un único proceso sin red ni servicios, y no se inventan identificadores de trazas distribuidas. La correlación local se describe más abajo.

## Niveles

| Nivel   | Criterio                                                                                     | Ejemplos                                                                                 |
| ------- | -------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------- |
| `ERROR` | Defecto o problema de integridad de datos propios; fallo no controlado                       | `vault.integrity_failure`, `case.restore_failed`, `process.panic`, `outbox.conflict`     |
| `WARN`  | Situación anómala ya gestionada: entrada rechazada, verificación fallida de un archivo ajeno | `vault.key_rejected`, `signature.rejected`, `file.overwrite_refused`, `delivery.pending` |
| `INFO`  | Transición que interesa en producción                                                        | `app.started`, `vault.open`, `consent.decided`, `operation.completed`                    |
| `DEBUG` | Detalle técnico de un paso que salió bien                                                    | `vault.save`, `delivery.signed`, `signature.verified`                                    |
| `TRACE` | Rutas muy frecuentes                                                                         | sondeo `status`, `document.read`, cambios de foco de la ventana                          |

No existe nivel `FATAL`: `tracing` no lo define. Los fallos que comprometen el proceso se anotan en `ERROR` con un nombre propio (`process.panic`, `app.start_failed`).

En `INFO`, el sondeo de la interfaz (una vez por segundo) y el vigilante de sesión no emiten ninguna línea. Emitir, comprobar y aceptar una entrega de 256 posiciones deja una sola línea `INFO` propia del núcleo.

## Correlación

Cada acción de la persona entra en el núcleo por `Controller::dispatch`, que abre una **operación** con:

- `operation`: nombre de la acción (`unlock`, `commit`, `decide`, `choose_exchange`…).
- `correlation_id`: 32 caracteres hexadecimales aleatorios, generados para esa acción. No derivan de ningún dato y no se guardan.

Todos los eventos emitidos durante la acción, en cualquier módulo, heredan ambos campos. Al terminar se emite un único `operation.completed` con `outcome` (`ok` o `error`), `duration_ms` y, si falló, `error_code`.

Ejemplo real (prueba `diag_consent_decision_receipt_mismatch_and_ticket_rejection`), una fuente que autoriza una petición, filtrado a `INFO`:

```json
{"bytes":1238,"component":"app","correlation_id":"88bdafeb542543c0823b29a4b48f3a57","environment":"development","event_name":"delivery.written","level":"INFO","message":"Archivo de intercambio escrito","operation":"decide","service":"sealedlines","timestamp":"2026-12-23T09:39:20.668032Z"}
{"approve":true,"component":"desktop","correlation_id":"88bdafeb542543c0823b29a4b48f3a57","environment":"development","event_name":"consent.decided","level":"INFO","message":"Decisión de la fuente sobre la petición registrada","operation":"decide","service":"sealedlines","timestamp":"2026-12-23T09:39:20.668097Z"}
{"component":"desktop","correlation_id":"88bdafeb542543c0823b29a4b48f3a57","duration_ms":106,"environment":"development","event_name":"operation.completed","level":"INFO","message":"Operación terminada","operation":"decide","outcome":"ok","service":"sealedlines","timestamp":"2026-12-23T09:39:20.714873Z"}
```

Los eventos del adaptador (arranque, sesión, ventana) no pertenecen a ninguna acción y no llevan `correlation_id`.

## Datos sensibles

La protección no depende de que quien programa se acuerde. La capa aplica tres reglas a **todo** evento:

1. **Lista cerrada de campos.** Un campo que no esté en `SAFE_FIELDS` sale como `[redacted]`. Añadir un campo a esa lista es una decisión de privacidad que se revisa.
2. **Los textos solo pasan si son identificadores.** Un valor de texto debe tener como máximo 40 caracteres de `A-Z a-z 0-9 _ . : -`; cualquier otro (una ruta, una frase, el texto de un error de una biblioteca) sale como `[redacted]`. También se redacta lo que tenga forma de UUID o de 32 dígitos hexadecimales, salvo en `correlation_id`. Números y booleanos pasan.
3. **Una línea es una línea.** El mensaje se recorta a 200 caracteres y se sustituyen los caracteres de control, de reordenación bidireccional y los separadores de línea Unicode. No se puede inyectar una línea falsa ni una secuencia de terminal.
4. **Solo eventos propios.** Se descartan los eventos de bibliotecas de terceros que también usan `tracing` (por ejemplo, la de D-Bus en Linux): sus mensajes pueden llevar rutas o identificadores de usuario y no siguen estas reglas.

Además, por convención comprobada con pruebas:

- **Errores**: se registra un código estable propio (`VAULT_OPEN`, `PROTO_SIGNATURE`, `IMP_HEADER`, `APP_INPUT`, `UI_TICKET`…), el tipo de error de E/S (`PermissionDenied`, `AlreadyExists`) o el código de SQLite (`DiskFull`, `NotADatabase`). Nunca el texto de un error de `rusqlite`, `serde_json`, `jsonwebtoken` o del sistema: puede citar rutas o contenido.
- **Identificadores**: no se registra el identificador del recibo, de la petición, del expediente ni del tique de consentimiento, ni siquiera truncados.
- **Posiciones**: se registran cantidades, no qué posiciones.
- **Fallos no controlados**: `process.panic` anota el archivo y la línea del código, no el mensaje del fallo. El hook estándar no se invoca porque imprimiría el payload sin redactar. Si el pánico ocurre dentro de una operación, `operation.completed` registra `outcome=error` al cerrar su span.
- **Lo que se dice a la persona**: el núcleo lo envía a la interfaz como una clave con datos (`Notice`, `Refusal`; [decisión 0026](decisions/0026-mensajes-por-clave.md)) y la interfaz lo redacta. Ni la clave ni el texto se registran: al registro solo llega `error_code`, que no ha cambiado.
- **Interfaz**: `report_ui_error` solo admite uno de cuatro valores (`render`, `unhandled_error`, `unhandled_rejection`, `ipc_rejected`). La ventana, que es donde están los mensajes, no puede escribir texto libre en el registro. El handler global devuelve `true` para cancelar la salida de consola del error y llama a `preventDefault()` para los rechazos; el navegador no imprime los mensajes ni sus trazas.
- Ningún tipo con secretos implementa `Debug`, y no se usa `#[tracing::instrument]`, que registraría los argumentos.

Con el archivo activado, el registro conserva el historial anterior a un borrado de pánico o a una coacción (por ejemplo, entregas creadas) y su carpeta no se borra: quien cuente con esas funciones no debería activarlo.

Las pruebas `log_never_leaks_paths_phrases_text_labels_or_identifiers`, `log_full_flow_leaks_no_content_identifiers_or_signed_material` y `diag_full_flow_one_operation_per_action_and_no_private_data` recorren el flujo completo con valores centinela y comprueban que ninguno aparece, que no hay ningún `[redacted]` (señal de un campo mal usado) y que todo evento tiene `event_name`.

## Rendimiento y resiliencia

- **Sin bloqueo**: el archivo se escribe desde un hilo aparte con un búfer de 4096 líneas. Si se llena, las líneas se descartan en vez de detener la aplicación.
- **Límite de ráfaga**: cada punto de emisión admite 20 eventos en cualquier intervalo de un segundo, empiece cuando empiece (ventana deslizante), sea cual sea su nivel. El cierre de una operación (`operation.completed`) es un evento más de su punto de emisión y pasa por el mismo límite. El exceso se descarta, se cuenta y se anota `log.suppressed` con la cantidad cuando la ráfaga de ese punto ha pasado: lo recoge el siguiente evento de cualquier punto, como mucho una vez por segundo, o el cierre del registro. Es un límite por punto, no una cota del volumen total: con unos 160 puntos de emisión, lo que acota el archivo es su tamaño máximo (abajo).
- **Fallo del destino**: nunca interrumpe una operación. Cada instancia del registro cuenta lo que pierde. El guardián que devuelve `sealedlines_diagnostics::init` expone esa cuenta con `health()`: escrituras y vaciados rechazados por el destino, eventos descartados por ráfaga, líneas perdidas cuando se llena el búfer y líneas que no entraron en el archivo del día al alcanzar su tamaño máximo. No hay contadores globales al proceso. `log.incomplete` informa las pérdidas observadas al cerrarse; el texto del error del sistema se descarta.
- **Cierre**: al salir se vacía el búfer pendiente.
- **Coste medido** (`cargo run --release -p sealedlines-diagnostics --example log_cost`, Apple M5 Max): un evento descartado por nivel no tiene coste apreciable; un evento escrito en JSON cuesta unos 0,7 µs; una operación completa con su cierre, unos 1,7 µs. No corresponde al equipo mínimo de referencia.
- **Tamaño máximo del archivo**: el archivo de un día admite 64 MiB. La línea que lo haría pasar de ahí no se escribe, ni entera ni a medias, y se cuenta (`capped_lines`); stderr la sigue recibiendo. Al cambiar el día (UTC) el archivo es otro y vuelve a admitir su tope entero. El tope es del archivo, no de cada arranque: lo que el archivo de hoy ya tuviera cuenta. Con unos 300 bytes por evento caben unos doscientos mil al día, muy por encima de lo que una persona provoca usando la aplicación, y con la retención máxima de 30 archivos el registro entero no pasa de 2 GiB. No es configurable por variable de entorno. Es una defensa: ningún proceso del proyecto debe poder crear archivos gigantes, y sin tope la única cota era la suma de los límites de ráfaga de todos los puntos de emisión, del orden de 100 GB al día.
- No hay muestreo.

## Métricas y trazas distribuidas

No se implementan y no hacen falta: es una aplicación de escritorio de un solo proceso, sin red, sin servicios y sin nadie que recoja series temporales. Exportar métricas exigiría un destino que el producto prohíbe. Las necesidades reales quedan cubiertas por `duration_ms` en cada operación y en los pasos costosos (abrir el almacén, migrar, emitir, verificar) y por la cuenta de lo perdido que da el guardián del registro (`health()`). OpenTelemetry y W3C Trace Context no aportan valor sin un segundo proceso al que propagar el contexto.

## Catálogo de eventos

| Área                        | Eventos                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| --------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Proceso                     | `app.started`, `app.exiting`, `app.start_failed`, `process.panic`                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| Registro                    | `log.initialized`, `log.file_unavailable`, `log.suppressed`, `log.incomplete`, `config.invalid`                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| Operación                   | `operation.completed`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| Sesión                      | `session.select_mode`, `session.auto_lock`, `session.revoked`, `session.revoke_after_poison`, `session.guard_denied`, `session.monitor_ready`, `session.found`, `session.sleep_delay_unavailable`, `session.monitor_lost`, `session.monitor_failed`, `session.monitor_unavailable`, `session.power_event_acknowledged`                                                                                                                                                                                                                                                                           |
| IPC e interfaz              | `ipc.unauthorized_window`, `ipc.controller_poisoned`, `ipc.task_failed`, `ipc.emit_failed`, `ui.error`, `window.focus_changed`                                                                                                                                                                                                                                                                                                                                                                                                               |
| Almacén                     | `vault.create`, `vault.create_rejected`, `vault.create_rollback_failed`, `vault.open`, `vault.open_rejected`, `vault.key_rejected`, `vault.close`, `vault.lock`, `vault.unlock_requested`, `vault.migrate`, `vault.migrate_failed`, `vault.engine`, `vault.parent_insecure`, `vault.lock_contention`, `vault.mode_mismatch`, `vault.save`, `vault.stale_write`, `vault.write_failed`, `vault.read_failed`, `vault.encode_failed`, `vault.integrity_failure`, `vault.wiped`, `vault.wipe_failed`, `vault.wipe_refused`, `privacy.directory_failed`, `privacy.restrict_failed` |
| Expedientes                 | `case.load`, `case.list`, `case.not_found`, `case.delete`, `case.delete_refused`, `case.restored`, `case.restore_failed`, `case.snapshot`                                                                                                                                                                                                                                                                                                                                                                                    |
| Salidas pendientes          | `outbox.reserve`, `outbox.read`, `outbox.not_found`, `outbox.mark_written`, `outbox.mark_failed`, `outbox.conflict`, `outbox.list`                                                                                                                                                                                                                                                                                                                                                                                                           |
| Archivos                    | `file.read`, `file.read_rejected`, `file.overwrite_refused`, `document.read`, `document.rejected`, `schema.initialized`                                                                                                                                                                                                                                                                                                                                                                                                                      |
| Importación                 | `import.started`, `import.parsed`, `import.rejected`, `import.review_page`, `import.range_reviewed`, `import.range_rejected`, `import.barrier_marked`, `import.barrier_rejected`, `import.date_order_set`, `import.date_order_rejected`, `import.accepted`, `import.accept_rejected`                                                                                                                                                                                                                                |
| Emisión y firma             | `issuance.created`, `issuance.rejected`, `issuance.failed`, `issuance.self_check_failed`, `issuance.label_taken`, `selection.rejected`, `delivery.signed`, `delivery.self_check_failed`                                                                                                                                                                                                                                                                                                                                                                              |
| Entregas                    | `exchange.opened`, `exchange.kind_rejected`, `exchange.dialog_cancelled`, `delivery.written`, `delivery.pending`, `delivery.export_cancelled`, `delivery.retry_mismatch`, `delivery.accept_initial`, `delivery.accept_grant`, `delivery.accepted`, `delivery.previewed`, `delivery.rejected`                                                                                                                                                                |
| Códigos y cámara            | `codes.shown`, `codes.rejected`, `codes.scan_started`, `codes.scan_cancelled`, `codes.frame_rejected`, `codes.received`, `camera.permission`, `camera.unavailable`                                                                                                                                                                                                                                                                                                                                                                           |
| Verificación                | `signature.verified`, `signature.rejected`, `receipt.compared`                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| Consentimiento y peticiones | `consent.ticket_issued`, `consent.ticket_rejected`, `consent.decided`, `consent.stale_preview`, `consent.required`, `request.prepared`, `request.failed`, `request.cancelled`, `request.reactivated`, `request.rejected`                                                                                                                                                                                                                                                                                                    |
| Ejemplo ficticio            | `demo.started`, `demo.step`, `demo.check`, `demo.recipient`, `demo.verifier_accepted_tampered`                                                                                                                                                                                                                                                                                                                                                                                                                                               |

Un hecho, un evento, y lo anuncia quien lo decide (decisión 0032): el borrado de un expediente es `case.delete`, del almacén; el tramo aceptado, `import.accepted`, y la petición creada, `request.prepared`, del dominio. El bloqueo automático (`session.auto_lock`), el rechazo de una vista de consentimiento (`consent.ticket_rejected`), la apertura sin vigilancia de sesión (`session.monitor_unavailable`) y el código rechazado por la cámara (`codes.frame_rejected`) salen con el componente `app`, que es donde está la regla. Un archivo que se refiere a un expediente que el almacén no guarda deja `exchange.case_missing`. El dominio no lee el reloj: sus eventos no llevan `duration_ms`; la duración de cada acción consta en `operation.completed`, y la de abrir, crear o migrar un almacén en los eventos del propio almacén.

Eventos de seguridad a vigilar: `signature.rejected`, `receipt.compared` con `result=mismatch`, `consent.ticket_rejected`, `ipc.unauthorized_window`, `vault.key_rejected`, `vault.integrity_failure` y `session.revoke_after_poison`.

Tres precisiones para leer el registro sin equivocarse:

- **Ejemplo ficticio.** La demostración usa el verificador real con una entrega manipulada a propósito, así que produce `signature.rejected` y `delivery.rejected`. Se distinguen porque `operation` vale `demo` o empieza por `demo_`.
- **Datos guardados.** Cuando lo que falla es un expediente o una salida ya guardados, el registro deja un único `ERROR` (`case.restore_failed`, `vault.integrity_failure` o `delivery.retry_mismatch`) y las comprobaciones internas bajan a `DEBUG`. Un `signature.rejected` en `WARN` se refiere siempre a un archivo recibido.
- **Frase de coacción.** No existe ningún evento sobre ella, a propósito. Guardarla o quitarla (`set_duress`, `clear_duress`) son las únicas acciones que no abren una operación ni emiten `operation.completed`. Usarla deja exactamente los eventos de un desbloqueo corriente, y si no puede completarse, los de una frase incorrecta (`vault.key_rejected`). El borrado de pánico voluntario sí se anota: `vault.wiped` al terminar, `vault.wipe_failed` con `step` (`enumerate`, `overwrite`, `remove`, `dir_sync`) y `error_type` por cada archivo que falla, y `vault.wipe_refused` si faltó la confirmación. Ver [decisión 0014](decisions/0014-borrado-de-panico-y-coaccion.md).
- **Códigos y cámara.** Las imágenes de la cámara entran como acción `scan_frame`, a nivel `TRACE` como el sondeo, y nunca se registran: solo constan el número de tramas, los bytes del envío y códigos `QR_*`. `codes.frame_rejected` se anota una vez por motivo y lectura, no por imagen. `codes.received` indica un envío completo, no una entrega aceptada: después siguen `exchange.opened` y, si la persona confirma, `delivery.accepted`. `camera.permission` con `result=denied` señala que la vista web pidió la cámara con el lector cerrado, u otro permiso; no debería aparecer en un uso normal.
- **Un evento por capa.** De una exportación la aplicación deja un único evento: `delivery.written`, o `delivery.pending` o `file.overwrite_refused` si el archivo no llegó a constar. El controlador no lo repite: de una exportación solo anota lo que nadie más ve, que la persona cerró el diálogo sin elegir dónde guardar (`delivery.export_cancelled`). Una negativa queda en `consent.decided` y una salida por códigos en `codes.shown`.
- **Emisión.** `issuance.rejected` y `selection.rejected` llevan `PROTO_DRAFT`: lo que la persona preparó no sirve para emitir. `issuance.self_check_failed` lleva siempre `PROTO_INTERNAL` y, en `error_type`, el código de la comprobación que falló; ninguna entrada conocida lo produce, y verlo es ver un defecto del programa. `issuance.label_taken` indica que ya hay un expediente con esa etiqueta; no se firma nada.
- **Bloqueo de sesión.** `vault.lock_contention` con `reason=held` y `VAULT_LOCKED` es otra sesión con el almacén abierto. Con `reason=lock` y `VAULT_OPEN` es un fallo de E/S al pedir el bloqueo (`error_type` dice cuál): el almacén no se puede abrir, pero nadie más lo tiene.
- **Creación a medias.** Si crear un almacén falla después de crear su archivo, el archivo se retira; `vault.create_rollback_failed` solo aparece si ni siquiera eso fue posible.
- **Solo hechos consumados.** `delivery.accepted`, `consent.decided` y `request.prepared` se emiten cuando la acción se completó. El dominio no anuncia una incorporación: la registra la aplicación, que sabe si la guarda (`delivery.accept_initial`, `delivery.accept_grant`) o es una vista previa que se descarta. Previsualizar una ampliación deja `delivery.previewed` en `DEBUG`, y cancelar el diálogo de guardado deja solo `delivery.export_cancelled`.

## Cómo diagnosticar

Con el archivo activado, cada línea es JSON; [`jq`](https://jqlang.org/) basta.

```sh
cd "$SEALEDLINES_LOG_DIR"

# Todo lo que salió mal
jq -c 'select(.level=="ERROR" or .level=="WARN")' sealedlines.*.jsonl

# Operaciones fallidas y su código
jq -c 'select(.event_name=="operation.completed" and .outcome=="error") | {timestamp, operation, error_code, correlation_id}' sealedlines.*.jsonl

# Todo lo ocurrido durante una acción concreta
jq -c 'select(.correlation_id=="88bdafeb542543c0823b29a4b48f3a57")' sealedlines.*.jsonl

# Operaciones lentas
jq -c 'select(.event_name=="operation.completed" and .duration_ms > 1000)' sealedlines.*.jsonl
```

Casos frecuentes y qué buscar:

| Síntoma                           | Evento y campos                                                                                                                                                                                                                 |
| --------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| «No se puede abrir el almacén»    | `vault.key_rejected` (`error_type=NotADatabase`: frase incorrecta o archivo ajeno), `vault.open_rejected` (`reason`: `permissions`, `version`, `marker`, `mode`), `vault.lock_contention` (`reason=held`: otra sesión abierta)  |
| La entrega no se guardó           | `delivery.pending` con `step` (`tempfile`, `write`, `sync`, `persist`) y `error_type` (`PermissionDenied`, `NotFound`…); `file.overwrite_refused` si el destino ya existía                                                      |
| «No se pudo comprobar la entrega» | `signature.rejected` con `step` (`outer_jws`, `receipt_jws`, `receipt_id`, `sd_jwt`, `disclosures`, `version`…) y `reason`; `request.rejected` con `reason=filler` si se pidió una posición de relleno del formato v2           |
| El TXT no se importa              | `import.rejected` con `reason` (`size`, `encoding`, `header`, `mixed_profiles`, `date`, `date_order`, `json`, `depth`, `not_chat`, `account_export`…) y `error_code`                                                            |
| Un expediente guardado no carga   | `vault.integrity_failure` y `case.restore_failed` con `step` y `error_code`                                                                                                                                                     |
| El borrado de pánico no terminó   | `vault.wipe_failed` con `step` y `error_type` (`PermissionDenied`…), o `vault.lock_contention` (`reason=held`: otra sesión abierta); `operation.completed` con `error_code` `VAULT_WIPE`, `VAULT_WIPE_RESIDUE` o `VAULT_LOCKED` |
| La aplicación se bloqueó sola     | `session.auto_lock` (`reason=idle` o `clock`) o `session.revoked` (`reason`: `suspend`, `session_lock`, `session_inactive`, `session_end`, `display_off`, `window_closed`, `monitor_lost`…)                                                                                       |
| La aplicación se cerró            | `process.panic` con `location` (archivo y línea del código)                                                                                                                                                                     |
| La pantalla quedó en blanco       | `ui.error` con `kind`                                                                                                                                                                                                           |

## Añadir registro a código nuevo

```rust
tracing::warn!(
    event_name = "vault.lock_contention",   // área.acción, literal
    reason = "held",                        // identificador corto y fijo
    error_code = VaultError::Locked.code(), // código estable, nunca el texto del error
    error_type = ?error.kind(),             // tipo de error de E/S
    "No se pudo tomar el bloqueo de sesión del almacén"  // frase fija
);
```

1. Usa solo campos de `SAFE_FIELDS`. Si de verdad falta uno, añádelo allí y justifica en la revisión por qué no puede identificar a nadie.
2. `event_name` y el mensaje son literales. Los valores de texto son identificadores fijos elegidos con un `match`, nunca datos recibidos.
3. Registra el fallo **una sola vez**, donde se conoce la causa concreta, y propaga el error tipado. El controlador ya anota el resultado de la operación.
4. Elige el nivel con la tabla de arriba. Nada por encima de `TRACE` en código que se ejecute cada segundo o por cada mensaje.
5. No uses `#[tracing::instrument]` ni añadas `Debug` a tipos con contenido.
6. Añade una prueba con `sealedlines_diagnostics::testing::capture`:

```rust
use sealedlines_diagnostics::testing::{capture, named};

let (result, events) = capture(|| vault.save_source(&case));
assert!(result.is_ok());
assert_eq!(named(&events, "vault.save").len(), 1);
assert!(!serde_json::to_string(&events).unwrap().contains("[redacted]"));
```

`capture` instala un registro solo para el hilo de la prueba, así que las pruebas siguen ejecutándose en paralelo.

## Verificación

```sh
cargo test -p sealedlines-diagnostics   # capa, configuración, archivo, retención, pánico
cargo test -p sealedlines-protocol      # eventos del dominio y ausencia de datos privados
cargo test -p sealedlines-app -p sealedlines-store -p sealedlines-desktop   # casos de uso, almacén y controlador
cargo test -p sealedlines               # adaptador
npm test                                # interfaz
node --test verify/verify.test.mjs      # códigos de error de Verify
```

Comprobado a mano en macOS ARM64 con el paquete de producción: arranque con `SEALEDLINES_LOG_DIR`, cierre ordenado de la aplicación y archivo resultante con `log.initialized`, `app.started`, `session.monitor_ready` y `app.exiting`, en un directorio `0700`.

Pendiente: el registro en archivo en Windows y Linux reales, y ensayos con la interfaz instalada en esos sistemas.
