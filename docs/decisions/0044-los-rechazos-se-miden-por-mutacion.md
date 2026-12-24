# 0044 · Los rechazos se miden por mutación, no por cobertura

Fecha: 24 de diciembre de 2026

## Contexto

La décima auditoría de Rust (A: `protocol`, `qr`, `diagnostics` y `app`; solo lectura, sobre `7a80d607`) no encontró defectos funcionales. Dio 9,5 en arquitectura y 9 en código, con un bloqueante y nueve menores.

El bloqueante: comprobaciones de integridad y rechazos que se podían **borrar** sin que fallara ninguna prueba. El auditor quitó veintitrés; diecinueve sobrevivieron. La decisión 0042 había afirmado que cada rechazo alcanzable tenía su prueba, y lo respaldaba con cobertura por regiones.

Es la cuarta auditoría seguida que encuentra rechazos sin prueba, cada vez con una técnica más fina: primero por lectura, después por líneas sin ejecutar, después por regiones, ahora por cláusulas. El patrón dice que el fallo no estaba en las listas, sino en el criterio de cierre: cada ronda cerraba lo que la técnica anterior sabía ver.

## Decisión

### 1. El criterio de cierre es la mutación

Que una línea se ejecute en una prueba no dice que la prueba dependa de ella. Lo que lo dice es cambiarla y ver si algo falla. Desde esta decisión, un rechazo de los cuatro crates está cerrado cuando una mutación suya hace fallar una prueba, y no antes.

Se mide de dos maneras, porque ninguna ve todo:

- **`cargo-mutants` 27.1.0** sobre los cuatro crates enteros. Cambia operadores (`>` por `>=`, `||` por `&&`, `==` por `!=`), sustituye cuerpos de función por un valor fijo y quita ramas de un `match`. No quita una cláusula de una condición: `a || b` pasa a `a && b`, no a `a`.
- **Borrado a mano de cláusulas**, que es lo que hizo el auditor y lo que la herramienta no hace. Un guion aplica cada borrado, ejecuta las pruebas del crate y exige que alguna falle.

`cargo-mutants` es una herramienta de desarrollo. No es dependencia del proyecto, no está en `Cargo.toml` y no forma parte de `scripts/check.sh`: una pasada completa tarda horas. Se ejecuta al cerrar una auditoría o al tocar código de validación, con la orden de la sección de pruebas.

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

**Reglas de entrada que solo probaba otro crate.** La forma de una imagen de cámara (`check_image`, catorce supervivientes) y la lectura con cámara (`Scan`) solo las ejercitaba `sealedlines-qr`; lo que la fuente enseña de su tramo y de su recibo (`own_lines`, `span_with`, `recipient_lines`, `receipt_with`), lo que un sobre declara (`Envelope::declared`), `OperationId::kind`, `Drafting::in_progress`, `store_exists` y `Consent::show_again`, solo los crates de la aplicación. Un crate cuyo contrato prueban sus consumidores deja de estar probado cuando el consumidor cambia: cada regla se prueba ahora donde vive.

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

## Resultado de la mutación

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

### Supervivientes que quedan, uno a uno

Ocho, todos en `protocol`. Ninguno decide un rechazo que una entrada pueda alcanzar.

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
- La decisión 0042 queda corregida donde decía «tiene su prueba» por «se ejecuta en una prueba», con una nota que remite aquí.

## Pruebas

- `cargo test --workspace --locked`.
- Mutación: `cargo mutants -p sealedlines-protocol -p sealedlines-qr -p sealedlines-diagnostics -p sealedlines-app --jobs 4 -o <carpeta fuera del repositorio>`. No se confirma `mutants.out`.
- Borrado de cláusulas: 27 sustituciones de texto, una por una, con `cargo test -p <crate> --locked` detrás de cada una; todas hacen fallar al menos una prueba.
- `node --test scripts/architecture/clippy-config.test.mjs` (14 de 14).
- `sh scripts/check.sh`.
