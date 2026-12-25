# 0044 · Los rechazos se miden por mutación, no por cobertura

Fecha: 24 de diciembre de 2026. Corregida el 25 de diciembre de 2026, tras la undécima auditoría: ver «Corrección».

## Contexto

La décima auditoría de Rust (A: `protocol`, `qr`, `diagnostics` y `app`; solo lectura, sobre `7a80d607`) no encontró defectos funcionales. Dio 9,5 en arquitectura y 9 en código, con un bloqueante y nueve menores.

El bloqueante: comprobaciones de integridad y rechazos que se podían **borrar** sin que fallara ninguna prueba. El auditor quitó veintitrés; diecinueve sobrevivieron. La decisión 0042 había afirmado que cada rechazo alcanzable tenía su prueba, y lo respaldaba con cobertura por regiones.

Es la cuarta auditoría seguida que encuentra rechazos sin prueba, cada vez con una técnica más fina: primero por lectura, después por líneas sin ejecutar, después por regiones, ahora por cláusulas. El patrón dice que el fallo no estaba en las listas, sino en el criterio de cierre: cada ronda cerraba lo que la técnica anterior sabía ver.

## Corrección (undécima auditoría)

La undécima auditoría (A, sobre `7acae2df`) dio 10 en arquitectura y 9 en código. Aplicó a mano 87 mutaciones del tipo que esta decisión declara como criterio, borrado de cláusulas y de sentencias, y 35 sobrevivieron. Además vio a `cargo-mutants` dar por muerto un mutante que sobrevive. Esta decisión afirmaba ocho supervivientes y «cada regla se prueba ahora donde vive». Las dos frases decían más de lo medido.

### Qué falló en la medida anterior

**El recuento era el de una herramienta, no el del criterio.** Los ocho supervivientes eran los de los operadores de `cargo-mutants`: cambiar un operador, sustituir el cuerpo de una función, quitar una rama de un `match`. La sección 1 fija otro criterio, que una mutación de cada rechazo haga fallar una prueba, y para eso solo se habían hecho 27 borrados a mano, los de la tabla del auditor anterior. Era una muestra y se presentó junto a la cifra de la herramienta como si fuera el alcance entero. Con los operadores que faltaban aplicados a los cuatro crates, la primera pasada completa (`134c8a4e`, ya con las cuatro filas y los ocho menores de la auditoría cerrados) dejó 149 supervivientes: los mismos ocho de la herramienta y 141 más.

**Un `target` compartido hace que cargo no recompile.** El falso muerto del auditor tiene esta causa, reproducida aquí:

- cargo identifica cada crate del espacio de trabajo por su ruta relativa a la raíz, y decide si recompila comparando la hora de cada archivo con la de la última compilación. Dos copias del árbol que comparten directorio `target` comparten por tanto las huellas.
- `cargo-mutants --jobs 2` trabaja sobre dos copias. Si `CARGO_TARGET_DIR` es una ruta relativa (el auditor usó `../target-mut`) o absoluta, las dos copias escriben en el mismo `target`. Cuando una copia compila su mutante después de que la otra haya escrito el suyo, la segunda encuentra una compilación más reciente que su archivo, cargo la da por buena (`Fresh sealedlines-protocol`) y las pruebas se ejecutan contra el binario del mutante de la otra copia.
- Reproducción con la herramienta: los mismos tres archivos que el auditor, `--jobs 2` y `CARGO_TARGET_DIR=../…`. De los 33 mutantes que llegaron a medirse, 7 se compilaron como `Fresh`, y los 7 constan como muertos. En el registro del auditor son 46 de 111.
- Reproducción sin la herramienta, en tres pasos: dos copias del árbol y un `target` compartido; en la copia B se escribe el mutante que sobrevive (`||` por `&&` en `source/delivery.rs:157`); en la copia A se escribe después uno que muere (`!=` por `==` en la misma línea) y se compila. Al probar B, cargo dice `Fresh` y fallan 135 pruebas, las del mutante de A. Con su propio `target`, B se recompila y pasan las 393.

**Las pasadas de la décima auditoría no tenían ese defecto.** Cada copia tenía su `target`. Se han revisado los registros de sus seis pasadas (3465 mutantes): ninguno se compiló como `Fresh`. La pasada nueva, con otro ejecutor, vuelve a dar exactamente los mismos ocho supervivientes para los operadores de la herramienta. La cifra de entonces era cierta para lo que la herramienta genera; lo que no sostenía era la frase que se apoyaba en ella.

