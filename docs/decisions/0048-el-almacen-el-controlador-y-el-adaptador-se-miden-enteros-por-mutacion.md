# 0048 · El almacén, el controlador y el adaptador se miden enteros por mutación

Fecha: 27 de diciembre de 2026

## Contexto

La decimotercera auditoría de Rust (B: `store`, `desktop`, `verifier`, `mobile`, `ios` y `src-tauri`; solo lectura, sobre `a763a8b0`) dio 8,5 en código y 9,5 en arquitectura, con ocho bloqueantes y veinticuatro menores. El dato que explica la nota: el auditor aplicó a mano ocho mutantes a reglas de seguridad (la espera de la suspensión, el orden del retraso de logind, tres rechazos al abrir un almacén, la fecha del registro de guarda, el modo del archivo de bloqueo y un rechazo del controlador) y sobrevivieron los ocho.

La duodécima auditoría había dado 10 a esta misma área. No leyó las pruebas buscando cuáles no pueden fallar, y la mutación de las decisiones 0044 a 0046 no cubría `store`, `desktop` ni `lifecycle`: de esta área solo se había medido `session*`. En el otro grupo de crates (`protocol`, `app`, `qr`, `diagnostics`) arreglar hallazgo a hallazgo no convergió en cinco auditorías; lo que convergió fue medirlo todo (0044). Se hace lo mismo aquí.

## Decisión

1. **Los seis paquetes se miden enteros**, con los mismos catorce operadores de la 0044: `cargo-mutants` 27.1.0 y los trece propios (`clause`, `cond`, `stmt`, `const`, `list`, `str`, `serde`, `letelse`, `tail`, `arm`, `let`, `jump`; `regex` no encuentra nada en estos crates).
2. **Cada superviviente se cierra de una de tres formas**: una prueba por comportamiento observable que lo mata, quitar el código si no decidía nada, o una justificación verdadera escrita aquí, con su clase.
3. **Lo que no se pudo medir se dice**, con su motivo, en un apartado propio. No se da por medido lo que no se ejecutó.
4. **Los ocho bloqueantes y los veinticuatro menores se cierran estén o no entre los supervivientes**; la tabla del final dice cómo.

## Método

Guiones en `planning/mutacion/rustB13/` (carpeta local, fuera de Git, como los de la 0044), adaptados de `planning/mutacion/rustA12/`:

- `mutar.py` y `operadores.py`: generación, sin cambios en los operadores. `filtrar.py` (nuevo) separa los mutantes que caen en código que macOS no compila (`cfg(windows)`, `cfg(target_os = "linux")`, `cfg(not(unix))`) y los marca como no medidos.
- `esquema.py`: todos los mutantes de un archivo en una compilación, activados por variable de entorno. Dos cambios respecto a la 0044:
  - **Selección por cobertura.** El interruptor de cada variante anota qué prueba pasa por su función. Cada mutante se ejecuta solo con las pruebas que llegan a su función (todas las del crate si alguna la alcanza desde un hilo que no es de una prueba). Un mutante al que no llega ninguna prueba consta como superviviente «sin cobertura», no como muerto ni como no medido.
  - **Corte al primer fallo** y, antes de compilar, un `cargo check` que retira los mutantes que no compilan.
- `uno.py`: los que el esquema no admite (atributos `serde`, constantes y tablas fuera de función), uno a uno.
- `heredar.py`: entre dos árboles, hereda el resultado de un mutante solo si su archivo de producción es idéntico y había muerto o no compilaba; se empareja por archivo, operador, texto y ordinal, nunca por posición. Vale porque entre los árboles las pruebas solo se añadieron o endurecieron.
- `control_negativo.sh`: antes de cada tanda, el árbol sin mutar pasa las pruebas de los seis paquetes.

Condiciones de la medida:

- Una sola copia del repositorio a la vez, con su propio `CARGO_TARGET_DIR`, `CARGO_BUILD_JOBS=4` y `CARGO_INCREMENTAL=0`, a prioridad normal.
- Las pruebas de estrés con hilos de `src-tauri` (`session::tests::races`, 50 000 cruces) quedan fuera: no deciden un mutante de forma reproducible.
- Plazo por ejecución: 90 s para `sealedlines`, 300 s para `sealedlines-store`, 600 s para el resto. Un mutante que agota el plazo se cuenta aparte («se cuelga»), no como superviviente; los de esta medida se repasaron uno a uno (abajo).
- Tope de 4 GiB por archivo (`ulimit -f` y `RLIMIT_FSIZE`) en todo lo que lanza pruebas. Se añadió a mitad de la medida, por lo que se cuenta en «Lo que salió mal».

Cuatro árboles:

| Árbol | Qué es | Qué se midió en él |
|---|---|---|
| A (`8d1ad0ee`) | `a763a8b0` más los primeros cierres de los bloqueantes B1 a B8 | `store`, `desktop` y `src-tauri/src/session*` por esquema: es la columna «antes» |
| B (`abdbb838`) | A más los cierres de los supervivientes de A | Todo lo cambiado, todos los supervivientes de A y, por primera vez, el resto de `src-tauri`, `verifier`, `mobile` e `ios` |
| C (`0a1588e5`) | B más los cierres de los supervivientes de B | 583 mutantes por esquema; se paró ahí para no medir dos veces lo que la fusión iba a cambiar |
| D (`e223a057`) | C más dos arreglos que solo ve Windows y la fusión de `main` (`ed9d3be6`) | Los cinco archivos de producción que cambian respecto a C (`handlers/mod.rs`, `source.rs`, `vault.rs` y `viewer.rs` de `desktop`, tocados por la fusión, y `duress.rs` de `store`), lo que quedaba de C, todos los supervivientes y los que van uno a uno: es la columna «después» |

La fusión cambia también `protocol` y `app`, de los que estos paquetes dependen. Lo heredado de B y C para archivos idénticos supone que esas dependencias se comportan igual ante las pruebas; lo sostiene que el árbol D sin mutar pasa todas las pruebas (control negativo), no una medida nueva de cada mutante heredado.

