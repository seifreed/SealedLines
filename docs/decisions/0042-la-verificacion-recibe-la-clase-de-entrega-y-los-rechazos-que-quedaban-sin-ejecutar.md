# 0042 · La verificación recibe la clase de entrega, y los rechazos que quedaban sin ejecutar

Fecha: 24 de diciembre de 2026

## Contexto

La novena auditoría (Rust A: `protocol`, `qr`, `diagnostics` y `app`) no encontró defectos funcionales. Dejó un bloqueante y siete menores:

- Comprobaciones de seguridad e integridad que ninguna prueba ejecutaba: la clase que declara el sobre frente a la de la entrega firmada, la coacción cuando el registro de guarda no se limpia, cuatro pasos de restaurar un expediente de emisión, la revisión fuera de rango del lector, y en Telegram el aviso de texto oculto y el fragmento con la clave `text` repetida.
- Un comentario falso, una aserción que no podía fallar por lo que prometía, una prueba que no probaba la recuperación de la vigilancia, comentarios que citaban auditorías que no están en el repositorio, eventos del registro con un `component` que dependía del archivo, los caminos de fallo del azar sin probar, y unas listas de Clippy que dejaban pasar `File::options()`.

Es la tercera auditoría seguida que encuentra rechazos sin probar. Esta vez no se cierra solo la tabla: se mide la cobertura por regiones de los cuatro crates y se da prueba a todo rechazo alcanzable que quedaba sin ejecutar.

> **Corrección (décima auditoría, decisión 0044).** Esta decisión afirmaba más de lo que su medida podía sostener. La cobertura por regiones dice qué código se ejecuta, no qué código hace falta: una condición `a || b` cuenta como ejecutada aunque ninguna prueba dependa de `b`, y un rechazo cuenta como probado aunque la prueba no mire qué rechazo es. La décima auditoría quitó diecinueve cláusulas y ninguna prueba falló. Lo que aquí decía «tiene su prueba» era «se ejecuta en alguna prueba»; el texto de abajo está corregido donde lo afirmaba, y la medida que sí lo sostiene, por mutación, está en la 0044.

## Decisión

### 1. La verificación recibe la clase de entrega que el sobre anuncia

`viewer::verify` tomaba el sobre y la clave, comprobaba que la entrega firmada declarase la misma operación que el sobre y devolvía la clase leída de lo firmado. Quien la llamaba volvía a mirar esa clase (`verify_initial_from`), y la propia `verify` rechazaba una entrega firmada cuya clase no fuera ni inicial ni ampliación. Ninguna de las dos comprobaciones podía dispararse: la primera ya la había hecho la verificación, y la segunda exigía un sobre de petición, que no lleva entrega.

Ahora `verify(envelope, kind, key, origin)` recibe la clase. Quien llama ya la leyó en el sobre, porque de ella depende qué clave usa: la del sobre para la entrega inicial, la del expediente para una ampliación. La entrega firmada debe declarar esa misma clase, y lo verificado es de esa clase por construcción. Queda una sola comprobación, la que decide, y tiene prueba en los dos sentidos.

`SourceCase::verify_reserved`, que es pública y recibe un sobre cualquiera, rechaza con `Format` el que no es una entrega antes de verificar nada. El resultado para quien llama es el mismo que antes; deja de emitirse el evento de detalle `signature.rejected` (DEBUG, paso `envelope`) que acompañaba a ese caso, porque ya no se entra en la verificación. El único evento de integridad, `delivery.retry_mismatch` con el paso `verify`, lo sigue dejando el caso de uso.

El recibo de una instantánea se separa de sus revelaciones con `split_once`, sin el caso «no hay primera parte», que `split` no puede dar.

### 2. Los eventos del propio registro llevan el componente `diagnostics`

`log.initialized`, `config.invalid`, `log.file_unavailable`, `log.incomplete` y `process.panic` salían con el componente `sealedlines_diagnostics`, y `log.suppressed` con `layer`: el nombre del archivo que los emitía. `sealedlines-diagnostics` fija ahora un `LOG_TARGET`, como los demás crates, y los seis salen con `diagnostics`.

Es un cambio observable en el campo `component` de esos seis eventos. Los nombres, los niveles y los demás campos no cambian.

### 3. Dominio y casos de uso prohíben los tipos que abren el disco