### Cómo se mide ahora

Con dos guiones propios, fuera del repositorio, que no dependen de cómo ejecute `cargo-mutants`:

- **Qué se muta.** Los mutantes de `cargo-mutants` 27.1.0 (`--list --json`: 1680) y cuatro operadores que la herramienta no tiene, sobre el código de producción de los cuatro crates:
  - `clause`: cada operando de `||` y de `&&`, sustituido por su neutro. Es borrar la cláusula.
  - `cond`: la condición de cada `if`, forzada a verdadero y a falso, y la de cada `while`, a falso. Negarla no se mide aparte: una negación muere exactamente cuando muere alguna de las dos.
  - `stmt`: cada sentencia terminada en `;` que no sea una declaración, borrada. Son los rechazos (`return Err(…)`, `comprobar(…)?`), el registro y los cambios de estado.
  - `const`: cada literal entero, más uno y menos uno, dentro de las funciones y en las constantes de módulo.
- **Cómo se ejecuta.** Cada trabajador tiene su copia del árbol y su `target`, y cada mutante se enfrenta a las pruebas de su crate (`cargo test -p <crate> --lib --tests`). Hay dos modos:
  - *Uno a uno*: se escribe el mutante, se compila y se prueba. Si la salida de cargo no contiene `Compiling <crate>`, el resultado no vale y consta como `SINRECOMPILAR`. No ha habido ninguno.
  - *Por esquema*: todas las variantes de una función van en una sola compilación, cada una tras un interruptor que lee una variable de entorno, y las pruebas se ejecutan una vez por mutante: primero las del módulo del archivo y, si pasan, todas las del crate. Una variante que no compila se localiza por la línea del error, se retira y se repite; lo que no admite el esquema (constantes de módulo, funciones que devuelven `impl Trait`) pasa al modo uno a uno. Antes de medir, el binario sin ningún mutante activo debe pasar todas las pruebas.
- **Cómo se validó.** Las 82 mutaciones del auditor que aún se aplicaban se midieron de las dos formas: 68 muertas, 13 supervivientes y una que no compila, las mismas en ambas. Como controles, un superviviente conocido (`delivery.rs:157`) sale superviviente y un muerto conocido (`viewer/mod.rs`, quitar `pending.remove`) sale muerto por la prueba escrita para él. Cuarenta mutantes que el esquema dio por no compilables, elegidos al azar, tampoco compilan uno a uno. Dos pasadas completas independientes coinciden en los 2595 mutantes que comparten: ninguno pasa de muerto a superviviente.
- Las dependencias se compilan optimizadas y sin información de depuración para que las pruebas de firma no dominen el tiempo; el crate mutado, no. No hubo plazos agotados.

### Resultado

Sobre `a1861876`. Los 19 supervivientes se midieron uno a uno en ese commit. El resto se midió en `cdd215b0`, salvo `viewer/request.rs` y `source/consent.rs`, que cambiaron después y se midieron enteros de nuevo; entre esos commits y el final solo se añaden pruebas a lo ya medido.

| | Mutantes | Muertos | Supervivientes | No compilan |
|---|---|---|---|---|
| `protocol` | 2021 | 1843 | 15 | 163 |
| `app` | 569 | 457 | 0 | 112 |
| `diagnostics` | 282 | 257 | 4 | 21 |
| `qr` | 9 | 7 | 0 | 2 |
| **Total** | **2881** | **2564** | **19** | **298** |

| Operador | Mutantes | Muertos | Supervivientes | No compilan |
|---|---|---|---|---|
| Los de `cargo-mutants` | 1680 | 1404 | 8 | 268 |
| `clause` | 143 | 137 | 2 | 4 |
| `cond` | 398 | 391 | 5 | 2 |
| `stmt` | 318 | 299 | 0 | 19 |
| `const` | 342 | 333 | 4 | 5 |

De las 35 mutaciones que sobrevivieron al auditor, 24 mueren ahora por una prueba de su crate y 11 ya no existen porque el código se retiró o se reescribió.

### Supervivientes, uno a uno

Diecinueve. Ninguno decide un rechazo que una entrada pueda alcanzar.

