# Arquitectura, almacenamiento y estados

## 1. Límite entre interfaz y motor

El MVP utilizará Rust estable, Tauri 2, React, TypeScript estricto, Vite y npm. Una aplicación instalable ofrece dos modos. Elegir modo abre un almacén independiente. Cambiar de modo bloquea el anterior. El visor comprueba entregas sin acceso al almacén de la fuente ni a sus cuentas. Crea su propio almacén para conservar referencias, solicitudes y respuestas.

| Área | Responsabilidad | Limitación |
|---|---|---|
| `crates/protocol` | Dominio: tipos, invariantes y posiciones; documentos y esquemas; emisión y verificación con JOSE y SD-JWT; análisis determinista y revisión de la conversación importada; códigos QR | Recibe bytes y devuelve valores. Sin red, archivos, reloj ni Tauri: `#![forbid(unsafe_code)]` y la hora llega por parámetro. |
| `crates/app` | Casos de uso, autorización, límites por rol, revisión y exportación, y los puertos que piden al sistema (`CaseStore`, `StoreGate`, `ExchangeFiles`, `Clock`) | El motor decide qué puede salir. La interfaz nunca entrega los datos a firmar. Solo depende del dominio. |
| `crates/store` | Adaptadores: SQLCipher, migración, bloqueo, operaciones atómicas y recuperación; coacción y borrado; privacidad de archivos; archivos de intercambio; reloj | Único acceso persistente a estado privado y única capa que toca disco, reloj y motor. |
| `crates/desktop` | Presentación sin ventana: acciones, proyecciones por lista positiva, sesión y manejadores | Trabaja contra los puertos: no conoce SQLCipher ni el disco. |
| `crates/diagnostics` | Capa única de registro: normaliza, correlaciona, redacta y limita | No depende del núcleo. |
| `src-tauri` | Raíz de composición: construye los adaptadores y los entrega al controlador; comandos, diálogos nativos y ciclo de vida | Sin permisos generales de lectura, escritura, shell, servidor HTTP ni apertura de URL para la vista. Del almacén solo nombra los tres adaptadores. |
| `ui/src` | Flujos guiados, accesibilidad, previsualizaciones y estados | Recibe proyecciones tipadas. Sin lógica de firma ni persistencia web. |
| `schemas`, `examples`, `tests` | Contratos públicos, ejemplos de compatibilidad y aceptación | Solo datos sintéticos. |
| `docs`, `planning` | Decisiones, guías, estado y aceptación | No guardar trazas de datos privados. |

Mantener un workspace Cargo en la raíz y un único `package-lock.json`. Las flechas de dependencia solo apuntan hacia dentro (`src-tauri` → `desktop` y `store`; `desktop` y `store` → `app` → `protocol`) y las comprueba `npm run architecture -- --enforce`: [decisión 0018](decisions/0018-capas-y-crates.md). Usar código compartido para las validaciones del visor y la autocomprobación de la fuente. Las pruebas negativas se ejecutan sin ventanas ni servidores.

## 2. Tipos y sesiones

- `Position` es un entero de 1 a 256. `SlotName` se deriva mecánicamente de él. Ningún código de UI calcula la posición a partir del número de mensajes visibles.
- `FrozenLine` contiene posición, alias y texto literal. `VisibleLine` es una unión con dos variantes. La privada lleva únicamente posición y estado. La revelada lleva posición, alias, texto y estado. El objeto privado jamás tiene un campo de texto vacío que se pueda rellenar por accidente.
- `ImportSession` es una instantánea en memoria con ID aleatorio opaco. `Preview` contiene un ID de un solo uso, rol, revisión y decisión exacta. La versión interna se incrementa tras cada cambio. Cambiar rango, selección, revisión, modo o expediente invalida el ID. Tiempo de validez máximo de dos minutos con vista renovable sin confirmar. Si vence mientras se elige ruta, volver a revisar. Una petición en revisión no implica autorización.
- `VerifiedDelivery` solo se construye al superar el verificador. Los datos sin verificar viven en tipos separados. Una importación inválida no puede llegar a la función que pinta mensajes.
- `PublicEnvelope` es un tipo de salida construido por lista positiva. Nunca serializar directamente `SourceCase`, la fila del almacén, la instantánea del importador o la emisión SD-JWT completa. Prohibir volcado de depuración de tipos privados y secretos.
- Mantener la etiqueta local del destinatario en el expediente de fuente. Admitir 1 a 64 caracteres visibles. Debe ser única entre expedientes activos del mismo almacén o aclararse con un sufijo local. Un expediente representa una sola relación de divulgación. La vista acumulada conoce **ese recibo**, no todos los envíos hechos por otros medios o en otros expedientes.