La medida de `a763a8b0` sin ningún cambio se empezó con tres copias y se perdió con un reinicio de la máquina cuando llevaba unos 750 mutantes; no se repitió. La columna «antes» es por tanto el árbol A, que ya incluye las pruebas que cierran los ocho mutantes del auditor: el estado de partida real era peor que el que muestra.

## Resultado

### Antes: árbol A

Solo `store`, `desktop` y `src-tauri/src/session*` (3096 mutantes en la lista de A; 312 quedaron sin medir de los 326 candidatos individuales, y 198 eran `cfg` ajeno).

| Árbol A: `store`, `desktop` y `src-tauri/src/session*` | Mutantes | Mueren | Se cuelgan | Abortan | Sobreviven | No compilan | Sin medir | `cfg` ajeno |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Total | 3096 | 1953 | 19 | 2 | 127 | 683 | 312 | 198 |


Por crate

| | medibles | mueren | se cuelgan | abortan | sobreviven | no compilan | sin medir | cfg ajeno |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| desktop | 1568 | 953 | 0 | 2 | 40 | 387 | 186 | 0 |
| src-tauri | 189 | 105 | 17 | 0 | 5 | 38 | 24 | 0 |
| store | 1339 | 895 | 2 | 0 | 82 | 258 | 102 | 198 |
| **Total** | 3096 | 1953 | 19 | 2 | 127 | 683 | 312 | 198 |

Por operador

| | medibles | mueren | se cuelgan | abortan | sobreviven | no compilan | sin medir | cfg ajeno |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| clause | 41 | 38 | 0 | 0 | 2 | 1 | 0 | 0 |
| cond | 145 | 132 | 7 | 0 | 6 | 0 | 0 | 27 |
| stmt | 319 | 281 | 2 | 0 | 21 | 15 | 0 | 11 |
| const | 85 | 47 | 0 | 0 | 12 | 0 | 26 | 20 |
| cargo-mutants | 664 | 438 | 7 | 0 | 11 | 192 | 16 | 45 |
| list | 31 | 20 | 0 | 0 | 0 | 0 | 11 | 0 |
| str | 747 | 561 | 0 | 0 | 56 | 7 | 123 | 31 |
| serde | 102 | 14 | 0 | 0 | 0 | 0 | 88 | 0 |
| letelse | 27 | 8 | 0 | 0 | 4 | 15 | 0 | 0 |
| tail | 296 | 52 | 1 | 0 | 7 | 236 | 0 | 35 |
| arm | 428 | 276 | 0 | 2 | 5 | 97 | 48 | 7 |
| let | 207 | 83 | 2 | 0 | 3 | 119 | 0 | 22 |
| jump | 4 | 3 | 0 | 0 | 0 | 1 | 0 | 0 |
| **Total** | 3096 | 1953 | 19 | 2 | 127 | 683 | 312 | 198 |


### Después: árbol D

| Árbol D | Mutantes | Mueren | Se cuelgan | Abortan | Sobreviven | No compilan | Sin medir | `cfg` ajeno |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Total | 5352 | 2830 | 21 | 6 | 318 | 1027 | 1150 | 307 |


Por crate

| | medibles | mueren | se cuelgan | abortan | sobreviven | no compilan | sin medir | cfg ajeno |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| desktop | 2104 | 1126 | 0 | 2 | 32 | 483 | 461 | 0 |
| ios | 56 | 30 | 0 | 4 | 0 | 9 | 13 | 0 |
| mobile | 28 | 0 | 0 | 0 | 14 | 3 | 11 | 0 |
| src-tauri | 1092 | 615 | 17 | 0 | 154 | 144 | 162 | 34 |
| store | 1954 | 1009 | 4 | 0 | 115 | 348 | 478 | 273 |
| verifier | 118 | 50 | 0 | 0 | 3 | 40 | 25 | 0 |
| **Total** | 5352 | 2830 | 21 | 6 | 318 | 1027 | 1150 | 307 |

Por operador

| | medibles | mueren | se cuelgan | abortan | sobreviven | no compilan | sin medir | cfg ajeno |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| clause | 53 | 47 | 0 | 2 | 1 | 3 | 0 | 0 |
| cond | 181 | 158 | 7 | 2 | 14 | 0 | 0 | 29 |
| stmt | 380 | 322 | 2 | 0 | 38 | 18 | 0 | 15 |
| const | 90 | 73 | 0 | 0 | 17 | 0 | 0 | 20 |
| cargo-mutants | 845 | 565 | 8 | 0 | 40 | 232 | 0 | 47 |
| list | 36 | 25 | 0 | 0 | 2 | 9 | 0 | 0 |
| str | 1023 | 901 | 0 | 0 | 112 | 10 | 0 | 40 |
| serde | 115 | 113 | 0 | 0 | 0 | 2 | 0 | 0 |
| letelse | 34 | 8 | 0 | 0 | 6 | 20 | 0 | 0 |
| tail | 382 | 81 | 1 | 0 | 18 | 282 | 0 | 37 |
| arm | 535 | 370 | 0 | 2 | 8 | 155 | 0 | 7 |
| let | 279 | 102 | 2 | 0 | 16 | 159 | 0 | 26 |
| jump | 4 | 3 | 0 | 0 | 0 | 1 | 0 | 0 |
| affix | 12 | 4 | 0 | 0 | 2 | 6 | 0 | 4 |
| bound | 6 | 5 | 1 | 0 | 0 | 0 | 0 | 1 |
| callint | 17 | 11 | 0 | 0 | 6 | 0 | 0 | 0 |
| chain | 1150 | 68 | 0 | 1 | 33 | 1048 | 0 | 66 |
| order | 182 | 38 | 0 | 0 | 35 | 109 | 0 | 15 |
| unit | 28 | 4 | 0 | 0 | 3 | 21 | 0 | 0 |
| **Total** | 5352 | 2898 | 21 | 7 | 351 | 2075 | 0 | 307 |


«Se cuelgan» y «abortan» son mutantes que las pruebas no dejan pasar: los primeros no terminan y los segundos matan el proceso de pruebas. Se listan abajo.

### Mutantes que se cuelgan o abortan