| Mutante | Motivo |
|---|---|
| `document/strict.rs:75` y `transcript/telegram.rs:47`, `:83`, `:130`, `:158`, `:181`: el cuerpo de `expecting` → no escribe nada (6) | Texto que `serde` añade a su mensaje de «tipo no válido». El mensaje no sale del módulo: se reduce a un motivo fijo o a `ImportError::Json`. El método es obligatorio en el rasgo `Visitor` y no se puede retirar. |
| `document/strict.rs:90`: `visit_unit` → `Ok(Default::default())` | Equivalente: el valor por omisión de `serde_json::Value` es `Null`, que es lo que la función devuelve. |
| `source/delivery.rs:157`: `\|\|` por `&&`; la condición forzada a falso; cada una de sus dos cláusulas borrada (4) | El paso `selection` de la comprobación propia compara las posiciones y el recibo de lo recién verificado con los del expediente. `verify`, que se ejecuta justo antes con los mismos datos, ya rechaza las dos diferencias. Se intentó alcanzarlo desde dentro, con una selección desordenada y con una repetida: las dos fallan antes, en el paso `verify`. Se conserva como defensa de lo que se firma, que no se puede retirar una vez entregado (0042, sección 6). El paso siguiente, `compare`, sí se alcanza alterando el tramo del expediente, y tiene su prueba. |
| `entropy.rs:39`, `:44` y `:57`: el valor inicial `[0; N]` de tres búferes → `[1; N]` (3) | Equivalentes: la fuente de azar sobrescribe el búfer entero antes de que nadie lo lea, y si falla el búfer se descarta. |
| `source/issue.rs:62`: `None => 0` → `1` | Equivalente: es el desplazamiento de un tramo que no cabe en ningún cubo. La emisión lo rechaza por su número de líneas antes de usarlo (`issuance_of_more_lines_than_the_largest_bucket_is_a_draft_error`). Sortearlo de todos modos pediría azar para un tramo que no se va a emitir. |
| `diagnostics/config.rs:77`, `:82` y `:90`, `if development` → verdadero, y `diagnostics/lib.rs:206`, `if cfg!(debug_assertions)` → verdadero (4) | Equivalentes en la compilación de desarrollo, que es donde se ejecutan las pruebas: `development` es verdadero. Las pruebas afirman el valor de cada perfil (`defaults_follow_the_build_profile` y el aviso de pánico anterior). Con `cargo test --release` los cuatro mueren: comprobado. |

### Lo que no se ha mutado

- Con los cuatro operadores nuevos: los archivos de pruebas y su soporte (`tests/`, `tests.rs`, `test_support*`, `testing.rs`, `probe.rs`), los módulos `#[cfg(test)]` y los ejemplos (`examples/`). A los de soporte sí se les aplicaron los operadores de `cargo-mutants`: 224 mutantes, 189 muertos y 35 que no compilan.
- Tampoco: el código que no está dentro de una función, salvo las constantes (por ejemplo, el inicializador de las gramáticas de cabecera); las sentencias `let`, `break` y `continue`; la expresión final de un bloque; los brazos de un `match` que no son un bloque; la única sentencia de un `if` sin `else`, que es lo mismo que forzar su condición a falso; la condición de un `if let` como un todo; forzar a verdadero un `while`; y las guardas de `match`, que cubre `cargo-mutants`.
- Cinco archivos de producción no dan ningún mutante porque solo declaran: `app/src/lib.rs`, `app/src/ports.rs`, `app/src/ports/codes.rs`, `app/src/ports/gate.rs` y `protocol/src/lib.rs`.
- Los 298 mutantes que no compilan no dicen nada de las pruebas.
- Todo se midió en macOS. `diagnostics` tiene código `cfg(unix)`; ninguno de los cuatro crates tiene código propio de Windows o de Linux.
- Cada mutante se enfrenta solo a las pruebas de su crate, que es el criterio. No se ejecutan pruebas de documentación, que estos crates no tienen.

### Qué cambió en el código

**Las cuatro filas del bloqueante**, cada una con su prueba en el crate dueño de la regla:

| Regla | Prueba |
|---|---|
| `transcript/range.rs`, la revisión es de esta sesión | `imp14_review_of_another_conversation_is_stale_even_at_the_same_revision`: `ImportError::Review` y `reason` `stale_review` |
| `app/retry.rs`, repetir como códigos lo que no cabe | `retry_as_codes_of_a_delivery_too_large_for_them_is_refused`: `CodeError::TooLarge` y `codes.rejected` con tamaño y límite |
| `viewer/request.rs`, una petición satisfecha no se exporta otra vez | `satisfied_request_is_not_exported_again`: `AlreadyExposed` |
| `app/retry.rs`, la petición reservada se lee también al exportar | `retry_of_a_reserved_request_that_does_not_match_the_case_is_an_integrity_error` recorre los pasos `document`, `slot` y `state` por la vista y por la exportación |