## 3. Contratos de la interfaz de escritorio

Estos nombres son el contrato propuesto de comandos Tauri. Transportar identificadores opacos. El rol está ligado al almacén abierto y la ventana. Un ID recibido no concede derechos por sí solo. Definir los resultados como tipos explícitos y errores estables, no como cadenas de excepción.

| Comando | Entrada lógica | Salida o efecto |
|---|---|---|
| `vault_status` | modo | Existe o requiere creación. Ningún título previo al desbloqueo. |
| `vault_create`, `vault_unlock` | modo y frase local | Sesión del modo. Entrada de frase efímera, sin historial. La creación exige confirmación. |
| `vault_lock` | Ninguna | Cierra almacenamiento, invalida sesiones, descarta borradores y borra la vista. |
| `list_cases`, `open_case` | página o ID local | Resumen por rol o proyección de trabajo. Máximo de 100 elementos por página. |
| `choose_transcript` | `filter`, el nombre del filtro del selector en el idioma de la interfaz | Selector nativo de solo lectura y resumen de sesión temporal. |
| `review_page`, `mark_barrier` | sesión, página o registro | Vista de análisis local y advertencias, o nueva revisión. |
| `set_date_order` | sesión y si el día va primero | Fija el orden de día y mes cuando el archivo no lo demuestra. Invalida la revisión anterior. |
| `prepare_range` | sesión, registro inicial y final inclusivos | Vista de triples, numeración local, alias y alertas. |
| `accept_range` | sesión, revisión y confirmaciones | Borrador temporal revisado. Descartar TXT y mapeo nominal. Las tres confirmaciones las comprueba el dominio: si falta una, `IMP_REVIEW`, y la conversación y la revisión siguen en memoria. |
| `preview_initial` | borrador o tramo fijado, etiqueta local y, en `slots`, el número de orden en el borrador de cada mensaje elegido | Emite el recibo en formato v2 y traduce cada número a su posición del recibo. Vista de destinatario, contadores y confirmación de alcance. Ningún efecto persistente. |
| `commit_initial` | ID de vista y confirmaciones | Selecciona salida, crea el caso y la entrega. Devuelve ID del caso y estado de exportación. |
| `choose_exchange` | `filter`, el nombre del filtro del selector en el idioma de la interfaz | Selector nativo. En el visor, una entrega válida produce solo un resumen de tipo, referencia y posiciones, sin texto ni alias. Una solicitud válida abre su revisión. Una ampliación válida requiere caso y petición. |
| `accept_delivery` | ID de vista verificada y revisión | Guarda o amplía la referencia en el visor. Revalidar estado y bytes en la misma operación. |
| `compare_receipt` | caso e identificador completo recibido por otro canal | Coincidencia o discrepancia. No consultar red ni portapapeles de fondo. |
| `make_request`, `cancel_request`, `reactivate_request` | caso, posición o ID pendiente | Guarda y exporta la solicitud, cancela localmente o reactiva el mismo ID con confirmación. |
| `preview_request` | ID de petición en revisión | Vista de la fuente con el mensaje solicitado y proyección actual y acumulada, sin generar archivo. |
| `deny_request`, `grant_request` | ID de vista, decisión y confirmaciones | Denegar localmente o autorizar, guardar y exportar exclusivamente la posición revisada. Conceder exige el medio ya elegido: si la persona cancela el guardado, la vista revisada sigue en pantalla. |
| `show_codes`, `codes_done` | ID de vista y confirmaciones, o caso e ID de operación | Alternativa a elegir destino en `commit_initial`, `grant_request`, `make_request` y `retry_export`: reserva la misma salida sin escribir archivo y entrega a la interfaz un código por trama. Solo viajan los bytes del archivo de intercambio. |
| `scan_start`, `scan_frame`, `scan_cancel` | Ninguna, o una imagen de luminancia reducida | Abre el lector, incorpora las tramas que contenga cada imagen y, con el envío completo, continúa exactamente como `choose_exchange`. El lector se cierra al completar, cancelar, bloquear o cambiar de pantalla. Las imágenes no se guardan. |
| `retry_export` | caso e ID de operación | Mostrar exactamente qué se reexportará y escribir los mismos bytes tras confirmación. No volver a emitir ni firmar. |
| `panic` | alcance (modo actual o los dos) y confirmación | Sin frase y con el almacén abierto o cerrado: cierra, vacía la memoria, sobrescribe y elimina los archivos del almacén y vuelve a la pantalla inicial. Informa de un borrado incompleto. |
| `set_duress`, `clear_duress` | frase actual, frase de coacción y su repetición, o nada | Solo con el almacén abierto. Guarda o quita la frase de coacción de ese modo en su registro de guarda. No dejan constancia en el diagnóstico. |
| `discard_draft`, `delete_case` | ID y confirmación si se elimina estado persistente | Descartar datos transitorios o borrar el caso y dependencias locales con aviso de consecuencias. |