| Resultado | Lugar | Cantidad | Evidencia |
|---|---|---:|---|
| Se cuelgan (`PLAZO`) | `src-tauri/src/session/hold.rs` | 17 | Variantes de `catch_up`, `leave`, contadores y cierres; el binario `sealedlines` agotó el plazo. |
| Se cuelgan (`PLAZO`) | `crates/store/src/duress/wipe.rs` | 4 | Mutaciones del bloque y del límite del sobrescrito; `sealedlines_store` agotó el plazo con tope de 4 GiB. |
| Abortan (`ERROR`) | `crates/ios/src/lib.rs` | 4 | Tres variantes de la guarda de `bytes` en la línea 52 provocan el panic no desenrollable de Rust por tamaño de slice inválido. La cuarta, en `answer.is_null()` (línea 141), termina con código distinto de cero después de `answer_with_a_nul_byte_is_the_internal_rejection`; el log capturado no contiene una aserción fallida y no permite atribuirle una causa. |
| Abortan (`ERROR`) | `crates/desktop/src/failure.rs` | 2 | Variantes de `error.into()` en las líneas 157 y 180; recursión que desborda la pila del proceso de tests. |
| Abortan (`ERROR`) | `crates/store/src/duress/wipe.rs` | 1 | `4340a54be153` quita `saturating_sub` del borrado y escribe hasta el límite protegido de 4 GiB; el proceso termina por `SIGXFSZ`. No se repitió ni se elevó el límite. |



## Qué se hizo con los supervivientes

### Pruebas nuevas o endurecidas

Por paquete, lo que ahora tiene prueba y antes no fallaba con nada:

**`store`**

- **Borrado (`duress/wipe.rs`).** El reparto de las entradas de la carpeta pasa a una función que recibe las entradas (`StoreFiles::gather`) y la destrucción a otra que recibe lo listado (`destroy_found`): así se prueban sin disco una entrada que no se deja leer, una de la que no se sabe qué es y una segunda mirada con entradas sin leer, que con el sistema de archivos real no se pueden provocar. Con disco: cada paso que falla consta con su nombre y en su orden (`path`, `enumerate`, `inspect`, `lock`, `overwrite`, `remove`, `dir_sync`), un enlace se retira sin tocar su destino ni intentar sobrescribirlo, una carpeta vacía con un nombre del almacén se retira también cuando la carpeta de datos no se deja listar, una carpeta de datos vacía no recibe un archivo de bloqueo, y el sobrescrito deja ceros en todo el archivo para un byte, un bloque justo y un bloque y un byte.
- **Expedientes y salidas (`vault/cases.rs`, `vault/outbox.rs`, `vault/schema.rs`).** Cada fallo del motor que se puede provocar desde la propia conexión dice su paso: sin tabla, con una transacción ya abierta, con otra conexión leyendo (que deja escribir y no confirmar), con un disparador que rechaza la fila, con una fila que no se deja leer. Además: la misma instantánea sobre una fila con otra revisión es una escritura obsoleta, un fallo del motor al leer no es «no está», un estado guardado bajo otro recibo o con una revisión negativa no se entrega, marcar una salida que nunca se reservó falla, y la identidad anota el primer esquema.
- **Abrir y crear (`vault/open.rs`, `vault/create.rs`, `vault/lockfile.rs`).** La comprobación silenciosa de una frase no sigue un enlace; un archivo que el motor no puede abrir consta como tal; crear sobre un almacén abierto en otra sesión dice que existe; una creación que no termina retira el archivo y después la marca, y si no puede retirar el archivo lo dice y conserva la marca; los restos de una creación interrumpida se retiran con su diario; un bloqueo que no es un archivo o no se deja abrir dice cuál de las dos cosas.
- **Guarda, puerta, privacidad y reloj.** La clave del registro sin frase tiene la forma que SQLCipher toma sin derivar y no se repite; su temporal lleva el nombre del registro; la puerta entrega el almacén del modo que se le pide; olvidar la carpeta la retira solo si está vacía; una carpeta que no se deja crear o reservar consta con su paso; el reloj de pared es el del sistema y el cronómetro cuenta.

**`desktop`**

- **Motivos y palabras.** Una tabla escrita a mano da, para cada error del dominio, del almacén, de los códigos, del importador, de los casos de uso, de la coacción y del ejemplo, la clave que recibe la interfaz, el código del diagnóstico y la ayuda (67 filas). Otra, la palabra de cada perfil, orden de fechas, estado de cotejo, estado de petición, posición anterior, advertencia y clase de vista.
- **Vistas de consentimiento.** Salir de la vista de una petición (lista, expediente, otro destinatario, descartar, importar) la retira y su identificador no concede nada; lo que no cambia de pantalla la conserva. Pedir otro tramo u otra vista retira la de la entrega inicial. Conceder lo que dejaría todo el tramo visible sin confirmarlo se rechaza antes de abrir el diálogo, y la vista que caduca con el diálogo abierto no concede nada.
- **Sesión.** La actividad aplaza el bloqueo por inactividad; la respuesta que llega tras el plazo encuentra la sesión cerrada sin que nadie haya sondeado; cerrar la sesión o volver a la lista olvidan qué expediente estaba abierto; la respuesta a una pregunta que otra acción retiró no vale para la pregunta nueva.
- **Avisos, páginas y constancia.** Cada aviso que antes no se afirmaba (códigos mostrados y retirados, lector abierto, lectura completa, expediente borrado, archivo pendiente, ampliación verificada con su posición, frase de coacción guardada y quitada) y cada evento que antes no se exigía (`session.select_mode`, `import.started` con su resultado, `import.review_page`, `exchange.dialog_cancelled`, `request.cancelled`, `request.reactivated`, `consent.ticket_issued` por clase, los cinco del ejemplo).
- **Lector de códigos.** Una imagen con una trama buena y otra ajena enseña el progreso junto al rechazo; reabrir el lector empieza de cero sobre la pantalla que había; si entonces el almacén no deja comprobar el expediente, el lector abierto sigue como estaba.
- **Borrado sin terminar.** El de un modo que falla dos veces sigue siendo de ese modo; con los de los dos modos pendientes, borrar bien el último que falló no lo salda; el de todo salda el de un modo. Quitar la frase de coacción la deja sin efecto.