Las listas `disallowed-methods` de `crates/protocol` y `crates/app` nombraban `File::open`, `File::create`, `File::create_new` y `OpenOptions::new`. `File::options()` llega al mismo sitio y no estaba. En vez de perseguir constructores, `disallowed-types` prohíbe los tipos `std::fs::File`, `std::fs::OpenOptions` y `std::fs::DirBuilder`: cualquier mención en código de producción falla, se construyan como se construyan.

### 4. Cada rechazo alcanzable se ejecuta en una prueba

Una prueba por caso de los que siguen, que afirma el error y, donde lo hay, el `step` o el `reason` del registro. Que cada cláusula de cada condición tuviera su caso no se comprobó aquí, salvo en las catorce de la sección de pruebas: es lo que mide la 0044.

De la tabla del informe:

| Qué | Prueba |
|---|---|
| Sobre inicial con entrega firmada de ampliación | `initial_envelope_carrying_a_signed_grant_is_rejected_by_its_kind` |
| Sobre de ampliación con entrega firmada inicial | `grant_envelope_carrying_a_signed_initial_is_rejected_by_its_kind` |
| Coacción con el registro de guarda que no se limpia | `duress_whose_guard_cannot_be_cleared_hands_over_no_store` |
| Emisor: revisión fuera de rango | `stored_revision_that_does_not_fit_the_store_is_rejected` (y el límite exacto, que sí se restaura) |
| Emisor: clave privada ilegible | `stored_private_key_that_cannot_be_read_is_rejected` |
| Emisor: revelaciones no contiguas | `stored_v2_issuance_whose_disclosures_are_not_contiguous_is_rejected` |
| Emisor: falta la entrega inicial | `stored_case_without_its_initial_delivery_is_rejected` |
| Lector: revisión fuera de rango | caso `revision` de `log_restore_of_a_damaged_snapshot_is_one_integrity_error_with_its_step` |
| Telegram: texto oculto | `telegram_invisible_character_is_warned_and_marked` y dos más |
| Telegram: clave `text` repetida | `telegram_fragment_with_a_repeated_text_key_is_rejected` |

Encontrados al medir, fuera de la tabla:

- **Clave privada de otro expediente en la instantánea.** La entrega inicial guardada se comprueba con la clave de su propio sobre y no delata el cambio; solo la comprobación propia, que firma y verifica de nuevo, lo ve (`self_check_delivery`). Era el único control de esa sustitución y no lo ejecutaba ninguna prueba.
- Las otras cláusulas de la misma condición de las revelaciones: ninguna, de menos en la v1, una de más antes de la primera posición o después de la última, y una que no nombra ninguna posición. Cada cláusula tiene su caso, y quitar cualquiera hace fallar una prueba.
- Emisión completa cuyo recibo no es un JWS, es otro documento, trae una revelación ilegible o un mensaje en blanco (`receipt_compact`, `receipt_document`, `sd_jwt`, `structure`); ampliación guardada ilegible (`grant_envelope`); historial con un identificador que no lo es (`history`).
- Entrega firmada con el tipo JOSE del recibo (`outer_jws`, `typ`): la misma clave firma las dos cosas y solo el tipo las distingue.
- Negar con una vista caducada: no anota la negativa, ni el historial, ni cambia la revisión. Negar la vista de una entrega inicial no deja ninguna posición negada.
- Emisión sin azar: `offset`, `key_generation` e `issuer_id`, en el orden en que se pide; desplazamiento que no cabe en el cubo; más mensajes que el mayor cubo; entrega que no supera su comprobación propia (`delivery.self_check_failed`).
- Petición sin azar (`request.failed`): el expediente queda como estaba.
- Coordenada de la clave e identificador de recibo en base64url no canónico; JWS compacto y cabecera por encima de su límite; sal de revelación no canónica.
- Casos de uso: frase fuera de la política ante un almacén que ya existe (`vault.open_rejected`), carpeta que no se prepara, archivo de un expediente que el almacén no guarda (`exchange.case_missing`, en los dos modos), entrada demasiado grande o ilegible, y entrega reservada por la fuente que no es un documento, no es una entrega o la firmó otra clave.
- Telegram: fragmento o identificador de autor de otro tipo, identificador numérico negativo o nulo, y el motivo `control` del rechazo por un carácter de control escapado. El año primero como respuesta a la pregunta de la fecha.