### Proyección: lo que llega decidido

Cada acción devuelve una proyección `View`: `mode`, `locked`, `screen`, `notice`, `error`, `error_code`, `help` y `limits`. La interfaz no deduce permisos, límites ni estados de otros campos: los lee ([decisión 0019](decisions/0019-la-proyeccion-decide.md)), y tampoco afirma cifras ni hechos del núcleo ([decisión 0021](decisions/0021-hechos-del-nucleo-y-un-solo-despacho.md)). Cada permiso se calcula con la misma función que comprueba la acción al ejecutarse, así que lo que la proyección anuncia es lo que el núcleo acepta.

| Campo | Significado |
|---|---|
| `notice` | Aviso de estado vigente, o nulo: una clave y, si los tiene, sus datos (`{"key":"grant_verified","args":{"position":7}}`). El núcleo no redacta. |
| `error` | Motivo por el que la acción no se hizo, o nulo, también como clave con datos (`{"key":"import_count","args":{"max_records":50000}}`). |
| `error_code` | Código estable del fallo, para el diagnóstico. La interfaz lo recibe y no lo lee. |
| `help` | Ayuda que acompaña al fallo, o nulo. Hoy solo `{"topic":"import","reason":…}`, con `reason` en `input`, `encoding`, `header`, `json`, `size`, `count`: el archivo elegido no se pudo leer como conversación. |
| `limits` | `phrase_min_chars`, `phrase_max_bytes` y `label_max_chars`: lo que un formulario enseña o aplica mientras se escribe. `import_max_bytes` e `import_max_records`: los límites del importador que cita la ayuda. `scan_max_pixels`: el tamaño máximo de una imagen para el lector de códigos. El núcleo los vuelve a comprobar. |
| `cases.has_next`, `import.has_next` | Hay otra página detrás de esta. |
| `cases.can_import` | El almacén abierto admite importar una conversación: solo el de la fuente. La interfaz ofrece importar por este permiso, no por `mode`. |
| `case.can_share_again` | El expediente admite compartir de nuevo desde su tramo: solo el de la fuente. |
| `import.rows[].lines` | Primera y última línea del archivo que ocupa el registro; nulo si la fuente no tiene líneas que citar (Telegram). |
| `import.rows[].header`, `import.rows[].label`, `import.rows[].text` | Cabecera, etiqueta y texto del registro en trozos, con cada carácter de la lista señalada (`contracts/shown-text.json`, decisión 0038: controles, órdenes de dirección y lo que Unicode manda no pintar) escrito por su código: `{"text":…}` o `{"code":"U+200B"}`. El carácter no cruza; `label` es nulo si el registro no tiene participante. |
| `import.query` | La búsqueda que produjo la lista; vacía si no se filtra. Pasar de página es pedir otra página de esa búsqueda. |
| `preview.authorized` | Posiciones del acumulado que quedarían autorizadas a quien recibe. |
| `import.bounds` | `first` y `last`: el primer y el último registro que pueden entrar en un tramo; las barreras de los extremos quedan fuera. Nulo si ninguno puede. |
| `import.rows[].warnings`, `range.warnings` | Advertencias del importador, cada una por su clave (`continuation`, `ambiguous_date`, `clock_backwards`, `delimiters`, `invisible`, `similar_labels`, `edited`, `forwarded`). |
| `cases[].label`, `cases[].short_id` | La etiqueta que escribió la persona, o nulo, y el principio del recibo con el que la interfaz nombra un expediente sin etiqueta. |
| `exposure.private_hundredths` | Parte privada del tramo en centésimas de punto porcentual: 6667 es el 66,67 %. |
| `case.recipient` | El recibo tal como lo tiene a la vista quien recibe, con todas sus posiciones: lo no autorizado y el relleno del formato v2 son huecos; solo en la fuente. |
| `case.can_exchange` | El expediente admite abrir un intercambio, leer códigos y pedir contexto. Falso mientras el cotejo del lector discrepe. |
| `case.requestable` | Posiciones cuya petición el núcleo aceptaría ahora. |
| `case.previous[]` | «Pedir el anterior» de cada línea visible del lector: `position`, `status` (`eligible`, `start`, `visible`) y `request`, la posición que se pediría o nulo si el núcleo no aceptaría la petición. |
| `case.requests[]` | Cada petición hecha con el expediente: `position`, `state` y si se puede cancelar (`cancellable`) o reactivar (`reactivable`) ahora. |
| `case.operations[]` | Cada salida reservada: `name`, el que cita `retry`; `kind` (`initial`, `request` o `grant`); `written`, si consta como escrita; y `retryable`, si se puede exportar otra vez ahora, con la misma regla que aplican `retry` y `commit` (decisión 0034). |
| `preview.output` | La clase de salida que deja confirmar la vista (`initial`, `request` o `grant`), o nulo si es una entrada. Con ella la interfaz elige el nombre que propone para el archivo ([decisión 0037](decisions/0037-el-controlador-libre-mientras-la-persona-contesta.md)). |
| `demo.authorized`, `demo.proposed` | Lo que el ejemplo ficticio señala en cada paso: las posiciones ya entregadas mientras la fuente decide y la posición pedida desde que se pide. |
| `demo.phase`, `demo.script` | La etapa del ejemplo por su nombre (`delivered`, `requested`, `granted`) y las posiciones que nombran sus textos: `delivered`, `requested` y `withheld`. |