**`src-tauri`**

- Los pasos de la vigilancia de logind y la vía de la sesión se afirman con su palabra escrita, no con la función que la devuelve. El logind de pega solo concede el retraso si se le pide «sleep» y «delay», como el de verdad. Una vigilancia normal no deja `session.sleep_delay_unavailable`.
- La plataforma del arranque es una de las seis para las que se compila; el permiso de cámara concedido consta con su clase; cada diálogo ofrece las extensiones de su clase y el de guardar lleva el nombre del producto.
- Los fallos que sobreviven a una revocación se afirman por su motivo y su código, no por `is_some()`.

**`verifier`**

- Una imagen de la cámara se contesta con el JSON del contrato, también por la sesión del proceso (las dos funciones no tenían ninguna prueba propia: las ejercían solo `ios` y `mobile`).

### Código que se quitó porque no decidía nada

| Dónde | Qué se quitó | Por qué no decidía |
|---|---|---|
| `desktop/session.rs` | `require_open()` en `store`, `issuing`, `viewer_exchange` y `any_store` | A ellos solo se llega desde una acción (`admit`) o desde la respuesta a un diálogo (`answer`), que ya miraron la inactividad; sin almacén contestan «bloqueado» igual. La guarda queda en dos sitios, como dice `handlers/guard.rs` |
| `desktop/handlers/codes.rs` | `require_open()`, fijar el expediente y retirar la vista en `show_codes` | Su único llamante abre antes el expediente, que hace las tres cosas |
| `desktop/handlers/import.rs` | Retirar la vista en `mark_barrier` y `set_date_order`; la cláusula del almacén abierto en `can_import` | Con la conversación en revisión no puede haber vista a la espera (exige el borrador aceptado, y aceptar consume la conversación). `can_import` solo se proyecta en la lista, que exige el almacén |
| `desktop/handlers/source.rs` | `in_time` al denegar | La vista se acaba de canjear a tiempo y nada se pregunta entre medias |
| `store/duress.rs` | `remove_file` antes de reponer el registro de guarda, y el `return` | El registro nuevo se renombra encima de lo que hubiera; el `return` se sustituye por `if`/`else` |
| `store/duress/wipe.rs` | `residue = true` cuando queda contenido vivo | El resultado mira antes `live` |
| `store/files.rs` | `drop(file)` antes de retirar el archivo a medias | Código solo de Unix, donde se retira igual con el archivo abierto |
| `src-tauri/session/hold.rs` | `Hold::close` y su llamada desde `Hold::revoke` | El `Drop` del `Hold` hace lo mismo (0045, «Auditoría 13») |

Y un cambio de forma para que una llamada no pueda borrarse sin efecto: el orden «el almacén primero» del borrado deja de ser una sentencia suelta y pasa a ser la lista que recorre el bucle (`Found::files_store_first`).

### Supervivientes que se justifican

Clases:
- EQ  equivalente de verdad (mismo comportamiento para toda entrada)
- DUR durabilidad (sync): solo observable cortando la corriente
- INA inalcanzable sin inyectar fallos en el motor o sin una carrera con otro proceso
- QUITADO  código retirado