**Los ocho menores.** Las cláusulas sin efecto se retiraron (abajo). El importador prueba que revisar otra vez el mismo tramo conserva la revisión, que `Continuation` consta una vez y que cambiar la respuesta no repite `AmbiguousDate`. De varios códigos rechazados en una imagen consta el primero. En `diagnostics`, las líneas que el archivo no admite se descartan y se cuentan sin detener a quien registra (el escritor en segundo plano se extrajo a `background_writer`; la prueba usa un archivo detenido y cuenta exactamente lo descartado), una variable vacía cuenta como ausente y un texto vacío se redacta. Un código lleva exactamente los 251 bytes de la versión 11 con corrección M. `VerifiedDelivery` pierde el campo `kind`. La extensión sin distinguir mayúsculas y la petición concedida a la primera se prueban en `app`. Se borran el `drop(other)` y la prueba repetida.

**Lo que encontró la mutación del alcance entero**, por lo que era:

- *Valores publicados que solo se usaban por su nombre.* Los límites del formato, la versión y la disposición de la trama, la profundidad del JSON de Telegram, los códigos con que se guarda el cotejo, la página de la revisión y la de la lista, la política de la frase, el límite de ráfaga y el tamaño de un código del registro. Una prueba que escribe `LIMITE + 1` no nota que `LIMITE` cambie: ahora cada uno se afirma con su número.
- *Rechazos que solo se probaban detrás de otro.* La hora fuera de su reloj, el día de tres cifras y la coma de la cabecera se probaban en una segunda línea, que ya se rechazaba por no tener la forma de la primera. Los días de cada mes, el año uno y la fecha cuyo día y mes coinciden no se probaban.
- *Estado que no se afirmaba.* Cada confirmación por separado, el aviso que consta una vez, la pregunta de fecha que sigue abierta tras responderla, la revisión de la sesión de una en una, la anterior de la segunda posición, la negativa que es de la posición pedida.
- *Registro.* Nueve eventos de `app` no se afirmaban en `app`: la apertura pedida, la creación y el borrado rechazados, el borrado completado, la etiqueta ya usada, el archivo leído, la entrega inicial y la ampliación aceptadas, y el archivo que se escribe sin poder anotarlo. En `diagnostics`, el texto de dos avisos, el descarte de un solo evento, el límite cero, la ventana que aún no ha vencido y los contadores exactos.
- *Forma de los documentos.* La firma de 64 bytes canónicos, el resumen canónico de cada línea del recibo, el límite propio de la petición solo en el sobre y el orden de las revelaciones cuando el expediente las guarda en otro.

**Lo que se borra en lugar de probarse**, además de lo que ya recoge la sección 5:

- `document/mod.rs`: volver a codificar el base64 para compararlo. El motor sin relleno ya rechaza la forma no canónica.
- `source/issue.rs`: `!line.text.is_empty()`, que cubre la comprobación del texto en blanco.
- `codes/assembler.rs`: comparar el tamaño reunido. Cada trama admitida trae el trozo exacto de su envío.
- `viewer/mod.rs`: `lines.contains_key` al incorporar una ampliación. Satisfacer una petición la retira de las pendientes, y eso es lo que se prueba.
- `viewer/request.rs`: releer la petición recién creada. Sus tres campos ya están comprobados.
- `document/envelope.rs`: la clase del sobre en `request()`. El esquema solo deja esos campos en una petición.
- `document/schemas.rs`: la validación previa del contrato embebido. La compilación ya la hace; desaparece `Defect::Contract`.
- `transcript/mod.rs` y `range.rs`: olvidar el último tramo al fijar el orden de fecha, cuando la revisión ya cambia, y comparar el final del tramo con el archivo, que la lectura del tramo ya rechaza.
- `source/consent.rs`: la negativa anterior se buscaba en todas las posiciones de la vista; solo una petición puede haberse negado, y se mira la suya.
- `app/request.rs`: `fits` al crear una petición, que nunca excede un envío por códigos.
- `app/cases.rs` y `drafting.rs`: no preguntar por la página siguiente si esta está vacía, la búsqueda vacía como caso aparte y el tramo en revisión en `in_progress`, que no existe sin su conversación. La página de la revisión ya no pide un registro de más para saber si hay otra.
- `diagnostics/layer.rs`: la hora que cada ventana guardaba al cerrarse. Con las recogidas separadas por una ventana, no cambiaba cuándo se cerraba la siguiente.