**Formato y posiciones.** Todo expediente nuevo se emite en el formato v2 ([decisión 0025](decisions/0025-emision-v2-por-defecto.md)); la interfaz no lo elige ni lo conoce. Un expediente conserva la versión de su recibo: los v1 que ya existían se abren y se amplían en v1, en el mismo almacén. En un borrador las líneas se numeran por orden, desde 1. Desde que hay recibo, toda posición de la proyección (`lines`, `authorized`, `positions`, `cumulative`, `recipient`, `requests`, el guion del ejemplo) es una posición del recibo, la misma para la fuente y para el lector; en la v2 el tramo empieza en una posición aleatoria del cubo. `case.lines` de la fuente lleva solo los mensajes del tramo, y de ellos sale `exposure`; `preview.lines`, `preview.cumulative` y `case.recipient` llevan todas las posiciones del recibo, como las tiene quien recibe: las dos columnas de la vista previa enseñan las mismas posiciones.

Los conjuntos cerrados son enums en Rust y uniones literales en `ui/src/ipc/types.ts`, con los mismos valores: `comparison` (`pendiente`, `cotejado`, `discrepancia`), el estado de una petición (`satisfecha`, `pendiente`, `cancelada`), `purpose` (`initial`, `grant`, `delivery`, `retry`), `kind` de los códigos (`initial`, `request`, `grant`), `profile` (`android`, `ios`, `telegram`), `date_order` (`day_month`, `month_day`, `year_first`), el modo (`source`, `viewer`), el alcance del pánico (`current`, `all`), las clases de fallo que notifica la interfaz (`render`, `unhandled_error`, `unhandled_rejection`, `ipc_rejected`), los avisos del adaptador (`privacy-lock`, `privacy-cover`, `privacy-focus`, `vault-status`) y las etapas del ejemplo. `error_code` es texto: es para el diagnóstico, y en `types.ts` su tipo es `Unread`, como el de `demo.stage`: la interfaz no puede compararlo ni pintarlo.