store/duress/wipe.rs
- 49 `file.sync_all()` → Ok: DUR
- 94 `drop(lock)` (ahora en destroy_found): EQ en Unix, el bloqueo se suelta igual al volver; el orden frente a sincronizar la carpeta no se observa
- 121 `Ok(None)` → Ok(default): EQ (None es el valor por omisión)
- 37 O_NOFOLLOW, 43 const: MATADOS (overwriting_*)
- residue=true en Live: QUITADO
store/vault/cases.rs
- 188 `return Ok(Vec::new())` → Ok(default): EQ
- 96 write_case paso: ya probado;
store/vault/open.rs
- 21-22 frase > i32::MAX bytes: INA (la política de frases acota la longitud muy por debajo)
- 30 `status == SQLITE_OK` → true: INA (sqlite3_key no falla con una conexión viva)
- 177 cipher_version vacío: INA (el motor enlazado es SQLCipher; haría falta otro motor)
store/vault/error.rs
- record_engine (295-297) sin cobertura: INA, misma causa (solo lo llama require_cipher)
store/vault/outbox.rs
- 102 `?2` → `?`: EQ (un parámetro anónimo toma el índice siguiente, 2)
- 139 `query_map` falla: INA (ligar un texto a una sentencia ya preparada no falla)
store/vault/schema.rs
- 89/90 create_schema (CREATE/set_version fallan), 93 create_meta, 109 version, 172 version: INA salvo create_schema por tabla existente (probado)
store/duress.rs
- 52 `[0u8;..]`→`[1u8;..]`, let→default: EQ (el búfer se sobrescribe entero con azar)
- 54 capacidades: EQ (solo reserva)
- 54 let String default: EQ
- 76 `|`→`^`: EQ (bits distintos)
- 85 `;` final del SQL: EQ
- 88 `connection.close()` → Ok: no observable (cerrar al soltar hace lo mismo; el error de cierre solo se da con sentencias vivas)
- 108 sync_all: DUR
- 129 remove_file: QUITADO; 131 return: reescrito como if/else
store/files.rs
- 27 const 1→2: EQ (lee un byte más; el límite se decide con `len > limit`)
- 51, 229 sync_all: DUR
- 90 `|`→`^`: EQ
- 250 drop(file): QUITADO
- 106-158: código cfg(windows)/otros: NO MEDIDO (el filtro lo clasificó mal; corregido)
store/vault/create.rs
- 70-72, 102, 159 sync_folder: DUR
- 161 (tres): INA sin carrera (otro proceso crea el archivo entre la comprobación y la creación exclusiva)
src-tauri/session/hold.rs
- 84 `wrapping_add(1)`→2: EQ (la cuenta solo se compara por igualdad)
desktop
- handlers/codes.rs 21 const 4→5 (cota del base64): la cota es previa a decodificar; lo que deja pasar de más lo rechaza `check_image` (más de MAX_PIXELS o longitud distinta) con el mismo `QR_IMAGE`. No observable.
- handlers/codes.rs 50, 63, 64; session.rs 186/195/203; source.rs 160; import.rs 20: QUITADO (no decidían nada)
- handlers/source.rs 164 `Ok(None)`→Ok(default): EQ
- action/payload.rs 50, 87: texto del error de deserialización de `TryFrom<String>`; solo se lee (como `Error::custom` en la 0044)
- handlers/demo.rs 63 (pantalla que no es la del ejemplo con ejemplo abierto): INA (hay ejemplo si y solo si la pantalla es la suya; ninguna acción las separa)
- handlers/demo.rs 78-81 (`VerifierAccepted`, evento `demo.verifier_accepted_tampered`): INA (exige que el verificador real acepte una copia alterada)
- failure.rs 157 `error.into()` (ERROR): muere por desbordamiento de pila (recursión): cuenta como muerto
src-tauri/session.rs 268 `<`→`<=`: EQ (0045)
src-tauri/session/hold.rs
- 155 `hold.close()`: QUITADO (el Drop hace lo mismo); `Hold::close` desaparece
- 170 `drop(gate)` en taken_if_free: no observable (solo cambia cuánto dura la puerta tomada; con ella no se espera a nadie)
- 362 `!view.locked` en reader_open: EQ mientras el núcleo no proyecte el lector con el almacén cerrado (close_everything cambia la pantalla); se conserva para no depender de esa regla
- PLAZO (238, 243, 270, 273, 302, 324, 337): cuelgues = muertos (0045)
- desktop/question.rs 115 const 1→2: EQ (cualquier incremento numera distinto)
- desktop/view/preview.rs 30 `Delivery | Retry => None`→Some: INA (`of_source` solo recibe Initial o Grant)
- desktop/view/import.rs 102 `+`→`*`, 1→0... : MATADOS por review_rows_are_numbered
T1:
- store/vault/cases.rs 201 (`query_map` falla): INA (como outbox 139); 221 `?1`→`?`: EQ; 281/316 `snapshot` (Encode): INA (la instantánea de un expediente válido no falla)
- src-tauri/lifecycle/logind.rs 209-218 own_uid y 289 (éxito de watch_bus): NO EJERCITADO, exige un bus D-Bus real (las pruebas hablan con el logind de pega por conexión directa, sin bus)
- logind.rs 386 `Some(Err(step))` vs StreamEnded: el doble no produce un cambio de propiedad ilegible (`Err(Session)`); con `StreamEnded` las dos ramas dan lo mismo
- logind.rs 101-104 Route::name: probado por la función; en el registro el campo `route` sale `[redacted]` porque diagnostics no lo admite (pendiente de integración: añadir "route" a SAFE_FIELDS)
- setup.rs run/build/install/on_window_event/local_navigation (sin cobertura): NO MEDIBLE sin ventana ni bucle de eventos de Tauri
- setup.rs 170 CloseRequested: INA (no se puede construir `CloseRequestApi` fuera de tauri)
- setup.rs 208 Runtime: INA (0045)
- desktop/handlers/codes.rs 21 (cond→false, 3→2, 4→5): cota previa (ver arriba)
- desktop/session.rs 160 require_open en store(): QUITADO
- src-tauri/lifecycle.rs 65 `_ => POWER_MONITOR`: INA (las siete variantes de rightkit_power::Event 0.2.0 están en el match; el comodín es para una futura)
- src-tauri/session/hold.rs 86 `self.revocations`→0 en Gate::revoke: EQ en efecto (quien revoca cierra siempre: con la cuenta atrasada su Drop se pone al día y cierra igual)
- verifier/session.rs 165 (width/height negativos → 0): EQ (0 < MIN_SIDE: `check_image` lo rechaza con el mismo aviso)
- ios/lib.rs 141 `answer.is_null()`→true y 147 (liberar la respuesta): fuga de memoria, no observable sin instrumentar el asignador (0046)
- ios/lib.rs 52 (ERROR): el proceso de pruebas muere por desreferenciar nulo: cuenta como muerto
- mobile/lib.rs (todo, sin cobertura): entradas JNI, exigen una JVM: las ejercen las pruebas de Android, no `cargo test`. NO MEDIDO.
- src-tauri ipc.rs (órdenes `dispatch`, `report_ui_error`, `notify`, `announce_lock`), watchdog.rs (bucle y `watch_power`), main.rs, dialogs.rs 44/49 (abrir el diálogo nativo): exigen ventana, AppHandle o pantalla. NO MEDIBLE sin ventana.
- store/vault/open.rs 45, 143 `|`→`^` (banderas de apertura): EQ; 163/172/179 pasos `key`/`cipher_version` y 286 `pragmas`: INA (el motor enlazado no falla ahí)
T3 (los que van uno a uno, medidos por primera vez):
- desktop/action/payload.rs 236/281/306 `#[serde(default)]` sobre `Option`: QUITADO (serde ya da None a un Option ausente)
- desktop/controller.rs 188 `self.focus = Focus::default()`: MATADO (locking_drops_the_view_that_awaited_a_decision)
- desktop/handlers/vault.rs 23 SHORT_ID: MATADO (labels)
- desktop/view/text.rs 12/253 MEBIBYTE: MATADO (refusal_of_an_oversized_conversation…)
- desktop/session.rs 23 NO_MODE_TOKEN "none": INA (los cinco eventos que llevan `mode` exigen un almacén abierto o un modo recién elegido; sin modo no se emite ninguno)
- verifier/session.rs 18 FILE_LIMIT +1→+2: EQ en efecto (lee un byte más; el exceso lo rechaza el dominio con `len > DELIVERY_LIMIT`), como store/files.rs 27
- store/duress/wipe.rs 12 WIPE_BLOCK_BYTES (64→63/65, 1024→1023/1025, *→+): EQ (tamaño del bloque de ceros: el archivo queda a cero entero con cualquier bloque > 0). `*`→`/` (bloque 0) se cuelga: muerto
- store SQL: `?1`/`?2` final → `?` (cases.rs 15, 18, 221; outbox.rs 10, 102): EQ (un parámetro anónimo toma el índice siguiente); `;` final (open.rs 16, schema.rs 54/56/57, duress.rs 85): EQ
- store/vault/open.rs 189 WRONG_KEY_EVIDENCE: MATADO (log_refusal_presented_as_a_wrong_phrase…)
- store/vault/schema.rs 36/37 "outbox": MATADO (log_migration_that_fails_at_the_outbox…); 50 MARKER: MATADO (created_store_carries_the_written_marker)
- src-tauri/lifecycle/logind.rs 11-15, 24, 25 (nombres de logind, autor y motivo del retraso): MATADOS (el logind de pega exige los nombres escritos)
- logind.rs 212-218 (own_uid: nombres del bus): NO EJERCITADO, exige bus real
- src-tauri/lifecycle.rs 21-91 (sin cobertura): exigen AppHandle y rightkit_power real. NO MEDIBLE
- src-tauri/setup.rs 77 (lista de órdenes), 81, 84, 87: exigen la aplicación de Tauri en marcha. NO MEDIBLE
T4 (operadores order, callint, unit, affix, bound):
MATADOS con prueba nueva:
- desktop payload.rs 83/84 (OutputName), codes.rs 131 (lector antes que imagen), source.rs 112 (cancelar antes que caducar), store wipe.rs 247 (starts_with), open.rs 21 (bytes de la frase), 98/107 (not_regular, unfinished, empty), 229 (carpeta antes que existe), 263/264 (versión, identidad, migración), schema.rs 135 (marca antes que modo), cases.rs 161 (id antes que revisión), logind.rs 141/146 (orden de vías), revoke.rs 49/52/55 (plazos escritos)
EQ / INA / DUR / CFG:
- desktop codes.rs 21 unit: EQ (base64 es ASCII; lo que no lo es falla al decodificar con el mismo rechazo)
- desktop demo.rs 61 order: EQ (las dos comprobaciones dan el mismo rechazo `no_demo`)
- desktop mod.rs 319 order (classify / any_store): INA (a `open_exchange` se llega con el almacén abierto: lo exigen la guarda y la respuesta al diálogo)
- desktop vault.rs 59 y 152 order (frente a `no_mode`): INA (no hay almacén abierto sin modo)
- desktop viewer.rs 42 first→last: EQ (una concesión añade una posición como mucho)
- desktop view/import.rs 106 unit (x2): EQ (un prefijo es más corto en bytes si y solo si lo es en letras)
- store duress.rs 113, 115; files.rs 48; create.rs 101, 159 (x2): DUR (orden entre escribir y sincronizar)
- store privacy/mod.rs 47; create.rs 157 (x2), 160; lockfile.rs 62, 69; open.rs 67, 116: CFG (la sentencia vecina es `#[cfg(windows)]`: en macOS el intercambio deja el mismo código)
- store cases.rs 80: INA (una revisión mayor que i64::MAX no sale de un expediente real); 184: INA (preparar la sentencia no falla)
- store create.rs 150: EQ salvo fallo de E/S (se retiran los dos archivos en cualquier orden)
- store open.rs 40: EQ en resultado (abrir en solo lectura antes de mirar el enlace no cambia la respuesta ni el archivo)
- store open.rs 161 (x2): INA (el motor enlazado no falla ahí)
- store open.rs 233: INA sin carrera (si el bloqueo falla tras crear el archivo, `unfinished` lo retira al soltarse: queda lo mismo)
- store open.rs 239: INA (la migración de un almacén recién creado no falla sin inyectar fallos)
- store outbox.rs 27: EQ (dentro de la transacción: si la comprobación rechaza, el INSERT OR IGNORE se revierte)
- store schema.rs 45 find→rfind: EQ (números de esquema únicos); 87, 90: EQ salvo fallo del motor (tres sentencias independientes en una transacción); 160 (x2): EQ (transacción vacía que se revierte)
- src-tauri logind.rs 209: exige bus real; 329 (x2), 333: EQ salvo dos suscripciones fallando a la vez
- src-tauri revoke.rs 76 SLEEP_POLL (x3): solo cambia cada cuánto se mira; ninguna prueba puede fallar por ello sin medir tiempos
- src-tauri watchdog.rs 20 WATCH_INTERVAL (x3): NO MEDIBLE (hilo del vigilante, exige AppHandle)
- store wipe.rs 43 `>`→`>=` (PLAZO): muerto