Las comprobaciones que quedan detrás de un esquema que ya las rechaza se prueban directamente sobre la función, como ya se hacía con la presentación del recibo: forma de cada posición del recibo, posiciones declaradas, recuento del recibo, coordenadas de la clave, ampliación sin petición o sin líneas, sal de menos de dieciséis bytes y clase del fallo de firma que sale en el registro.

De esa lista, desde el cierre del menor 10 de la decimotercera auditoría (0044) solo la sal de una revelación sigue probándose sobre el lector de su documento. Las demás dejaron de existir o se prueban por la entrada pública, con entregas de un emisor ajeno cuyas firmas son válidas.

### 5. Lo que desaparece en lugar de probarse

Código que no podía ejecutarse y se retira, en vez de dejarlo sin prueba:

- Las dos comprobaciones de clase de la sección 1.
- `visit_string` del lector de JSON estricto: `serde` ya lo resuelve con `visit_str`, y nadie lo llamaba.
- El tercer caso (`other => other`) al leer una conversación: la lectura acotada solo falla por tamaño o porque el archivo no se deja leer.
- El ejemplo decide si el lector rechazó una copia con una función propia, `refused_untouched`, que se prueba con sus cuatro combinaciones; antes la rama «el verificador aceptó» solo podía ejecutarse con un verificador defectuoso.

### 6. Lo que sigue sin ejecutarse, y por qué

No son rechazos de entrada: ninguna entrada los alcanza, y probarlos exigiría romper una biblioteca o el propio programa. Se dejan porque convierten un defecto en un error con nombre en lugar de en un pánico.

- Serializar a JSON un valor propio o leer como UTF-8 un documento propio (`map_err(|_| Error::Format)` en `snapshot`, `request`, `delivery`, `altered`).
- Fallos de la biblioteca de firma o de SD-JWT con una clave válida (`sign`, `key_encoding`, `sd_jwt_issue`, `public_key`). Tras la duodécima auditoría (0044) `public_key` ya no puede fallar y se retiró. `sd_jwt_issue` se probó un tiempo con un firmante de clave inválida, forzando un campo; desde el cierre del menor 10 de la decimotercera (0044) vuelve a estar sin ejecutarse, como `key_encoding`, con su motivo allí.
- Pasos de la comprobación propia que ninguna entrada alcanza (`presentation`, `sign`, `envelope`). Sus nombres sí están fijados por una prueba. `issuance.self_check_failed` sí se alcanza, por la entrada pública (0044). Los pasos que repetían uno anterior con los mismos datos se retiraron: `selection` tras la decimotercera auditoría y `self_check_verify` y `self_check_compare` al cerrar su menor 10, porque lo que el expediente tiene por su tramo es lo que firmó o lo que lee de ese mismo recibo.
- Estaban en esta lista y dejaron de existir al cerrar el menor 10 de la decimotercera auditoría (0044), porque la verificación recibe documentos con tipo: la clave de un sobre inicial y la entrega de un sobre que no es petición; `receipt_count` y `receipt_version` al restaurar y la revelación que falta para una posición (`declared_shape` y `restore_lines`); y el cubo de un tramo que ya pasó el límite de mensajes (`bucket`, `Placement::padded`).
- La copia de ensayo de un sobre cuya entrega no tuviera tres partes dejó de ser un caso aparte en la duodécima: los segmentos de un JWS se cuentan en un solo sitio, `segments()`, que comparten la lectura y la copia alterada, y que tiene sus pruebas.
- Conversiones que solo fallan en plataformas de 16 o 32 bits (`u32` a `usize` en una trama).
- En `diagnostics`, los valores por omisión de una compilación de producción, que las pruebas no compilan.

### 7. Las pruebas comprueban lo que su nombre promete

Se repasaron todas las pruebas y el soporte de pruebas de los cuatro crates buscando aserciones que no pueden fallar por lo que prometen y comentarios que describen otra cosa. Lo corregido:

- «No cambia nada» compara la instantánea del expediente antes y después (entregas repetidas, ampliación con la petición de otra posición), y «no escribe ningún archivo» cuenta los archivos, en lugar de mirar una ruta que nunca se usó.
- «Un aviso» mira que sea uno y su nivel. El aviso de eventos descartados que recoge otro punto de emisión se afirma por su orden: antes lo habría dado igual el cierre del registro.
- Los cinco rechazos del perfil del recibo afirman su error y su paso, con un control positivo del auxiliar; el del recuento por encima del máximo ya no se confunde con el del número de posiciones.
- El borrador que queda emitido «aunque el archivo no llegue a constar» se prueba con la escritura fallida; antes el archivo sí constaba.
- La coacción sobre restos comprueba que la frase de coacción abre el almacén nuevo y que la guarda se limpió, y no solo que la guarda no coincide, que el doble en memoria ya garantizaba al destruir.
- La lectura de documentos válidos «nunca por revelación» lee ahora la entrega con sus revelaciones; antes solo leía el sobre.
- Nombres y comentarios que prometían un estado que el tipo ya garantiza, un sentido inverso que no se ejecutaba o un caso que vive en otra prueba.

Quedaba sin aserción propia, y así constaba: que el registro siga escribiendo cuando el archivo no se puede abrir (la prueba instalaba el registro global y solo comprobaba que nada fallaba), y `Config::from_env`, cuya única línea es la lectura del entorno del proceso. Las dos se podían probar relanzando la prueba como proceso hijo, y la 0044 lo hace.

## Discrepancias con el informe

- `viewer/verify.rs:37` no era alcanzable: la línea 118 rechaza antes el mismo caso. Se retira (sección 1) y el caso queda probado en la comprobación que sí decide.
- `OpenOptions::default()` no existe: `OpenOptions` no implementa `Default`. El hueco real era `File::options()`, y prohibir los tipos lo cierra junto con cualquier otro constructor.
- `tests/retry.rs:225-226`: se retiran el comentario y la aserción. `reserved_codes` recibe `&dyn CaseIndex` y ningún puerto de archivos: no puede marcar ni escribir, y comparar el antes y el después no añadiría nada, porque la salida de esa prueba ya consta como escrita.

## Alternativas descartadas

- **Dejar `verify` como estaba y probar solo la línea 118.** Seguirían en el código dos comprobaciones imposibles de ejecutar, que la siguiente medida volvería a señalar.
- **Leer la clase dentro de `verify` a partir del sobre.** Añade el caso «el sobre es una petición», que ninguno de los que llaman puede dar y que tampoco tendría prueba.
- **Ampliar `disallowed-methods` con `File::options`.** Vale hasta el siguiente constructor. El tipo no tiene esa fuga.
- **Excluir de la medida las líneas no alcanzables.** No se añaden exclusiones: se enumeran aquí con su motivo.

## Consecuencias

- `viewer::verify` es `pub(crate)`: el cambio de firma no sale del crate. Ninguna firma pública cambia.
- El campo `component` de seis eventos del registro pasa a `diagnostics`. Quien filtre por `sealedlines_diagnostics` o `layer` debe cambiar el filtro; `docs/OBSERVABILIDAD.md` lo recoge.
- `MemoryGate` gana `refuse_prepare`, para provocar la carpeta que no se prepara.
- Añadir un rechazo que ninguna prueba ejecute vuelve a notarse: la medida por regiones de estos cuatro crates no deja ningún `return Err`, `ok_or` ni `map_err` con nombre sin ejecutar, salvo los de la sección 6. No nota una cláusula añadida a una condición que ya se ejecutaba, ni un rechazo cuya prueba no afirma el error: eso lo nota la mutación (0044).

## Pruebas

- `cargo test --workspace --locked`.
- Mutación a mano de catorce comprobaciones (la clase de la entrega, el tipo JOSE, la guarda de la coacción, las dos revisiones, las cinco cláusulas de las revelaciones, el aviso y la clave repetida de Telegram, la carpeta y la segunda entrega inicial): cada una, al quitarla, hace fallar al menos una prueba.
- `node --test scripts/architecture/clippy-config.test.mjs` (14 de 14), y una sonda con `File::options()` y `DirBuilder::new()` en `crates/protocol`, que Clippy rechaza con las listas nuevas.
- Cobertura con `cargo llvm-cov --workspace`, en los archivos de los cuatro crates: de 90,70 % a 95,08 % de regiones y de 95,38 % a 98,64 % de líneas. En todo el espacio de trabajo, de 87,59 % a 90,14 % de regiones y de 91,26 % a 93,12 % de líneas. Las regiones que quedan en estos crates son la propagación de errores con `?` y las de la sección 6.