## Decisión

### 1. El criterio de cierre es la mutación

Que una línea se ejecute en una prueba no dice que la prueba dependa de ella. Lo que lo dice es cambiarla y ver si algo falla. Desde esta decisión, un rechazo de los cuatro crates está cerrado cuando una mutación suya hace fallar una prueba, y no antes.

Se mide con los operadores de `cargo-mutants` 27.1.0 y con los cuatro que la herramienta no tiene, entre ellos el borrado de cláusulas y de sentencias, que es lo que hacen los auditores. La forma de medir vigente está en «Corrección»; la que aquí se describía, `cargo-mutants` más 27 borrados a mano, no cubría el criterio.

`cargo-mutants` es una herramienta de desarrollo. No es dependencia del proyecto, no está en `Cargo.toml` y no forma parte de `scripts/check.sh`: una pasada completa tarda horas. La medida se repite al cerrar una auditoría o al tocar código de validación.

### 2. Las filas del bloqueante

Una prueba por fila, que afirma el error y su `step` o `reason`. Cada cláusula se quitó a mano y la prueba indicada falló.

| Fila | Qué se quitó | Prueba que falla |
|---|---|---|
| `app/src/retry.rs`, vista de la fuente | `check_reissue` de la entrega reservada | `retry_preview_of_a_reserved_delivery_the_case_would_not_reissue_is_an_integrity_error` (`delivery.retry_mismatch`, `mode` `source`, `step` `state`, `Error::Profile`) |
| `viewer/snapshot.rs`, petición guardada | es de este recibo; posición no mayor que el total; posición aún privada; una sola por posición | `stored_request_that_does_not_belong_where_it_is_kept_fails_the_restore`, cuatro casos, `step` `request_binding` |
| `source/snapshot.rs`, negativas | `*p == 0` y `*p > total` | `stored_denial_of_a_position_the_receipt_does_not_have_is_rejected`, `step` `denied`; el límite exacto se restaura |
| `source/mod.rs`, rótulo | sin controles; no vacío; breve | `issuance_unusable_lines_or_label_have_their_own_rejection`, `reason` `label` |
| `source/issue.rs`, mensaje | alias de una mayúscula; texto en el límite; texto no en blanco; sin NUL; sin CR | `issuance_line_with_unusable_alias_or_text_is_a_rejected_draft`, `Error::Draft`, `reason` `line`, y ningún `issuance.failed` |
| `transcript/telegram.rs`, autor | desmedido; con controles | `imp24_telegram_message_whose_author_is_oversized_or_has_controls_is_a_barrier`; 256 bytes sí es autor |
| `transcript/telegram.rs`, fecha | filtro de fecha ISO | `imp23_telegram_date_that_is_not_iso_never_reaches_the_header`, también con textos de la longitud de una fecha ISO |

### 3. Los menores