La remedición individual de los 15 estados `SINRECOMPILAR` de `t5.esq.jsonl` terminó en el árbol D: 14 sobreviven y uno muere. Sobreviven las cotas y transformaciones de `handlers/codes.rs` que luego rechaza `check_image`, los dos órdenes de `handlers/vault.rs` con modos incompatibles, y los mutantes de `handlers/demo.rs` ya explicados arriba (ejemplo ausente o verificador que acepte datos alterados). Muere `handlers/codes.rs:131` al mover la decodificación antes de comprobar que hay lector. No queda ningún estado `SINRECOMPILAR` en esa tanda.


## Lo que no se midió

- **307 mutantes de código que macOS no compila** se mantienen como `cfg` ajeno: 273 en `crates/store` y 34 en `src-tauri`. No se extrapola el resultado macOS a Windows/Linux.
- **88 supervivientes sin cobertura** se conservan como tales, no como muertos: 14 entradas JNI de `mobile` requieren JVM; 5 rutas de error de `store` carecen de prueba que las alcance; y 69 casos de `src-tauri` requieren ventana/AppHandle, diálogo nativo, ciclo de eventos o `rightkit_power` real. El detalle por archivo está en `planning/mutacion/rustB13/JUSTIFICADOS.md`.
- En el árbol A, de los 326 candidatos de medición individual se ejecutaron 14; quedan 312 sin medir, además de 198 mutantes `cfg` ajeno.
- La prueba de 50.000 cruces de `src-tauri/session` sigue fuera de la medida porque no da un resultado reproducible para los mutantes; está documentada en el método.