**Lo que el núcleo dice a la persona** son también conjuntos cerrados, pero de claves con datos y nunca de frases ([decisión 0026](decisions/0026-mensajes-por-clave.md)): `Notice` (avisos), `Refusal` (motivos de fallo), `ImportWarning` (advertencias del importador) y `Rejection` (rechazos del adaptador, que llegan como el error del comando `dispatch`). Están en `crates/desktop/src/view/text.rs` y `bridge.rs`, y en `ui/src/ipc/text.ts`. La interfaz los redacta al pintar en `ui/src/components/coreText.ts` con el catálogo del idioma activo, que no compila si le falta o le sobra una clave o si un texto no tiene los huecos de sus datos. Las claves no se escriben en el registro.

Cada acción es un objeto con su nombre en `type` y, al mismo nivel, los campos de su carga; ninguna admite un campo que no sea suyo. Las acciones que pueden guardar un archivo (`commit`, `decide`, `request`) llevan en `file`, opcional, el nombre que la interfaz propone para él, sin extensión y de su catálogo: el núcleo le añade `.slines` y no escribe ninguno por su cuenta.

**Diálogos nativos.** Una acción que pregunta algo a la persona se parte en dos (`Controller::begin` y `Controller::resume`). El adaptador suelta el candado del controlador mientras el diálogo está abierto: revocar la sesión, el bloqueo por inactividad, bloquear, volver al inicio y el borrado de pánico cierran el almacén en el acto y descartan lo que la acción dejó a medias, y lo que la persona elija después no se aplica. Las demás acciones esperan a que el diálogo se cierre ([decisión 0037](decisions/0037-el-controlador-libre-mientras-la-persona-contesta.md)). En Rust, la carga de una acción con datos es el tipo de `sealedlines_desktop::payload` que se llama como ella, y el controlador las atiende todas en un único `match` sin comodín.

El JSON exacto de cada acción, de cada proyección, de cada conjunto cerrado y de cada clave de mensaje está en las doradas compartidas de `crates/desktop/tests/golden/` (`actions.json`, `views.json`, `sets.json` y `text.json`). Las pruebas `crates/desktop/tests/ipc_golden*.rs` afirman que el núcleo lee o escribe exactamente cada entrada; `ui/src/ipc/contract.test.ts`, `contract.actions.test.ts` y `contract.text.test.ts`, que los tipos de la interfaz son esas mismas entradas ([decisión 0030](decisions/0030-intercambios-sujetos-y-doradas-compartidas.md)). Un cambio de contrato se hace en la dorada, a propósito, y deja en rojo al lado que no lo acompañe.

Los contratos de rol se ensayan desde el motor. El visor solo gestiona solicitudes propias, cotejos y entregas recibidas. Para iniciar un expediente independiente con el mismo tramo ya guardado, la fuente usa «Compartir con otra persona» desde el expediente original. El motor recupera los triples y crea otro recibo con claves y sales nuevas, sin copiar el historial de autorizaciones. La fuente solo importa conversaciones y solicitudes y exporta entregas. Ambos pueden consultar, bloquear, repetir una salida propia y borrar casos. El selector lo abre Rust. No aceptar rutas arbitrarias del proceso web. La vista de preparación de la fuente requiere acceso momentáneo al contenido que revisa, pero nunca al conjunto de sales, clave privada, serialización completa firmada o al motor SQL.

## 4. Almacén cifrado

Usar SQLCipher Community a través de un adaptador Rust, con `rusqlite` y la característica `bundled-sqlcipher-vendored-openssl` como primera candidata. Evaluar coste de compilación y dependencias en los tres sistemas antes de fijarla. La configuración de SQLite sin cifrado no es una opción de recuperación. Mantener el formato de base de datos versionado con migraciones transaccionales.