1. **La guarda que no se escribe.** `new_store_opens_even_if_its_guard_record_cannot_be_written`: con `MemoryGate::refuse_guard(true)` el almacén se crea y se abre, y el siguiente desbloqueo repone el registro.
2. **La carpeta solo se retira al borrarlo todo.** `MemoryGate::forget_directory` anota `GateCall::ForgetDirectory`. `panic_wipe_forgets_the_directory_only_when_it_wipes_every_store` lo afirma en los dos alcances, y `panic_wipe_that_does_not_finish_keeps_the_directory` en el borrado que falla.
3. **Revisar otro tramo descarta el borrador.** `drafting_reviewing_a_range_discards_the_previous_draft`, se acepte o se rechace el tramo.
4. **Aislantes de dirección.** `lines_and_terminal_sequences_cannot_be_injected` recorre las once marcas que reordenan el texto, U+2066 a U+2069 incluidas.
5. **Dos cláusulas que no decidían nada, retiradas.** `grants.contains_key` en `SourceCase::preview_request` (una petición ya concedida tiene su posición a la vista, y la frena `already_exposed`) y `verified.receipt != self.receipt` en `ViewerCase::apply` (el identificador es el resumen del recibo firmado, que la verificación ya cotejó).
6. **La fuente deja constancia de la salida que no reconoce.** `check_reissue` registra `delivery.retry_mismatch` (`mode` `source`, `step` `state`, `PROTO_REQUEST_MISMATCH`) cuando el expediente de la fuente no emitiría la salida reservada. En el lector sigue siendo su estado, sin evento: la petición se canceló o ya se satisfizo. Prueba: `retry_of_a_reserved_grant_the_source_case_never_issued_is_an_integrity_error`, al enseñarla y al exportarla.
7. **`log.file_unavailable` tiene prueba.** `sealedlines_file_unavailable.rs` se relanza como proceso hijo, que instala el registro sobre una carpeta inservible, y el padre lee su stderr: `log.initialized` con `file` falso, `log.file_unavailable` en `WARN` con el componente `diagnostics` y la clase del fallo sin la ruta, y los eventos siguientes. Con la misma técnica, `process_configuration_is_read_from_its_environment` prueba `Config::from_env`. Las dos constaban en la 0042 como imposibles de afirmar.
8. **Prueba duplicada.** Se borra `application_error_is_written_as_a_fixed_name_and_keeps_its_source` de `tests/export.rs`; queda la de `tests/guards.rs`, que recorre la misma tabla y además las causas.
9. **La red se prohíbe por tipo.** `crates/app/clippy.toml` y `crates/protocol/clippy.toml` añaden `std::net::TcpStream`, `TcpListener` y `UdpSocket` a `disallowed-types`: `connect_timeout` ya no pasa. `clippy-config.test.mjs` lo exige.

No se discrepa de ninguno.

### 4. Lo que encontró la mutación del alcance entero

La primera pasada, sobre el código tal como lo dejó la 0042, dio 163 supervivientes. Por lo que eran:

**Límites que nadie probaba en el borde.** El límite inclusivo de cada documento, del JWS compacto y de la presentación, el recibo y cada revelación de una entrega; la posición repetida en una entrega; la última posición del recibo en una petición guardada, en una negativa y en el historial; las 23:59:59 y el segundo 60; el día cero y el año cero; el autor de 256 bytes. Cada uno tiene ahora el caso del borde y el del borde más uno.

**Reglas de entrada que solo probaba otro crate.** La forma de una imagen de cámara (`check_image`, catorce supervivientes) y la lectura con cámara (`Scan`) solo las ejercitaba `sealedlines-qr`; lo que la fuente enseña de su tramo y de su recibo (`own_lines`, `span_with`, `recipient_lines`, `receipt_with`), lo que un sobre declara (`Envelope::declared`), `OperationId::kind`, `Drafting::in_progress`, `store_exists` y `Consent::show_again`, solo los crates de la aplicación. Un crate cuyo contrato prueban sus consumidores deja de estar probado cuando el consumidor cambia. Aquí decía «cada regla se prueba ahora donde vive»: no era cierto todavía, y la undécima auditoría encontró más (ver «Corrección»).

**Estado que debe guardarse.** La revisión del expediente del lector al cotejar, pedir, cancelar y reactivar (cinco supervivientes: sin el incremento, el almacén no sabría que hay algo que guardar) y el cotejo «no coincide» al restaurar.

**Registro.** La escritura fallida (`file.overwrite_refused` frente a `delivery.pending`, con paso y clase), `codes.frame_rejected` una vez por lectura, `exchange.kind_rejected` con modo, clase y tamaño, el texto que distingue el estado propio del archivo ajeno en `signature.rejected` y `delivery.rejected`, la línea en formato de texto y la forma exacta de un identificador que se retira.

**Importadores.** La comilla escapada al medir el anidamiento del JSON de Telegram, la fecha con la longitud de una ISO sin serlo, el autor en blanco, los registros numerados desde uno, las líneas del archivo que cita cada registro, la etiqueta hecha solo de marcas de dirección, el siglo de un año de dos cifras y el orden estricto de las fechas.

**El ejemplo.** Las dos copias que el ejemplo enseña como rechazadas se rechazaban igual si eran basura: ahora se afirma que la de otro recibo es una entrega auténtica de otro expediente (`reason` `receipt`) y que la alterada falla por la firma, y que la copia alterada es el mismo sobre con solo el texto cambiado.