## Los hallazgos de la auditoría, uno a uno

### Bloqueantes

| # | Cierre |
|---|---|
| B1 | Las pruebas de la fila 24 de la 0045 llaman a `revoke_unannounced` con `suspend` y `session_end` y una acción real detenida con el controlador tomado; exigen `Locked` tras la espera y `session.revoke_pending` escrito por producción al agotar el plazo. El contraste (`session_lock` responde `Busy` sin esperar) tiene su prueba. El mutante A muere |
| B2 | La clausura `revoke` del logind de pega avisa y espera permiso: la prueba afirma el retraso tomado en ese instante y suelto después. El mutante B muere (tres pruebas) |
| B3 | La prueba de los cruces barre el desfase en los dos hilos, clasifica cada vuelta y exige las tres clases (antes de poner al día, `leave` negado, controlador libre). Pasa de 200 000 a 50 000 vueltas, porque con las tres clases dándose tardaba 809 s bajo carga. La 0045 deja de apoyar R3 en ella: dice que no lo mide |
| B4 | Una prueba por rechazo de apertura, con resultado, motivo del evento y archivo intacto; el enlace apunta a un almacén válido. Modos de archivo en Unix para la carpeta, el almacén, el bloqueo, la guarda y el archivo publicado. La fecha de la guarda se pone en el pasado y avanza. Los mutantes C a G mueren |
| B5 | Las dos pruebas que buscaban un marcador en claro dentro de SQLCipher comparan la sal y las páginas del archivo; la del bloqueo que no se deja abrir verifica su premisa y exige `vault.wipe_failed` con `step == "lock"` |
| B6 | Las once pruebas de privacidad buscan la clave suelta y el nombre `Debug` de la variante, y exigen que haya eventos. Un motivo filtrado por un campo admitido o por el mensaje las hace fallar |
| B7 | `LockFirst`, `WrongPreview` y `ReviewDelivery` tienen prueba; los `is_some()` que eran única aserción llevan motivo o código; los dos comentarios dicen que cerrar el lector no lee el almacén y abrirlo sí. El mutante H muere |
| B8 | `crates/desktop/clippy.toml` lleva `disallowed-types` y `std::thread::sleep`, y la prueba de la configuración exige a `desktop` lo mismo que a `protocol` y `app`. `uuid::Uuid::new_v4` no se prohíbe para exceptuarlo: se corrige la 0031, que dice ahora qué sostiene la medida (`desktop` no puede abrir otro azar que `uuid`) y qué es una convención (que solo lo llame `ids.rs`) |

### Menores

| # | Cierre |
|---|---|
| 1 | El `try_lock` de la revocación está en `hold.rs` (`Hold::taken_if_free`); `recovered` construye el `Hold` antes de cerrar y anotar |
| 2 | La revocación sobre un candado envenenado pasa por `recovered` y anota `ipc.controller_poisoned`; la prueba lo comprueba con cada uno de los tres en cabeza. Es un cambio observable (abajo) |
| 3 | Anotado en el apartado 4 de la 0045, sin corregir |
| 4 | El cruce 14 cuenta que el diálogo se abrió una vez |
| 5 | Las tres pruebas de ocho vueltas exigen al menos un cruce de cada clase y siguen hasta 64 vueltas si falta alguno |
| 6 | Las pruebas del borrado sin completar afirman `[Busy]` tras armar la trampa, y el fallo por su motivo y su código |
| 7 | Las negaciones por `try_recv` pasan a un orden observable o a un margen acotado |
| 8 | Pruebas del aviso de suspensión ilegible, de la sesión que deja de ser la activa, de la suscripción que falla y de las tres vías con sesiones distintas |
| 9 | La prueba que llamaba al bus real se sustituye por dos deterministas sobre `watch_bus` |
| 10 | Los comentarios dicen cuántos eventos hay; la prueba de sesión fija los nombres de los suyos |
| 11 | `start_error_token` probado para `Setup`, `Json` y las variantes sin texto. `Runtime` no (abajo) |
| 12 | Apoyo compartido (`import`, `pausing`, `SOON`, acciones de `session::tests`) |
| 13, 14 | Comentarios de `finish_export` y `or_leave_review` corregidos |
| 15 | `ScanCancel` sin lector abierto no anuncia nada (cambio observable) |
| 16 | `Demo` sobre un almacén abierto conserva el aviso de cierre (cambio observable). `SelectMode` y `Demo` siguen descartando el borrador sin `FinishDraft`: lo fija V22, y queda explicado en `guard.rs` |
| 17 | `SetDuress` y `ClearDuress` con el almacén cerrado no dejan `session.guard_denied` (cambio observable) |
| 18 | El comentario de `DialogLabel` dice solo lo cierto; no se acotan cargas nuevas, que cambiaría el contrato IPC |
| 19 | El `match asked` duplicado pasa a `Controller::destination_or_back`. Los nombres de eventos no cambian. Los códigos `UI_*` repartidos entre `app` y `failure.rs` siguen así: unificarlos toca `app`, que no es de este trabajo |
| 20 | Los trece conjuntos cerrados y los fallos de importación salen de una macro con `match` sin comodín |
| 21, 22 | Aserciones débiles endurecidas y errores que el apoyo tragaba convertidos en fallos |
| 23 | Las pruebas restauran permisos antes de afirmar. `Wipe` y `WipeResidue` por fallo de E/S siguen sin ejercerse en Windows, y se dice en el código |
| 24 | El bucle afirma su cuenta; la prueba que ejercitaba SQLite se sustituye por una de producción; la de enlaces en Windows falla en CI si no puede crearlos; el corte del proceso tiene plazo; `is_taken` tiene pruebas |

## Cambios de comportamiento observables

1. `SetDuress` y `ClearDuress` con el almacén cerrado ya no dejan `session.guard_denied` (menor 17).
2. `ScanCancel` sin lector abierto no pone el aviso `scan_cancelled` (menor 15).
3. `Demo` sobre un almacén abierto conserva el aviso de cierre en vez de `demo_started` (menor 16).
4. Si lo primero que encuentra un candado envenenado es una revocación, consta `ipc.controller_poisoned` además de `session.revoke_after_poison` (menor 2).
5. Con el almacén cerrado, las acciones que llegan a un puerto de intercambio o a `show_codes` sin pasar por la guarda (no hay ninguna hoy) contestarían «bloqueado» sin el evento `session.guard_denied`. No es observable con las acciones que existen.