1. Un archivo por modo en el directorio de datos privado del usuario, permisos restringidos al usuario actual mediante mecanismos del sistema. Los nombres de estos archivos no incluyen casos, autores ni destinatarios. Instancia única de escritura por almacén.
2. En la creación pedir una frase larga y única dos veces, mínimo de producto 15 caracteres y máximo 512 bytes UTF-8. Admitir espacios, Unicode y pegado. No recortar ni transformar. Explicar que no hay recuperación remota. Al entrar en el modo desbloquear mediante la API de clave de la biblioteca antes de cualquier acceso a datos. No construir una sentencia que contenga la frase. Evitar mantener la frase después de abrir.
3. Verificar motor SQLCipher cargado, versión, lectura de esquema y marcador propio de almacén. Fallar cerrado ante motor ausente. Con frase incorrecta o lectura fallida, no truncar ni crear una base vacía. Probar reapertura tras reinicio y que SQLite ordinario no pueda leer las tablas de prueba.
4. Usar parámetros criptográficos compatibles con los valores seguros del motor seleccionado, sin reducir el coste para las pruebas de producción. Activar claves foráneas y temporales de SQLite en memoria. Documentar y probar configuración del diario transaccional, archivos auxiliares, copias, bloqueos y migraciones. No se exportan bases de datos mediante la interfaz de compartir.
5. Bloquear al cabo de cinco minutos sin interacción directa, al cambiar de modo, en suspensión, cuando el sistema notifique bloqueo y al salir. En la reanudación, comprobar tiempo transcurrido antes de volver a pintar. Una tarea en segundo plano no reinicia el contador. Cubrir la vista al perder el foco y no perder datos ya confirmados. Cerrar conexiones y soltar secretos en memoria con herramientas de borrado seguro cuando la plataforma lo permita. Sin promesa de borrado físico.
6. Si una persona olvida la frase, solo podrá crear otro almacén en una ubicación nueva o seguir un flujo explícito de eliminación local (el borrado de pánico, que no pide la frase). No sobrescribir el anterior. Una fuente que pierda el expediente pierde la posibilidad de ampliar ese recibo. Quien conserva el archivo inicial puede volver a comprobarlo, pero no recupera automáticamente las solicitudes pendientes ni el cotejo local.

7. Junto a cada almacén existe siempre un registro de guarda de tamaño fijo (`<almacén>.guard`), una base SQLCipher mínima que solo abre la frase de coacción si se configuró. En el desbloqueo se comprueba antes que el almacén. El borrado de pánico y la frase de coacción, sus fallos y sus límites se describen en la [decisión 0014](decisions/0014-borrado-de-panico-y-coaccion.md).

### Modelo lógico mínimo

| Tabla | Campos y restricciones principales |
|---|---|
| `meta` | Versión de esquema, modo y marcador. Ningún secreto de desbloqueo. |
| `cases` | ID local, rol, etiqueta local, revisión, `receipt_id` único, JWT de recibo literal, JWK pública, `iss`, `n`, estado de cotejo. |
| `source_material` | Una fila por expediente de fuente con clave de firma privada y SD-JWT completo con sus revelaciones. Solo en origen. Los triples cifrados se pueden derivar del conjunto completo. |
| `requests` | Clave compuesta caso e ID de solicitud, posición, dirección, bytes originales y estado. Índice único por caso y posición para solicitudes del visor. |
| `deliveries` | ID local, caso, dirección, tipo, referencia opcional a petición, JWS exterior y bytes del sobre. Una primera entrega por caso. Una respuesta por petición. |
| `positions` | Clave caso y posición. Estado de exposición de la fuente o visibilidad del visor, ligado a la operación. El visor solo puede guardar texto y alias de posiciones comprobadas. |
| `outbox` | ID de operación, referencia a petición o entrega ya guardada y estado de escritura. Sin rutas de destino. Reintento desde los bytes conservados. |

Las escrituras relacionadas comparten transacción. Asegurar la coherencia de claves foráneas y el borrado en cascada. Verificar al abrir un caso que la referencia, las posiciones y las entregas guardadas son compatibles. Si no lo son, detener los cambios y ofrecer volver a la lista sin reemplazar datos. Devolver una versión anterior de la base mediante una copia del sistema puede ocultar exportaciones posteriores. La herramienta no puede conocerlas.

## 5. Estados, concurrencia y fallos de disco