**Soporte de pruebas.** El dibujo de matrices que usan las pruebas de lectura con cámara (cuarenta y un supervivientes: nadie comprobaba el dibujo) y los dobles en memoria de archivos y de la puerta.

### 5. Lo que se borra en lugar de probarse

- Las dos cláusulas del menor 5. Con la del lector se va la copia del JWS del recibo que `VerifiedDelivery` y `ViewerCase` guardaban solo para esa comparación: sin ella el campo no lo leía nadie en producción. La sonda de pruebas que dice la versión del recibo la lee ahora de la entrega inicial, que el expediente ya conserva.
- En `codes::frame::parse`, la comprobación de que el trozo no esté vacío ni pase de su tamaño: `coherent` solo admite el tamaño exacto que le toca a esa trama, que está siempre entre uno y el máximo. El resultado, `CodeError::Frame`, es el mismo.

### 6. Una prueba que podía no terminar

`issuance_without_entropy_fails_naming_the_step_that_needed_it` aumentaba el azar disponible hasta que la emisión terminaba. Tres mutaciones hacían que no terminara nunca, y la prueba esperaba para siempre: la mutación las contaba como detectadas por agotar el plazo. El bucle tiene ahora un tope y la prueba falla con los pasos que vio.

## Resultado de la mutación en la décima auditoría

Lo que sigue es la medida de entonces. Vale para los operadores de `cargo-mutants` y para los 27 borrados que se hicieron; el resultado vigente, con todos los operadores, está en «Corrección».

`cargo mutants -p sealedlines-protocol -p sealedlines-qr -p sealedlines-diagnostics -p sealedlines-app`, cada mutante contra las pruebas de su propio crate. Los inviables son mutaciones que no compilan.

| | Mutantes | Muertos | Plazo agotado | Supervivientes | Inviables |
|---|---|---|---|---|---|
| Antes (código de la 0042) | 1700 | 1268 | 3 | 163 | 266 |
| Después | 1696 | 1422 | 0 | 8 | 266 |

Después, por crate: `protocol` 8 de 1159, `app`, `diagnostics` y `qr` 0 de 537. Los tres plazos agotados de antes eran la prueba de la sección 6; ahora mueren.

La pasada de después se hizo por partes, cada una sobre una copia del commit que se indica: `app`, `diagnostics` y `qr` sobre `98c63cb5`; `protocol`, en dos mitades (`--shard 0/2` y `1/2`), sobre `09941986`; y `source/issue.rs` otra vez sobre el commit final, porque su prueba del margen del cubo llegó después. Entre esos commits y el final no cambia el código de producción de lo ya medido: solo se añaden pruebas.

Un superviviente de la pasada de después no venía de la de antes: `-` por `+` en `padded_slack`. Antes moría por azar, cuando el desplazamiento sorteado no cabía en el cubo; una mutación que depende de un sorteo puede morir en una pasada y sobrevivir en otra. `padded_slack_is_what_is_left_of_the_smallest_bucket_that_holds_the_span` la mata sin sorteo.

Antes, por crate: `protocol` 124 (41 de ellos en el dibujo de matrices del soporte de pruebas), `app` 33, `diagnostics` 6 y `qr` 0.

Borrado a mano de cláusulas: 27 de 27 hacen fallar una prueba. Son las de la tabla de la sección 2, cada cláusula por separado, y las de los menores 1, 2, 3, 4, 6 y 7.

### Supervivientes de aquella pasada, uno a uno

Ocho, todos en `protocol`. Siguen siéndolo; la lista vigente, con los de los operadores nuevos, está en «Corrección».

| Mutante | Motivo |
|---|---|
| `document/strict.rs:75`, `expecting` del lector estricto → no escribe nada | Texto que `serde` añade a su mensaje de «tipo no válido». El mensaje no sale del módulo: `classify` lo reduce a un motivo fijo (sintaxis, profundidad, clave repetida o valor) mirando solo cómo empieza. No decide nada. El método es obligatorio en el rasgo `Visitor` y no se puede retirar. |
| `transcript/telegram.rs:47`, `:83`, `:130`, `:158` y `:181`, `expecting` de los cinco lectores del JSON de Telegram | Lo mismo: todo fallo de lectura sale como `ImportError::Json`, sin el texto. |
| `document/strict.rs:90`, `visit_unit` → `Ok(Default::default())` | Equivalente: el valor por omisión de `serde_json::Value` es `Null`, que es lo que la función devuelve. |
| `source/delivery.rs:157`, `\|\|` por `&&` en el paso `selection` de la comprobación propia | El paso compara las posiciones y el recibo de lo recién verificado con los del expediente. `verify`, que se ejecuta justo antes con los mismos datos, ya rechaza las dos diferencias (`receipt_id` y las posiciones declaradas frente a las reveladas), así que ninguna entrada llega aquí con una sola de ellas, ni con las dos. Es uno de los pasos que la 0042 (sección 6) deja como defensa: convierte un defecto del programa en un error con nombre. Probarlo exigiría romper la verificación. |