Ningún formato, ejemplo, esquema, texto visible ni nombre, nivel o campo de evento cambia. El contrato IPC y sus doradas no cambian.

## Lo que salió mal en la medida

- **Un mutante escribió sin fin.** Quitar `remaining = remaining.saturating_sub(…)` del sobrescrito del borrado (`duress/wipe.rs`) hace que se escriban ceros indefinidamente. En el árbol A ese mutante corrió hasta su plazo de 600 s sobre un archivo de la carpeta temporal del sistema (`$TMPDIR/.tmp*/`), y en el B corrió 369 s hasta que la escritura falló. No había tope de tamaño. Desde entonces todo lo que lanza pruebas lleva `ulimit -f 4194304` y `RLIMIT_FSIZE` de 4 GiB, y el plazo de `store` baja a 300 s; con el tope, ese mutante aborta al llegar a 4 GiB. Al terminar no queda ningún archivo de más de 1 GiB en la copia de medida, el worktree ni la carpeta temporal.
- **Un módulo de pruebas confirmado sin declarar.** `tests/left_behind.rs` de `desktop` se confirmó sin su `mod`; lo delató el árbol B, donde los mutantes que debía matar seguían vivos. Al declararlo, una de sus pruebas fallaba (afirmaba una retirada que no puede ocurrir) y se corrigió. Se comprobó después que los once módulos de prueba nuevos se compilan y cuántas pruebas aporta cada uno.
- **Dos descuidos que solo ve Windows.** Una variable y un ayudante de pruebas usados solo bajo `cfg(unix)`; los encontró `scripts/windows-lint.sh`.
- **Artefactos ausentes en el primer intento de `chain`.** De 1.150 variantes, 89 fallaron al no encontrar `artifacts/SBOM.cdx.json` y 69 al no encontrar `artifacts/THIRD_PARTY_LICENSES.txt` en los árboles aislados; otros ocho agotaron el plazo durante compilaciones frías. Se copiaron los dos artefactos al scratch y se repitieron solo esos 166 casos: 133 no compilaron, 14 murieron y 19 sobrevivieron, sin error ni plazo. La tabla final usa esos resultados repetidos. El único `ERROR` conservado es el `SIGXFSZ` descrito arriba.

## Alternativas descartadas

- **Cerrar solo los ocho mutantes del auditor.** Es lo que no convergió en el otro grupo de crates.
- **Medir `a763a8b0` entero antes de tocar nada.** Se empezó y se perdió con el reinicio; repetirlo en serie costaba otras cinco horas para una cifra que no cambia qué hay que arreglar.
- **Inyectar fallos en el motor** (un `sqlite3_vfs` de pruebas) para matar las etiquetas de paso que quedan. Añade una pieza de pruebas con `unsafe` para comprobar una palabra del diagnóstico; se prefiere decir cuáles son.
- **Pasar los identificadores de `desktop` por el puerto de azar** para poder prohibir `uuid`: los haría falibles (0033).
- **Marcar como muertos los mutantes sin cobertura de `ipc.rs`, `watchdog.rs` y `setup.rs`** porque «los cubre la aplicación». No hay prueba que lo sostenga: constan como no medibles sin ventana.

## Consecuencias

- `store` pasa de 176 a 262 pruebas, `desktop` de 314 a 384 (más 51 de integración), `sealedlines` de 129 a 138 y `verifier` de 27 a 28.
- `handlers/guard.rs` y la 0045 dicen lo que el código hace tras quitar las comprobaciones repetidas.
- `ajv` pasa a 8.21.0 en la raíz y en `verify/` (commit aparte): se publicó el mismo día y el control lo exige. Trae `fast-deep-equal` 3.1.5. Quien integra puede retenerlo: no forma parte de este cierre.

## Pruebas

- `sh scripts/check.sh` en el árbol D: **código 0** (`planning/mutacion/rustB13/check-5.log`). Incluye formato Rust, Clippy bloqueado, pruebas del workspace y compilación bloqueada; también pasaron lint, tipos y pruebas UI. `cargo audit` informó cero vulnerabilidades y `cargo machete` cero dependencias sin uso.
- Control negativo previo a la mutación, `control_negativo.sh` / registro `control-t5.log`: las pruebas `--locked` de `sealedlines-store`, `sealedlines-desktop`, `sealedlines-verifier`, `sealedlines-mobile`, `sealedlines-ios` y `sealedlines` terminaron con código 0.
- La tanda de los 15 mutantes individuales: `ulimit -f 4194304; gtimeout 10800s python3 planning/mutacion/rustB13/uno.py <lista-con-offsets> <resultados> <worker>`; 15/15 filas, sin timeout del runner. Resultados: 14 `SOBREVIVE`, 1 `MUERE`. El log y los JSONL son evidencia local de `planning/mutacion/rustB13/`, fuera de Git.
- La tanda `chain`: 1.150/1.150 filas, resultado final 1.048 `NOCOMPILA`, 68 `MUERE`, 33 `SOBREVIVE` y 1 aborto protegido `SIGXFSZ`. Los 166 errores/plazos del primer intento se repitieron sin error ni plazo. Evidencia local: `planning/mutacion/rustB13/t5-chain-uno.jsonl`, `medida-t5-chain-uno.log`, `t5-chain-retry.jsonl` y `medida-t5-chain-retry.log`, fuera de Git.
- Las cuentas de los operadores restantes proceden de `tablas.py` sobre `t1-lista`/`t1-nomedido`/resultados heredados y `t5-todo-lista`/`t5-todo-nomedido`/resultados heredados, de esquema y uno a uno. Para `chain`, se sustituyen por id los 166 estados iniciales `ERROR`/`PLAZO` por las filas validadas de `t5-chain-retry.jsonl`; el aborto protegido restante se conserva.