| Objeto | Entrada | Transición permitida |
|---|---|---|
| Borrador | TXT válido | En revisión → confirmado en memoria → fijado al comprometer la primera entrega. Cancelar o bloquear descarta lo que sigue en memoria. |
| Referencia de visor | Inicial válida | Sin cotejar → cotejada o discrepante. Discrepante solo sale por coincidencia íntegra posterior o eliminación local. |
| Solicitud de visor | Posición privada | Pendiente → satisfecha o cancelada. Mientras está pendiente se puede volver a exportar el mismo archivo. Cancelar suspende reintentos y respuestas. Reactivar conserva ID y bytes, y vuelve al estado pendiente. |
| Solicitud de fuente | Recibo conocido y posición no reservada | En revisión → denegada o autorizada. Un ID resuelto no vuelve a pedir una decisión. Mismo ID con otro contenido se rechaza. |
| Salida | Confirmación y destino elegidos | Preparada → escrita o pendiente de reintento. Escrita no implica leída. Un reintento nunca amplía el conjunto. |
| Posición de fuente | Privada | Reservada para exportar → exportada. Ambas se incluyen en el acumulado. |
| Posición de visor | Privada | Visible tras verificar y guardar. Una entrada incorrecta deja intacto el estado anterior. |

**Orden obligatorio de una exportación.**

1. Validar permiso, identificador de vista, revisión, selección y confirmación. Pedir destino mediante diálogo nativo y permitir cancelar antes de comenzar. Bloquear la sobrescritura del TXT, de un almacén y de cualquier archivo existente. Usar creación exclusiva, archivos regulares y una ubicación elegida localmente.
2. Dentro de una sección serializada, volver a comprobar la revisión. Construir los bytes y verificarlos. En una transacción registrar la decisión, reservar las posiciones y guardar la salida exacta recuperable. Si falla, no se escribe un archivo externo.
3. Escribir mediante una operación de publicación atómica en el mismo directorio, con archivo temporal de acceso restringido, sincronización y destino sin sustitución. Si no se puede hacer de forma segura, informar del fallo. Limpiar los temporales propios cuando sea posible. Los temporales de intercambio contienen solo material ya autorizado y son legibles, como el archivo elegido.
4. Registrar el éxito. Si hay fallo o caída antes de marcarlo, conservar la exposición potencial, mostrar «No sabemos si el archivo llegó a guardarse» y permitir reexportar los mismos bytes. Un cierre inesperado puede dejar fragmentos en el directorio elegido. No prometer borrado de copias ajenas.
5. Una segunda acción sobre la misma revisión vuelve al estado vigente. Nunca se crean dos expedientes o firmas al hacer doble clic. Al bloquear, descartar decisiones no comprometidas, finalizar o interrumpir de manera recuperable las ya registradas y cancelar cualquier salida iniciada desde una vista caducada.

## 6. Aislamiento y datos mínimos

- Compilar todos los recursos en la aplicación. Política de contenido restrictiva compatible con el IPC local de Tauri, recursos propios y sin orígenes externos. Sin analítica, comprobador de actualizaciones, ejecución de comandos, navegación remota ni servidor local en producción. Limitar capacidades a la ventana y comandos requeridos. La vista web solo recibe la cámara mientras el núcleo tiene abierto el lector de códigos; cualquier otro permiso web (micrófono, captura de pantalla, ubicación, notificaciones) se deniega.
- Mostrar texto mediante nodos literales, contenedores con aislamiento bidireccional y saltos preservados. Desactivar correctores remotos y servicios de previsualización. El chat no se interpreta como Markdown, HTML, comandos o enlaces activos.
- Sin localStorage, IndexedDB, caché de conversación, historial web de casos ni logs de contenido. Los informes de diagnóstico solo contienen códigos, versión y familia del sistema, con exportación voluntaria. No enviar identificadores, huellas de caso, nombres, rutas, conversaciones, frases, sales ni claves.
- Interfaz de ejemplo totalmente separada de datos reales. Ningún servidor de desarrollo se distribuye. Revisar los permisos efectivos del binario y probar en perfiles limpios. Distinguir actividad de la aplicación de servicios propios del sistema operativo.

### Fuentes técnicas

- [Capacidades de Tauri 2](https://v2.tauri.app/security/capabilities/) y [política de contenido](https://v2.tauri.app/security/csp/).
- [API de SQLCipher](https://www.zetetic.net/sqlcipher/sqlcipher-api/) y [características de compilación de rusqlite](https://github.com/rusqlite/rusqlite).