## Discrepancias con el informe

Ninguna en los hallazgos. Dos precisiones:

- La fila `viewer/snapshot.rs:105` («posición no mayor que el total») no se cierra solo con un caso por encima: `>` por `>=` sobrevivía con él, porque en el ejemplo v1 la última posición ya está a la vista y la frena la cláusula siguiente. Se añade el caso del borde sobre el ejemplo v2, donde la última posición es privada.
- El informe mide con veintitrés borrados y da por buenas las demás comprobaciones de esos archivos. La mutación del alcance entero encontró en ellos otros supervivientes del mismo tipo (el orden estricto de `iso_date`, el autor en blanco, las revisiones del lector): la lista del auditor era una muestra, no el conjunto.

## Alternativas descartadas

- **Cerrar la tabla del auditor y repetir la medida por regiones.** Es lo que hizo la 0042 con la tabla anterior, y es por lo que hay una décima auditoría.
- **Añadir `cargo-mutants` a `scripts/check.sh`.** Una pasada son horas en una máquina libre; el control completo dejaría de ejecutarse. Se deja como medida de cierre, con su orden escrita.
- **Excluir de la mutación el soporte de pruebas y el ejemplo.** No se añaden exclusiones: sus supervivientes se trataron como los demás.
- **Probar la forma de la imagen y la lectura con cámara solo en `sealedlines-qr`.** Ya se probaban allí. La regla vive en el dominio y en el caso de uso, y es ahí donde un cambio la rompe sin que el adaptador se entere.
- **Dar una prueba a los pasos de la comprobación propia que ninguna entrada alcanza.** Exigiría romper la biblioteca de firma o el propio programa. Se dejan, y constan abajo como supervivientes con su motivo.

## Consecuencias

- `delivery.retry_mismatch` sale también cuando el expediente de la fuente no reconoce una salida reservada (`mode` `source`, `step` `state`, `PROTO_REQUEST_MISMATCH`). Antes ese caso no dejaba evento. El error que recibe quien llama es el mismo.
- `GateCall` gana `ForgetDirectory`. Es soporte de pruebas de `sealedlines-app`; ningún otro crate lo usa.
- Ninguna firma pública cambia. Ningún formato, esquema, ejemplo ni texto visible cambia.
- Con la corrección: listar una página vacía pregunta también por la siguiente, una consulta más al almacén. El soporte de pruebas gana `testing::file_writer` en `sealedlines-diagnostics` y `DemoFiles::source` en `sealedlines-app`. Ningún evento del registro cambia de nombre, nivel ni campos.
- La decisión 0042 queda corregida donde decía «tiene su prueba» por «se ejecuta en una prueba», con una nota que remite aquí.

## Pruebas

- `cargo test --workspace --locked`.
- Mutación, como se describe en «Corrección»: la lista de `cargo mutants -p sealedlines-protocol -p sealedlines-qr -p sealedlines-diagnostics -p sealedlines-app --list --json` más los cuatro operadores propios, cada mutante contra `cargo test -p <crate> --locked --lib --tests` en una copia con su propio `target`. Los guiones y sus resultados no se confirman en el repositorio.
- Si se usa `cargo-mutants` para ejecutar: sin `CARGO_TARGET_DIR` y sin `build.target-dir` compartidos cuando `--jobs` es mayor que uno, y comprobando después que ningún mutante muerto se compiló como `Fresh` (`Fresh sealedlines-` antes del primer `*** result:` de su registro).
- En la décima auditoría: 27 sustituciones de texto, una por una, con `cargo test -p <crate> --locked` detrás de cada una; todas hacían fallar al menos una prueba.
- `node --test scripts/architecture/clippy-config.test.mjs` (14 de 14).
- `sh scripts/check.sh`.
