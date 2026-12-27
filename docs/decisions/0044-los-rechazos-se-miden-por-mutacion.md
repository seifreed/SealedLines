# 0044 · Los rechazos se miden por mutación, no por cobertura

Fecha: 24 de diciembre de 2026. Corregida el 25 de diciembre de 2026, tras la undécima auditoría; otra vez ese mismo día, tras la duodécima; y el 26, tras la decimotercera: ver las tres «Corrección». Ese mismo día se cerró lo que la decimotercera dejaba abierto: ver «Cierre de la decimotercera auditoría», que tiene el resultado vigente. Después se corrigió el mensaje cuya revelación no cabe, con una medida parcial: ver la sección de ese nombre. Y después, la restauración repetida de un expediente (decisión 0049), con otra medida parcial: ver «Una restauración por paso y el recibo comprobado una vez». El 27 de diciembre se cerró la auditoría 14 del dominio, con dos operadores nuevos y una medida entera: ver «Cierre de la auditoría 14 del dominio», que tiene el resultado vigente.

## Contexto

La décima auditoría de Rust (A: `protocol`, `qr`, `diagnostics` y `app`; solo lectura, sobre `7a80d607`) no encontró defectos funcionales. Dio 9,5 en arquitectura y 9 en código, con un bloqueante y nueve menores.

El bloqueante: comprobaciones de integridad y rechazos que se podían **borrar** sin que fallara ninguna prueba. El auditor quitó veintitrés; diecinueve sobrevivieron. La decisión 0042 había afirmado que cada rechazo alcanzable tenía su prueba, y lo respaldaba con cobertura por regiones.

Es la cuarta auditoría seguida que encuentra rechazos sin prueba, cada vez con una técnica más fina: primero por lectura, después por líneas sin ejecutar, después por regiones, ahora por cláusulas. El patrón dice que el fallo no estaba en las listas, sino en el criterio de cierre: cada ronda cerraba lo que la técnica anterior sabía ver.

## Cierre de la auditoría 14 del dominio

Fecha: 27 de diciembre de 2026. La auditoría 14 del dominio (`protocol`, `app`, `qr` y `diagnostics`; solo lectura, sobre `f7b500d8`) no encontró defectos funcionales ni de seguridad. Dio 9 en arquitectura y 9 en código, con un bloqueante, tres menores de arquitectura, nueve de código y siete afirmaciones de documentos que no se sostenían. El resultado vigente de la medida es el de esta sección.

### El bloqueante: dos formas de mutar que la medida no generaba

De 44 mutaciones a mano sobrevivían diez. Ocho eran de dos formas que ninguno de los dieciocho operadores producía: **cambiar el orden de dos comprobaciones** y **cambiar un entero escrito dentro de una llamada** en una constante de módulo. Es el mismo patrón de las cinco auditorías anteriores: cada ronda cerraba lo que la técnica anterior sabía ver.

La medida tiene ahora veinte operadores. Los dos nuevos:

- **`order`**. Una comprobación es una sentencia que puede rechazar: un `if … { … return … }` sin `else`, una sentencia con un `?` (sea o no un `let`) y un `let … else { … return … }`. Dos son consecutivas si entre ellas solo hay `let` que no rechazan. Para cada comprobación A, con B la siguiente y C la que sigue a B, se generan: A detrás de B; B delante de A, si hay `let` entre las dos; y A detrás de C. No cruza una sentencia que no sea un `let`, y no reordena brazos de `match`, cadenas `else if` ni operandos de `&&` y `||`, que ya mutan `arm`, `cond` y `clause`.
- **`callint`**. Cada entero literal que está entre paréntesis, corchetes o llaves en el valor de un `const` o de un `static`, y cada uno que es argumento de una llamada dentro de una función: más uno y menos uno, y por diez si es el argumento de un constructor de `Duration`.

**Por qué `const` no bastaba.** «Cómo se mide ahora» decía que `const` mutaba cada literal entero «dentro de las funciones y en las constantes de módulo». En las constantes de módulo saltaba todo lo que hubiera entre paréntesis, corchetes o llaves, y no miraba los `static`: `Duration::from_secs(300)`, `Duration::from_secs(5)`, `Duration::from_secs(120)`, `Duration::from_secs(1)` y los cinco cubos de `BUCKETS` no se mutaron nunca. La cifra «`app`: 0 supervivientes» era cierta para lo generado, no para lo que la frase decía que se generaba. La frase queda corregida en su sitio.

Las diez de la auditoría, cada una con su prueba por la entrada pública:

| Mutación | Qué fija ahora | Prueba |
|---|---|---|
| `source/consent.rs`: consentimiento antes que frescura | Una vista caducada que además dejaría todo a la vista sin confirmarlo es una vista caducada | `expired_preview_without_the_consent_it_needs_is_stale_first` |
| `viewer/verify.rs`: `receipt_id` después de la firma del recibo | Una entrega que nombra otro recibo lo es aunque la firma del que trae tampoco valga | `delivery_naming_another_receipt_is_a_conflict_before_its_receipt_signature` |
| `viewer/verify.rs`: clase antes que versión | Otra versión y otra clase que su sobre: es de otra versión | `signed_delivery_of_another_version_and_kind_than_its_envelope_is_a_version_error` |
| `app/session.rs`: `Same` después de probar la frase actual | Una frase de coacción igual a una actual que no abre es la misma frase, y la puerta no llega a probarla | `duress_phrase_equal_to_a_current_one_that_does_not_open_is_still_the_same_phrase` |
| `app/session.rs`: política antes que confirmación | Al crear, una frase corta y sin repetir pide la repetición | `creating_with_a_weak_phrase_and_no_repetition_asks_for_the_confirmation_first` |
| `app/codes.rs`: «ya consta este motivo» por «ya consta alguno» | El segundo motivo de rechazo de una lectura, distinto del primero, también consta | `second_reason_for_rejection_in_the_same_reading_is_noted_as_well` |
| `app/demo.rs`: `!= Granted` por `== Delivered` | La etapa `Granted` lleva su ampliación: sin ella no hay nada que alterar, y la comparación desaparece | `demo_forgeries_are_only_checked_once_the_context_is_granted`, en las dos etapas anteriores |
| `app/policy.rs`: `CLOCK_SLACK` 4, 6 y 50 s | Los tres plazos con su número y su borde al nanosegundo: 300 s, 5 s y 120 s | `published_limits_of_the_session_policy_are_the_written_ones` |
| `diagnostics/lib.rs`: contadores intercambiados en `log.incomplete` | Las cuatro pérdidas, con cuatro cifras distintas, cada una bajo su nombre | `log_closing_an_incomplete_registry_says_each_loss_with_its_own_count` |

`PREVIEW_LIFETIME` se afirma además con su número en las pruebas de la vista previa del dominio (`LIFETIME` en `source/tests/consent.rs`), que antes lo tomaban de la constante que comprobaban.

**Lo que encontró `order` en el resto del dominio.** La medida previa de los dos operadores sobre el código ya corregido (`e1611809`, 344 mutantes) dejó 80 supervivientes de `order` y ninguno de `callint`. Ninguno era de las diez de la auditoría: eran las demás parejas de comprobaciones del dominio. Se cerraron por lo que eran:

- *Canalizaciones de comprobaciones con un paso cada una.* Restaurar un expediente de emisión comprueba una cosa detrás de otra, y cada una deja su paso en `case.restore_failed`. Una tabla de veinte daños, en el orden en que se comprueban, aplica cada uno con cada uno de los posteriores y exige el paso del primero (`source/tests/restore_order.rs`: `stored_case_damaged_twice_fails_at_the_step_that_is_checked_first`, más tres pruebas para los órdenes de dentro de una ampliación y del historial). Lo mismo, con cinco pasos, para el expediente de lectura (`viewer/tests/log_restore.rs`).
- *Verificación.* La clase antes que el recibo y sus revelaciones, y la versión del recibo antes de resolver sus revelaciones (`viewer/tests/forged.rs`).
- *Documentos.* En una entrega: el orden de las posiciones, el identificador del recibo y el tamaño del recibo. En una revelación: el tamaño del texto antes que su contenido. En un JWS compacto: cabecera, contenido y firma (`document/tests/delivery.rs` y `shape.rs`).
- *Importador.* El tamaño de la entrada antes que su codificación, el carácter nulo antes que el retorno de carro, y el orden de fecha antes que el tramo (`transcript/tests/limits.rs` y `ranges.rs`).
- *Peticiones.* De quién es la petición antes que lo que pide; el cotejo en discrepancia antes que nada de la posición; y repetir una petición no pide azar (`source/tests/requests.rs`, `viewer/tests/guards.rs`).
- *Tramas.* La versión antes que el resto de la cabecera (`codes/tests/frames.rs`).
- *Aplicación.* Los rechazos de la frase de coacción, en su orden; la salida reservada y su expediente, en el suyo; el dibujante antes que la lectura del sobre; la página pedida antes que la siguiente; y la conversación importada antes que la página (`app/src/tests/session/duress.rs`, `reserved.rs`, `cases.rs`, `drafting/review_page.rs`).
- *Registro.* Cerrar lo que no es una operación no gasta el límite de ráfaga de nadie (`sealedlines_burst.rs`).

Los que quedan son equivalentes y van uno a uno en «Supervivientes».

### Un criterio para lo que no puede ocurrir

El menor 5 y el punto abierto (b) decían lo mismo: había ramas de error que ninguna entrada alcanza, y se conservaban o se retiraban sin un criterio común. El criterio, que vale para los cuatro crates:

1. **Lo que el esquema, un tipo o una comprobación anterior del propio código ya impide no se comprueba otra vez.** Se quita la rama, y la regla se prueba donde se aplica, por la entrada pública.
2. **Lo que solo puede fallar porque una biblioteca ajena devuelve un resultado se conserva, sin prueba inventada y declarado.** Es la lista de «Pasos sin ejecutar», abajo.
3. **Extraer un campo de un JSON que ya pasó su esquema es conversión a tipo, no una regla.** El `ok_or(Error::Format)` de cada lector de `document` es la única forma de escribirla sin `unwrap`, que el proyecto prohíbe en producción. Se conserva; no tiene prueba propia, porque no hay entrada que la ejecute, y los mutantes de `order` entre dos de ellas son equivalentes.

Con el criterio 1 se retira:

- **Las tres defensas que el esquema ya impone.** El tamaño de la presentación (`document/delivery.rs`; el esquema la limita a 8 388 608 caracteres de un alfabeto de un byte), la posición repetida (`uniqueItems`; el lector comprueba el orden, y `<` pasa a `is_sorted`) y la sal de menos de dieciséis bytes (el esquema exige de 22 a 86 caracteres de base64url). Sus pruebas llamaban al lector con un valor que no había pasado el esquema; ahora leen el documento (`delivery_with_a_repeated_position_or_a_presentation_above_its_limit_breaks_its_schema`, `disclosure_salt_outside_sixteen_to_sixty_four_bytes_breaks_its_schema`). Desaparecen `PRESENTATION_LIMIT` y `SALT_MIN_BYTES`: el número vive en el esquema.
- **La copia alterada de ensayo** (`document/altered.rs`) parte de la entrega ya leída con su tipo (`Delivery.disclosed`, que ahora lleva la sal) y no vuelve a interpretar JSON: sus siete ramas de error no existen. Cambia el texto de cada revelación, no solo el de la primera, que era lo que obligaba a preguntar si había una.
- `SourceCase::delivery` ya no se llama desde ninguna prueba con una posición que el recibo no tiene; `valid_date` no vuelve a mirar el día y el año a cero, que rechaza la lectura de la cabecera (`fields_exist`), y sus dos pruebas, que eran la misma, son ahora una que lee archivos; `Document::validate` y sus brazos de recibo y revelación, que solo alcanzaban las pruebas, salen de producción (`read_document` es soporte de pruebas, con la característica `testing`).
- Serializar la petición propia y la copia alterada ya no puede fallar (`to_string`); el autor de un registro que no es barrera se toma en la misma expresión que dice que no lo es (`transcript/range.rs`); la etapa `Granted` del ejemplo lleva su ampliación (`app/demo.rs`); las revelaciones de una entrega no se reordenan, porque van como el recibo las guarda, y lo afirma una prueba por la vía pública (`delivery_discloses_by_position`); y la gramática de cabecera no ancla un final que la lectura por líneas ya garantiza, con lo que desaparece la prueba que llamaba a `header_of` con dos líneas.

**Pasos sin ejecutar** (criterio 2). Nada los ejecuta fallando y no se ha inventado una prueba: codificar la clave recién generada (`key_encoding`), firmar el recibo (`sd_jwt_issue`), reunir las revelaciones de una entrega (`presentation`), firmarla (`sign`), leer el sobre propio (`envelope`), la comprobación propia de una emisión y la de una entrega (`issuance.self_check_failed` y `delivery.self_check_failed`), `verify_jwt` con un JWS que no es el recibo comprobado (`viewer/verify.rs`), serializar la instantánea de un expediente (`serde_json::to_vec` en los dos `snapshot.rs`) y la línea de un evento (`render_json`). Y tres conversiones que el código anterior garantiza: los `try_from` de `codes/frame.rs::split` tras `check_size`, el `parse` de un grupo de cifras que la gramática limita a cuatro (`whatsapp.rs::number`) y el primer byte del separador de una fecha.

### Arquitectura

1. **Una regla del texto.** `line.rs` tiene las tres piezas: `has_unshowable` (nulo o retorno de carro), `text_shows` (algo que ver y nada de lo anterior) y `text_is_message` (se puede enseñar y cabe). La emisión y el importador usan la tercera, el lector de una revelación la segunda y el lector de Telegram la primera. `text_fits` deja de ser visible fuera del módulo.
2. **El sobre se lee una vez.** `Envelope` guarda los bytes de los que se leyó y dice qué lleva (`carried`). Quien lo tiene no lo vuelve a leer: `ViewerCase::incorporate_envelope`, `verify_initial_envelope` y `SourceCase::preview_request`, que recibe la petición con su tipo (`&Requested`). El expediente de lectura dice si una entrega inicial ya verificada es la suya sin verificarla otra vez (`holds_initial`): aceptar una que ya estaba comprueba dos firmas, no cuatro. Lo afirma `delivery_envelope_is_read_once_and_each_step_verifies_it_once`. Las entradas por bytes (`incorporate`, `verify_initial`) siguen existiendo para quien solo tiene bytes.
   Lo que no cambia, y se dice: el contenido de una entrega se lee una vez sin firma, para saber de qué expediente es (`Envelope::declared`), y otra al verificarla. Y aceptar una entrega la verifica de nuevo contra el expediente guardado, que es deliberado: lo aceptado es lo que se abrió, pero el almacén pudo cambiar.
3. **Los cierres de operación pasan por el límite de ráfaga**, como cualquier evento de su punto de emisión. Ver «El registro».

### El registro

- **Ventana deslizante.** El límite era una ventana fija que empezaba con el primer evento: en un borde dejaba pasar casi el doble (nueve eventos en una décima con un límite de cinco). Ahora ningún intervalo de un segundo, empiece cuando empiece, admite más eventos de un punto que su límite (`no_second_admits_more_than_the_burst_wherever_it_starts`).
- **Tope de bytes del archivo diario.** 64 MiB por archivo (`Config::max_file_bytes`). La línea que lo haría pasar de ahí no se escribe, ni entera ni a medias, y se cuenta en `capped_lines`. El tope es del archivo, no de cada arranque, y al cambiar el día vuelve entero. Pruebas: `sealedlines_cap.rs`, sobre el escritor, y `sealedlines_file_cap.rs`, con el registro instalado sobre una carpeta en la que el archivo de hoy ya existe.
- **La cuenta de lo perdido es de cada registro.** No hay contadores globales al proceso: cada capa tiene su `Monitor`, y el guardián que devuelve `init` lo expone (`Guard::health`). Las pruebas afirman cifras exactas, sin `>=`, y ya no necesitan un binario propio.
- **`sealedlines_messages.rs`** lee el código por sus piezas (nombres, textos y signos) y no por líneas y comillas: ve la comilla protegida antes del hueco, el texto crudo, `message=x`, `message` y `%message` abreviados, `"message" = x`, `span!`, `event!` y los otros dos signos de apertura, e ignora comentarios y textos que parecen una llamada. Sigue las macros propias que envuelven a una de registro (`operation_span!`) y mira sus llamadas. El suelo global de cien llamadas se sustituye por dos listas: las carpetas que registran, que deben aportar al menos una llamada cada una, y las que no; toda carpeta de código está en una de las dos.

### Los demás menores

- **Los dobles en memoria no son más permisivos que sus puertos.** `MemoryGate` anota todas las operaciones del puerto, también las que solo preguntan y las que fallan (`Prepare`, `Exists`, `Opens`, `GuardMatches`, `SetGuard`): «no pidió nada a la puerta» es un diario vacío. `MemoryStore` guarda la clase con la que se reserva cada salida, y una prueba la afirma para la entrega inicial, la petición y la ampliación. `MemoryFiles` modela el archivo que queda publicado y falla al confirmarse (`port_output_published_but_unconfirmed_stays_pending_and_keeps_its_name`).
- **Pruebas que pasaban por otro motivo, que afirmaban de menos o que leían campos privados** (menores 8 y 9). Las dos de `claim_count` son una, con los dos lados y su motivo, y la posición repetida afirma el suyo (`digest`); la entrega de un expediente de la otra versión afirma lo que de verdad la rechaza (es otro recibo), y la que es del mismo recibo y declara otra versión tiene su prueba aparte (`grant_of_the_same_receipt_declaring_another_version_is_a_version_error`); el desplazamiento fijo se afirma con su valor (6); y las salidas pendientes o escritas de `app`, con su recibo y su identificador. Ninguna prueba lee ya un campo privado de un expediente ni llama a `SourceCase::delivery`: el material que la vía pública no deja pedir (la segunda entrega inicial de un mismo recibo, la ampliación con un identificador elegido) se firma aparte con lo que el expediente guarda en su instantánea (`signed_delivery` y `sign_as`, en `source/tests.rs`). Lo único que se mira por dentro son los nombres de los pasos sin ejecutar, que no tienen otra forma de verse.
- **Rechazos sin evento.** `set_date_order(YearFirst)` deja `import.date_order_rejected` con `reason` `not_a_choice`; el que ya existía lleva `fixed_by_file`. Dibujar como códigos una salida reservada que no es un sobre deja `delivery.retry_mismatch` (`step` `document`), sin `mode`, que ahí no se conoce.

### Afirmaciones que no se sostenían

1. «`const`: cada literal entero […] en las constantes de módulo»: corregida arriba y en su sitio.
2. «Cada uno se afirma con su número» (valores publicados): faltaban los cuatro plazos. Ya están.
3. «Todas tenían la misma causa» y el menor 10 de la decimotercera dado por cerrado: quedaban `self_check.rs:119`, `valid_date` y los lectores llamados con valores que no pasan su esquema. Cerrados aquí.
4. `viewer/verify.rs`, «el orden de las comprobaciones es parte del contrato»: dos órdenes no tenían prueba. Ahora `order` los genera todos.
5. `docs/OBSERVABILIDAD.md`: el límite no alcanzaba a `operation.completed` y no acotaba el volumen. Corregido el código y la frase.
6. «Cada documento se lee una vez a un tipo»: cierto como «se convierte a un tipo en un solo sitio». El sobre sí se lee ahora una vez; del contenido de la entrega se dice arriba lo que hay.
7. El comentario de `padded_shape.rs` («es la única prueba que depende del azar»): corregido.

### Cambios de comportamiento

- Dejan de emitirse `request.rejected` con `reason` `document` y `kind`: la fuente recibe la petición ya leída. Lo que no es un sobre lo rechaza su lectura (`document.rejected`) y lo que no es una petición, quien abre el archivo (`exchange.kind_rejected`).
- `import.date_order_rejected` lleva `reason`, y sale también cuando se pide el año primero. `delivery.retry_mismatch` sale al dibujar una salida reservada que no es un sobre.
- `operation.completed` pasa por el límite de ráfaga: más de veinte operaciones del mismo punto en un segundo dejan veinte cierres, y el resto se cuenta y se anuncia.
- El archivo diario deja de crecer a los 64 MiB. `log.incomplete` lleva `capped_lines`, campo nuevo de `SAFE_FIELDS` (es una cantidad).
- `sealedlines_diagnostics::health()` desaparece: la cuenta la da el guardián de `init`.
- La copia alterada de ensayo cambia el texto de todas las revelaciones de la entrega.
- Una entrega con la presentación por encima de su tamaño, con una posición repetida o con una sal corta se rechaza como antes, por su esquema (`PROTO_FORMAT`, `reason` `schema`). Ningún archivo que antes se aceptaba deja de aceptarse, y al revés. Los ejemplos de `examples/interop*` no cambian.

### La medida

Guiones en `planning/mutacion/rustA17/` (local, fuera de Git, con su `LEEME.md`): los de la ronda anterior más los dos operadores. Una sola copia, con su carpeta de compilación, cuatro trabajos de compilación, `ulimit -f` de 4 GiB, plazo por mutante con su grupo de procesos y carpeta temporal propia que se borra en cada ejecución. Control negativo antes de cada tanda: las pruebas de los cuatro crates pasan sin mutar, también `diagnostics` en `--release`.

**Los dos operadores nuevos, sobre los cuatro crates enteros** (commit `419e6e1c`, sin herencia: cada mutante se compiló y se ejecutó en esta ronda):

| Operador | Generados | No compilan | Mueren | Sobreviven | Plazo |
|---|---|---|---|---|---|
| `order` | 312 (`protocol` 215, `app` 91, `diagnostics` 6) | 177 | 103 | 32 | 0 |
| `callint` | 32 (`protocol` 13, `app` 6, `diagnostics` 13) | 0 | 32 | 0 | 0 |

`qr` no tiene dos comprobaciones seguidas ni enteros dentro de llamadas: ninguno de los dos operadores genera nada en él. Los 177 que no compilan son intercambios en los que la segunda comprobación usa lo que la primera define. Los 32 supervivientes de `order` son equivalentes; van uno a uno abajo. Ningún mutante murió por plazo.

**La medida entera, con los veinte operadores y `cargo-mutants`** (mismo commit, sin herencia). La máquina estuvo compartida con otras medidas y la carga llegó a 500 con dieciocho núcleos: se midió en cinco tandas en serie con la misma copia (`g17a` a `g17e` en el `LEEME.md`), no en una pasada. Cada mutante se midió una vez; ninguno quedó sin medir.

| Crate | Generados | No compilan | Mueren | Sobreviven | Sin veredicto |
|---|---|---|---|---|---|
| `protocol` | 5370 | 1655 | 3640 | 75 | 0 |
| `app` | 1670 | 703 | 963 | 4 | 0 |
| `diagnostics` | 995 | 284 | 695 | 15 | 1 |
| `qr` | 37 | 26 | 11 | 0 | 0 |
| **Total** | **8072** | **2668** | **5309** | **94** | **1** |

Ningún mutante murió por plazo. El «sin veredicto» es el mutante inviable de `diagnostics/config.rs:84` que ya constaba (sustituir la configuración por omisión entera por `Default::default()`, que se llama a sí misma).

De los 94 supervivientes, 32 son los de `order` de arriba. De los otros 62:

**Quince no eran equivalentes y se cerraron con una prueba después de la medida.** Tres eran comprobaciones que el cambio de esta ronda había dejado sin prueba, y dos de ellas son de seguridad:

| Superviviente | Qué faltaba | Prueba |
|---|---|---|
| `viewer/mod.rs:245`: borrar `same_receipt` al incorporar una ampliación | Una ampliación de **otro recibo**, firmada por la misma clave y con el identificador de una petición pendiente, entraba. La única prueba del rechazo usaba una entrega inicial, que va por otro camino. No se alcanza con dos expedientes legítimos (cada uno tiene su clave), pero es la comprobación que lo impide | `grant_of_another_receipt_signed_by_the_same_key_is_a_conflict` |
| `app/initial.rs:119`: borrar `holds_initial` | Al dejar de verificar dos veces, que la segunda entrega inicial de un mismo recibo se rechaza solo lo probaba `protocol`; en `app` se podía quitar la llamada | `delivery_second_initial_of_the_same_receipt_is_a_conflict`, con `test_support::second_initial` |
| `transcript/markers.rs:183`: `split_once` por `rsplit_once` | El marcador se busca en la primera línea; ninguna prueba tenía un cuerpo de tres | `imp22_marker_on_the_first_line_is_a_barrier_however_many_follow` |
| `diagnostics/cap.rs:83`, `:59` y `:50` (3) | El vaciado que no llegaba al archivo, y lo que ocupa el archivo de hoy al arrancar. `.date()` sobraba y se quitó | `flushing_reaches_the_file`, `file_of_today_counts_what_it_already_holds_and_nothing_if_it_is_not_there` |
| `diagnostics/config.rs:51` (8) | El tope por omisión no tenía su número | `max_file_bytes == 67_108_864` en `without_variables_there_is_no_file_log_and_seven_files_are_kept` |
| `diagnostics/tests.rs:9` (1) | Un campo que el ayudante de una prueba fijaba sin usarlo; se quitó | — |

**Límite de la medida:** estas quince se cerraron sobre commits posteriores al medido y **no se ha repetido la medida entera**. Se comprobó a mano, aplicando la mutación y ejecutando las pruebas, que mueren las de `viewer/mod.rs`, `app/initial.rs`, `markers.rs`, las dos de `cap.rs` que siguen existiendo y dos de las ocho de `config.rs` (`*` por `+` y 64 por 63). Las pruebas añadidas después y `SourceCase::second_initial`, que solo existe con la característica `testing`, no se han mutado.

**Cuarenta y siete son equivalentes o código sin ejecutar.** Cuarenta y uno ya constaban en esta decisión con el mismo motivo, en otras líneas: los seis `expecting`, `visit_unit` y `Cell::new(None)` de `document/strict.rs`; los tres búferes de `entropy.rs`; `len()` por `chars().count()` en `whatsapp.rs` (6), `telegram.rs:237`, `document/delivery.rs:57` y `:63`, `viewer/verify.rs:167` y `diagnostics/sanitize.rs:78` y `:89`; los cuatro de la gramática de `whatsapp.rs:14`; `markers.rs:175` y `:197`; `line.rs:99`; `document/compact.rs:39`; `diagnostics/lib.rs:189` (`lossy`); `viewer/verify.rs:351`; y los ocho de los eventos `issuance.self_check_failed` (`source/issue.rs:261`–`263`) y `delivery.self_check_failed` (`source/delivery.rs:90`–`92`), que son pasos sin ejecutar. Los seis nuevos:

| Superviviente | Por qué |
|---|---|
| `source/mod.rs:51`: el valor de `JwtSigner::algorithm` (5: vacío, otro texto y tres recortes de `"ES256"`) | Equivalente, **comprobado en el código de la biblioteca**: `affinidi-sd-jwt` 0.2.4 solo usa ese valor para rellenar el `alg` de la cabecera que pasa a `sign_jwt` (`src/issuer.rs:120`), y el `sign_jwt` propio no lo lee: construye la cabecera con `Algorithm::ES256` y solo toma de la recibida el tipo. El método es obligatorio en el rasgo. |
| `document/mod.rs:135`: el brazo `Header` de `read_document` con la expresión del brazo `Envelope` (1) | No es producción: `read_document` solo existe con la característica `testing`, y ninguna prueba lee por él una cabecera válida (las dos que lo usan con `Header` esperan un rechazo anterior). |

### Supervivientes de `order`, uno a uno

Líneas del commit `419e6e1c`. «A → B» es «la comprobación de la línea A pasa detrás de la que acaba en la línea B». Tres motivos, que se nombran en cada fila: **mismo rechazo** (las dos devuelven el mismo error y dejan el mismo evento, o ninguno), **excluyentes** (no hay entrada que falle las dos) y **conversión** (una de las dos es la extracción de un campo que el esquema ya exige, criterio 3: no puede fallar).

| Dónde | Intercambios | Por qué es equivalente |
|---|---|---|
| `source/snapshot.rs` | 209 → 213 | Mismo rechazo: el desplazamiento y la forma del tramo fallan con el mismo error y el mismo paso (`span`). |
| `viewer/verify.rs` | 236 → 237 | Mismo rechazo: las dos son `?` de un cierre que devuelve `None`. |
| `app/session.rs` | 84 → 85 | Mismo rechazo: la política y la repetición rechazan con `create_refused(mode, VaultError::Phrase)`; `Phrase::new` no tiene otro error. |
| `app/session.rs` | 239 → 240 | Mismo rechazo: `DuressError::Phrase` en las dos. |
| `app/session.rs` | 243 → 246 | Excluyentes: si la frase nueva es igual a la actual, la actual ya cumple la política que la nueva cumplió dos líneas antes, y `Phrase::new(current)` no falla. (Con la puerta, que sí puede fallar, el intercambio muere: es la fila de la auditoría.) |
| `document/delivery.rs` | 42 → 43, 42 → 46, 43 → 46 | Conversión y mismo rechazo: versión, clase y posiciones, las tres extracciones con `Error::Format`. |
| `document/delivery.rs` | 43 → 50, 50 → 53, 54 → 55 | Conversión: la clase, el identificador del recibo y la presentación están y tienen su tipo tras el esquema; la otra comprobación de cada pareja (el orden de las posiciones, el tamaño del identificador) es la única que puede fallar. |
| `document/disclosure.rs` | 30 → 31, 30 → 36, 31 → 36, 31 → 40 | Conversión: el esquema fija el nombre a `m001`–`m256` y la forma de la línea; de las cuatro parejas solo pueden fallar la sal (30) y el tamaño del texto (40), que no se cruzan entre sí en estos intercambios. El cruce sal–tamaño no es consecutivo; el de tamaño–contenido (40 → 43) muere. |
| `document/receipt.rs` | 23 → 24 | Conversión y mismo rechazo: total y versión, `Error::Format`. |
| `document/receipt.rs` | 24 → 26 | Conversión: la versión está tras el esquema. |
| `document/receipt.rs` | 35 → 36 | Excluyentes: un resumen repetido es igual a uno anterior, que ya se decodificó bien en su vuelta; no puede estar a la vez mal codificado. |
| `document/envelope.rs` | 61 → 62 | Conversión: la versión está tras el esquema. |
| `transcript/whatsapp.rs` | 241 → 245 | Mismo rechazo: las dos devuelven «no es una cabecera» (`Ok(None)`). |
| `transcript/whatsapp.rs` | 241 → 248, 310 → 317 | La otra no puede fallar: `read_date` y `number` solo fallan si un grupo de cifras no cabe en dieciséis bits, y la gramática los limita a cuatro (es uno de los pasos sin ejecutar). |
| `transcript/whatsapp.rs` | 248 → 252 | Mismo rechazo: `Rejection::Date` en las dos. |
| `transcript/whatsapp.rs` | 341 → 347 | Mismo rechazo y mismo valor: las dos rechazan con `Rejection::Date`; una hora de reloj de doce fuera de 1–12 se rechaza en cualquier orden, y la que está dentro queda igual convertida. |
| `codes/frame.rs` | 61 → 63, 61 → 64, 63 → 64 | Mismo rechazo o la otra no puede fallar: tras `check_size`, las dos conversiones no fallan; y lo que no cabe en ellas es `TooLarge`, lo mismo que dice `check_size`. Un archivo vacío no hace fallar ninguna conversión. |
| `source/consent.rs` | 155 → 158 | Excluyentes: una posición de relleno no lleva mensaje y nunca está a la vista. |
| `transcript/telegram.rs` | 269 → 272 | Excluyentes: una lista no está vacía y por encima de su límite. |
| `viewer/request.rs` | 64 → 67 | Excluyentes: solo hay líneas a la vista en posiciones del recibo. |
| `viewer/mod.rs` | 245 → 246 | Excluyentes: una ampliación ya incorporada es de este recibo, o no se habría incorporado. |
| `transcript/range.rs` | 121 → 122 | Mismo rechazo: las dos son `?` que devuelven `None`, y si hay un primer registro que puede entrar hay un último. |

Son 32: 1 + 1 + 3 + 6 + 4 + 3 + 1 + 5 + 3 + 1 + 1 + 1 + 1 + 1.

### Lo que no se ha comprobado

- **Linux y Windows.** Todo se ejecutó en macOS (Apple Silicon). `scripts/windows-lint.sh` compila y analiza el espacio de trabajo para `x86_64-pc-windows-gnu`, sin ejecutar nada. El tope del archivo diario y la ventana deslizante no tienen código por plataforma.
- **El tope con dos procesos a la vez sobre la misma carpeta.** Cada proceso cuenta lo que el archivo ocupaba al arrancar y lo que él escribe: dos procesos pueden sumar hasta dos veces el tope menos lo que hubiera, y N procesos, N veces. Nada impide abrir la aplicación dos veces; el archivo sigue acotado por el número de instancias, no deja de estarlo.
- **El día del tope y el del nombre del archivo** los calculan el tope y `tracing-appender` por separado, los dos en UTC. No se ha forzado el cambio de día con el registro real; sí con el escritor y un reloj de prueba.

## Cierre de la decimotercera auditoría

Fecha: 26 de diciembre de 2026. La corrección de abajo dejó tres cosas abiertas: el menor 10 a medias, las dos pruebas del menor 14 sin comprobar con mutación y una medida que heredaba 2679 mutantes de la ronda anterior. Aquí se cierran. El resultado vigente es el de esta sección.

### El menor 10: la verificación recibe documentos con tipo

Las ramas que quedaban se probaban llamando a una función privada o forzando un campo porque ninguna entrada las alcanzaba. Todas las de aquella lista tenían la misma causa. (No eran todas las que había: la auditoría 14 encontró tres más, con otras causas, que se cierran en «Un criterio para lo que no puede ocurrir».) Un documento se leía, pasaba su esquema y seguía siendo JSON: quien lo recibía volvía a preguntar, campo a campo, si traía lo que el esquema ya exige. Cada pregunta era una rama con su nombre en el registro, y ninguna podía ejecutarse.

Ahora cada documento se convierte a un tipo en un solo sitio, el módulo `document`, y lo que el esquema exige deja de ser opcional para quien lo recibe. (Decía «se lee una vez»: no era cierto del sobre, que se leía de dos a cuatro veces por acción. Desde el cierre de la auditoría 14 sí lo es del sobre; del contenido de una entrega, ver allí «Arquitectura».)

| Tipo | Qué trae siempre | Qué deja de poder ocurrir |
|---|---|---|
| `Sealed`, lo que lleva un sobre | Una entrega inicial, su entrega firmada y su clave; una ampliación, su entrega; una petición, lo que pide | Verificar un sobre sin entrega, y la clave nula de un sobre inicial |
| `Signed`, la entrega de un sobre | El JWS, con la clase y la versión que declara el sobre | Verificar una entrega con una clase que no es la de su sobre |
| `PublicKey` | Las dos coordenadas, de 32 bytes cada una | La clave sin una coordenada o con una que no se decodifica (paso `key`) |
| `Delivery`, el contenido de una entrega | Versión, clase, recibo, posiciones, presentación y el mensaje de cada revelación con la posición que nombra | La presentación o las posiciones que faltan |
| `ReceiptShape`, lo que declara un recibo | Versión y número de posiciones | `receipt_count` y `receipt_version` |

La conversión de JSON a tipo ocurre en un solo sitio por documento, el lector que aplica las reglas que el esquema no expresa. Con los tipos:

- **Restaurar un expediente de emisión.** `declared_shape` desaparece: el recibo llega con su versión y sus posiciones. `restore_lines` también: los mensajes del tramo salen de la misma lectura que comprueba que la emisión guardada tiene la forma de una entrega, ordenados por posición. Ya no se busca la revelación de cada posición, así que no hay posición sin revelación que rechazar.
- **Emitir.** Cada formato dice en qué recibo cabe un tramo, y el que no cabe en ninguno es el mismo rechazo que el tramo vacío (`line_count`). Desaparecen `Placement::padded`, el paso `bucket` y el desplazamiento de un tramo sin cubo, que constaba como superviviente (`None => 0`). El borrador se valida antes de pedir azar. La emisión con el desplazamiento decidido, que producción no usa, pasa al soporte de pruebas (`source/fixed.rs`).
- **La comprobación propia.** Comparaba lo que leería un destinatario con los mensajes del expediente, y solo podía fallar cambiando esos mensajes desde dentro. Los mensajes de un expediente son los que firmó al emitir o, en uno restaurado, los que se leen de ese mismo recibo: no hay dos copias que puedan discrepar. Se retiran el paso `compare`, la segunda verificación que solo servía para comparar (`self_check_verify`) y `matches_viewer`. Queda lo que sí decide: firmar la entrega de todo el tramo y verificarla como quien la recibe.
- **La verificación.** Las líneas reveladas se leen por revelación y no por posición: cada revelación debe haber quedado, en el recibo que la biblioteca resuelve, en la posición que lleva su nombre, y no puede haber dos con el mismo. Es la misma regla, sin las formas que el esquema del recibo ya impide (una posición que falta, que no es un objeto o que lleva dos miembros). Las posiciones declaradas se comparan con las reveladas, sin contar aparte las revelaciones.

### Lo que un tipo no puede quitar

Una biblioteca que devuelve un resultado puede fallar aunque ninguna entrada lo consiga. No se ha inventado una prueba para esos fallos. Lo que se ha hecho con cada uno:

- **Se unen a un rechazo que sí se alcanza.** Leer la presentación con la biblioteca de SD-JWT y resolver sus revelaciones son un solo paso, `sd_jwt`: la presentación ya se leyó al leer la entrega. Un JWS que no se leyera como compacto no tendría el tipo que toca, y se rechaza como tal (`typ`): el sobre o la entrega que lo traen ya lo leyeron.
- **Se retiran porque el esquema ya lo decide.** El vínculo de clave: el esquema de la entrega exige que la presentación termine tras su última revelación, y una prueba lo afirma por la entrada pública. Desactivar la caducidad y la audiencia en la biblioteca de firma: los esquemas de la entrega y del recibo no admiten esas declaraciones, y otra prueba lo afirma. Los nombres de fallos de firma que la biblioteca no produce con un JWS ya leído (`invalid_token`, `invalid_algorithm`, `other`): quedan los dos que sí produce, la clave que no es un punto de la curva y la firma que no corresponde.
- **Se quedan, con su nombre fijado y sin ejecutarse.** Codificar la clave recién generada (`key_encoding`), firmar el recibo con ella (`sd_jwt_issue`), reunir las revelaciones de una entrega (`presentation`), firmarla (`sign`) y leer el sobre propio (`envelope`). Los pasos de la emisión son ahora un tipo, como ya lo eran los de la entrega, y una tabla afirma el nombre de todos. La prueba que alcanzaba `sd_jwt_issue` con un firmante de clave inválida forzaba un campo, y se retira. Serializar el sobre propio ya no puede fallar.

### Las pruebas

Se borran `source/snapshot/tests.rs`, `source/issue/tests.rs` y `viewer/verify/tests.rs`, que llamaban a funciones privadas, y las pruebas del expediente de lectura que llamaban a `extend_with` con una entrega verificada aparte. Lo que protegían y sigue existiendo se prueba por la entrada pública:

- `viewer/tests/forged.rs`: entregas de un emisor ajeno, con su propia clave y todas sus firmas válidas, que es como llegaría cada una. Una revelación bajo el nombre de otra posición, dos con el mismo nombre, posiciones declaradas que no son las reveladas (cinco combinaciones), una revelación que el recibo no reconoce, el identificador de otro recibo, cada JWS con el tipo del otro, un recibo que no es un recibo, caducidad o audiencia en la entrega y en el recibo, un vínculo de clave, una entrega de otra clase que su sobre y una clave que no es un punto de la curva. Y una segunda ampliación auténtica, distinta de la primera, para una petición ya satisfecha.
- `source/tests/self_check.rs`: el cubo y el desplazamiento de cada tamaño de tramo, en el borde y uno más allá; el borrador que no sirve no pide azar; quien recibe todo el tramo lee los mensajes del expediente, cada uno en su posición; y un expediente restaurado tiene los mensajes de su recibo en orden, se guarden como se guarden.
- **La emisión que no supera su propia comprobación sí se alcanza.** Se daba por inalcanzable y se probaba llamando a la función que la anota. Un mensaje de 8192 caracteres de control cabe en su límite, pero su revelación, con cada carácter escrito como escape, no cabe en el suyo: la emisión falla con `PROTO_INTERNAL` y `issuance.self_check_failed` (`step` `verify`, `error_type` `PROTO_LIMIT`). La prueba lo afirma por `SourceCase::new_v2`. Que ese mensaje acabe en un fallo interno y no en un rechazo del borrador es un defecto que ya existía y que no se corregía aquí. Hacen falta más de cuatro mil caracteres de control en un solo mensaje, que una conversación real no trae, pero el importador solo rechaza el nulo y el retorno de carro suelto: no lo impedía. **Corregido después:** ver «El mensaje cuya revelación no cabe», más abajo; esa prueba ya no existe.

### El menor 14

Las dos pruebas se comprobaron con mutación a mano. La regla es que guardar con una salida ya reservada no la sustituye. Se cambió en el almacén en memoria (`or_insert` por una inserción que sustituye, en `crates/app/src/test_support/store.rs`), se recompiló y fallaron las dos, y solo ellas: `port_memory_store_keeps_an_output_that_is_already_reserved` y `request_repeated_as_codes_keeps_the_output_as_it_was_written`. El archivo se restauró.

### Una prueba que fallaba a veces, y lo que eso dice de la medida anterior

Al pasar el control, `sealedlines_burst` falló una vez. Repetido, el binario fallaba 11 de 200 veces sobre el código de la decimotercera, sin ningún cambio. La causa estaba en el soporte de pruebas: el aviso de lo descartado se escribe al soltar el registro, y `tracing` puede retenerlo un instante en otro hilo mientras revisa qué puntos de emisión interesan. La captura leía las líneas sin esperar. Ahora espera a que el registro se suelte (0 fallos de 600).

Esto afecta a la medida de abajo: un fallo intermitente cuenta como un mutante muerto. En los resultados de la decimotercera, tres mutantes de `diagnostics` constan como muertos por una de esas pruebas y nada tienen que ver con ella (`layer.rs:315`, `layer.rs:205` y `lib.rs:183`). Con la captura corregida mueren por las pruebas que les corresponden. La cifra de entonces no cambia, pero tres de sus muertos no estaban respaldados.

Antes de medir, cada binario de pruebas de los cuatro crates se ejecutó cuarenta veces sin mutar: ningún fallo.

### Cambios de comportamiento

- **Un borrador que no se puede emitir se rechaza antes de pedir azar.** Antes se sorteaba el desplazamiento y después se validaba. Solo se nota si la fuente de azar falla y además el borrador no sirve: el resultado es ahora el rechazo del borrador (`PROTO_DRAFT`) y no un fallo interno.
- **Del registro desaparecen valores que ninguna ejecución podía producir.** En `signature.rejected`, los pasos `key`, `presentation`, `key_binding` y `receipt_count`, el motivo `compact` y las clases `invalid_token`, `invalid_algorithm` y `other`. En `case.restore_failed`, los pasos `receipt_count`, `receipt_version`, `self_check_verify` y `self_check_compare`. En `issuance.failed`, el paso `bucket`. En `issuance.self_check_failed` y `delivery.self_check_failed`, los pasos `encode` y `compare`.
- Nada más cambia para quien usa la aplicación: ni formatos, ni esquemas, ni ejemplos, ni textos, ni la API IPC. `examples/interop/` no se ha tocado. La API pública del crate conserva sus nombres; `DeliveryKind` se define ahora junto a `Operation` y se exporta desde el mismo sitio.

### Resultado

Sobre `70715990`, con los dieciocho operadores y los cuatro crates enteros. **No se hereda nada:** los 7584 mutantes se midieron en esta pasada, 6916 por esquema y 668 uno a uno, con una sola copia del árbol.

| Operador | Mutantes | Muertos | Supervivientes | No compilan | Inviable | Mueren solo en publicación |
|---|---|---|---|---|---|---|
| Los de `cargo-mutants` | 1657 | 1364 | 7 | 286 | 0 | 0 |
| `clause` | 137 | 133 | 0 | 4 | 0 | 0 |
| `cond` | 374 | 372 | 0 | 2 | 0 | 4 |
| `stmt` | 312 | 294 | 0 | 18 | 0 | 0 |
| `const` | 335 | 323 | 3 | 9 | 0 | 0 |
| `regex` | 176 | 172 | 4 | 0 | 0 | 0 |
| `list` | 279 | 255 | 0 | 24 | 0 | 0 |
| `str` | 1243 | 1220 | 0 | 23 | 0 | 3 |
| `serde` | 4 | 4 | 0 | 0 | 0 | 0 |
| `letelse` | 36 | 8 | 0 | 28 | 0 | 0 |
| `tail` | 498 | 150 | 0 | 347 | 1 | 1 |
| `arm` | 452 | 351 | 0 | 101 | 0 | 0 |
| `let` | 377 | 215 | 1 | 161 | 0 | 0 |
| `jump` | 2 | 2 | 0 | 0 | 0 | 0 |
| `chain` | 1473 | 171 | 1 | 1301 | 0 | 0 |
| `unit` | 96 | 10 | 13 | 73 | 0 | 0 |
| `bound` | 23 | 22 | 0 | 1 | 0 | 0 |
| `affix` | 110 | 73 | 3 | 34 | 0 | 0 |
| **Total** | **7584** | **5139** | **32** | **2412** | **1** | **8** |

| | Mutantes | Muertos | Supervivientes | No compilan | Inviable |
|---|---|---|---|---|---|
| `protocol` | 5139 | 3581 | 29 | 1529 | 0 |
| `app` | 1545 | 924 | 0 | 621 | 0 |
| `diagnostics` | 863 | 623 | 3 | 236 | 1 |
| `qr` | 37 | 11 | 0 | 26 | 0 |

Los muertos incluyen los ocho que mueren solo en publicación. Ningún plazo agotado y ninguno sin recompilar. Un mutante idéntico de `cargo-mutants` y de un operador propio cuenta una vez, como de `cargo-mutants`: por eso `arm` y `bound` constan con menos mutantes que en la tabla de abajo, que repartía los repetidos según la medida de la que heredaba.

Frente a la decimotercera: de 7773 mutantes a 7584, porque hay menos código, y de 38 supervivientes a 32. Los cuatro operadores de la decimotercera no cambian (18 supervivientes entonces, 17 ahora). Las nueve mutaciones de su auditor siguen muriendo. `app` y `qr` dan exactamente las mismas cifras que con herencia, y `diagnostics` también, ahora con sus muertos respaldados.

| Operador | Supervivientes en la decimotercera | Ahora |
|---|---|---|
| Los de `cargo-mutants` | 7 | 7 |
| `const` | 4 | 3 |
| `regex` | 4 | 4 |
| `str` | 3 | 0 |
| `arm` | 1 | 0 |
| `let` | 1 | 1 |
| `chain` | 1 | 1 |
| `unit` | 13 | 13 |
| `affix` | 4 | 3 |
| Los demás | 0 | 0 |
| **Total** | **38** | **32** |

**Un incidente de la medida.** A las 18:51, con 380 de los 668 mutantes uno a uno medidos, el disco se quedó sin espacio por el trabajo de otra sesión y el guion se detuvo al restaurar un archivo. Se restauró la copia desde el árbol de referencia, se descartaron ese resultado y los veinte anteriores y se midieron de nuevo. Ningún resultado guardado contiene un error de disco, y todos los que constan como «no compila» son errores del compilador.

### Supervivientes, uno a uno

Treinta y dos, y un mutante inviable. Ninguno decide un rechazo que una entrada pueda alcanzar: todos son equivalentes. De los 38 de la decimotercera salen seis: el desplazamiento de un tramo sin cubo (`source/issue.rs:62`) y la búsqueda de la revelación de una posición (`source/snapshot.rs:255`), que ya no existen; los tres del nombre `key_encoding`, que ahora fija la tabla de pasos; y `Header => Ok(())` (`document/mod.rs:76`), que muere porque el brazo vecino es ya un lector que rechaza una cabecera. No entra ninguno nuevo.

| Mutante | Motivo |
|---|---|
| `document/strict.rs:94` y `transcript/telegram.rs:47`, `:83`, `:130`, `:158`, `:181`: el cuerpo de `expecting` (6, `cargo-mutants`) | Texto que `serde` añade a un mensaje que no sale del módulo: se reduce a un motivo fijo o a `ImportError::Json`. El método es obligatorio en el rasgo `Visitor`. |
| `document/strict.rs:109`: `visit_unit` por `Ok(Default::default())` (`cargo-mutants`) | Equivalente: el valor por omisión de `serde_json::Value` es `Null`. |
| `entropy.rs:39`, `:44` y `:57`: `[0; N]` por `[1; N]` (3, `const`) | Equivalentes: la fuente de azar sobrescribe el búfer entero antes de que nadie lo lea. |
| `transcript/whatsapp.rs:14`: `{1,4}` por `{1,5}` en el primer y en el tercer campo de la fecha (2, `regex`) | Equivalentes: `year_position` solo admite campos de hasta dos cifras o de cuatro y descarta el de cinco con el mismo resultado que si la gramática no casara. |
| `transcript/whatsapp.rs:14`: cada uno de los dos separadores `[/.\-]` por `.`, por separado (2, `regex`) | Equivalentes uno a uno: `read_header` exige que los dos separadores sean iguales, y el que no se muta sigue exigiendo su clase. Los dos a la vez no lo serían, y tienen su caso. |
| `document/strict.rs:40`: `Cell::new(None)` por `Default::default()` (`let`) | Equivalente: es el mismo valor. |
| `transcript/whatsapp.rs:282`, `:284`, `:286` (3) y `:316`: `len()` por `chars().count()` en los campos de una fecha (6, `unit`) | Equivalentes: los campos son grupos `[0-9]` de la gramática, que solo casan cifras ASCII. Un byte por carácter. |
| `document/delivery.rs:54`, `:59` y `:65`: `len()` por `chars().count()` en la presentación, el recibo y cada revelación (3, `unit`) | Equivalentes: el esquema de la entrega, que se aplica antes, solo admite en la presentación letras ASCII, cifras, `_`, `-`, `.` y `~`. El límite en bytes sí se prueba donde el texto puede no ser ASCII. |
| `transcript/telegram.rs:237`: `date.len()` por `chars().count()` (`unit`) | Equivalente: la cláusula siguiente exige que cada byte sea una cifra o un separador ASCII. |
| `viewer/verify.rs:88`: `outer.len()` por `chars().count()` en el campo `bytes` de `signature.verified` (`unit`) | Equivalente: es un JWS compacto ya verificado, que el esquema del sobre limita a ASCII. |
| `diagnostics/sanitize.rs:77` y `:88`: `value.len()` por `chars().count()` (2, `unit`) | Equivalentes: un identificador corto y la forma de un UUID exigen después que todos los bytes sean ASCII. |
| `transcript/markers.rs:175` y `:196`: `trim_end_matches` por `trim_matches` (2, `affix`) | Equivalentes: en la primera el texto ya llega recortado por delante; en la segunda solo se mira cómo termina. |
| `line.rs:77` (antes `:60`): `find` por `rfind` al leer el nombre de una operación (`affix`) | Equivalente: los tres nombres son distintos, y solo uno puede coincidir. |
| `diagnostics/lib.rs:137`: sin `.lossy(true)` (`chain`) | Equivalente con la biblioteca fijada, y **comprobado en su código**, no de memoria: en `tracing-appender` 0.2.6, `src/non_blocking.rs:232`, `NonBlockingBuilder::default()` pone `is_lossy: true`. Se conserva porque descartar en lugar de detener es la decisión, y no debe depender del valor por omisión de una versión; el descarte tiene su prueba (`sealedlines_dropped.rs`). |
| `diagnostics/config.rs:76`: el valor de `impl Default` por `Default::default()` (`tail`, inviable) | El mutante se llama a sí mismo y desborda la pila. No dice nada de las pruebas. |

### Lo que sigue abierto

- **Reglas propias de un documento que su esquema también impone.** `document/tests/shape.rs` y `document/tests/delivery.rs` las prueban llamando al lector del documento (`receipt::read`, `disclosure::read`, `delivery::read`, `decode`) con un valor que no ha pasado el esquema: la sal de menos de dieciséis bytes, la presentación por encima de su tamaño, la posición repetida. No son funciones privadas del módulo que las prueba, pero es la misma idea que el menor 10 señalaba, y no estaban en su lista. `transcript/whatsapp/tests.rs` hace lo mismo con una cabecera de varias líneas. No se han tocado.
- **Los cinco pasos sin ejecutar** de «Lo que un tipo no puede quitar». La tabla fija su nombre; nada los ejecuta. Desde la corrección de abajo, tampoco nada ejecuta el fallo de la comprobación propia de una emisión.
- **La copia alterada de ensayo** (`document/altered.rs`) sigue leyendo JSON y conserva ramas que una entrega ya leída no alcanza, con sus pruebas sobre `altered_presentation`.
- ~~El mensaje que cabe en su límite y no en el de su revelación.~~ Corregido: ver la sección siguiente.
- Vale lo que dice «Lo que sigue sin mutar» de la corrección de abajo, salvo la herencia: ya no se hereda nada.

### El mensaje cuya revelación no cabe

Fecha: 26 de diciembre de 2026, después del cierre. Corrige el defecto que «Las pruebas» y «Lo que sigue abierto» dejaban dicho.

**El defecto.** Un mensaje cabía en su límite (8192 bytes) y no en el de su revelación. La revelación lleva el texto escrito como cadena JSON, y ahí un carácter de control que no sea salto de línea, tabulador, retroceso o salto de página ocupa seis bytes (`\u0001`). Con más de unos cuatro mil, la revelación pasaba de los 32 768 caracteres que admite quien la lee, y la emisión fallaba en su propia comprobación con `PROTO_INTERNAL`, como si el programa tuviera un defecto, cuando lo que no servía era el borrador.

**La regla.** Una sola, `line::text_fits`, que usan la emisión (`source/issue.rs`) y el importador (`transcript/record.rs`): el texto cabe en `TEXT_LIMIT` y, escrito como cadena JSON, en `ESCAPED_TEXT_LIMIT`, que es el doble (16 384 bytes sin contar las comillas). Lo mide el mismo codificador que escribe la revelación (`serde_json`), no una tabla de escapes copiada que pudiera separarse de él. El doble es justo lo que ocupa un texto de 8192 comillas, barras inversas o saltos de línea: ningún texto sin caracteres de control de seis bytes cambia de suerte. Quien lee no cambia: sigue admitiendo todo lo que cabe en una revelación.

**La aritmética, comprobada emitiendo.** La revelación es `["<sal>","mNNN",{"alias":"A","text":"…"}]`: 57 bytes más el texto escrito, con la sal de 22 caracteres que genera la biblioteca. Con 16 384 son 16 441 bytes de JSON y 21 922 caracteres en base64url, de 32 768. `source/tests/issuance.rs` lo afirma por la API pública: el texto que más llena su revelación (2730 caracteres U+0001 y cuatro letras) se emite, viaja en una revelación de 21 922 caracteres y quien la recibe lee el mismo texto; con un byte más, un carácter de control más o tres letras de dos bytes más, se rechaza como borrador (`issuance.rejected`, motivo `line`) sin `issuance.self_check_failed`. El tramo de 256 mensajes así, el mayor que se puede emitir, cabe en la presentación y en el archivo, y se lee entero. Y todos los caracteres de Unicode menos el nulo y el retorno de carro, repartidos en mensajes que caben, se emiten y se leen igual: ningún carácter por sí solo hace ilegible una emisión.

**La comprobación propia de la emisión vuelve a no tener entrada.** Se queda, como defensa: una emisión que no se pudiera leer no debe existir, falle lo que falle. La prueba que la alcanzaba con ese mensaje se retira, porque ahora afirmaría algo falso, y no se sustituye por una que llame a la función que anota el fallo ni por una puerta en el código de producción: eso es lo que el menor 10 señalaba. El soporte de pruebas que existe (`source/fixed.rs`, `source/legacy.rs`) tampoco la alcanza: valida el desplazamiento antes de firmar. El nombre del paso (`verify`) sigue en la tabla de pasos; el del evento, `issuance.self_check_failed`, no lo fija ninguna prueba.

**Cambios de comportamiento.**

- Al emitir, un mensaje de hasta 8192 bytes cuya forma escrita pasa de 16 384 se rechaza con `PROTO_DRAFT` antes de pedir azar; si pasaba de 24 519, que es donde la revelación deja de caber (por aritmética: 24 576 bytes de JSON menos los 57 fijos; no se ha medido ese borde en el código anterior), antes fallaba con `PROTO_INTERNAL` después de firmar. **Entre 16 385 y 24 519 antes se emitía y ahora se rechaza:** es el precio de un límite que se puede decir en una frase y que deja margen. Solo le ocurre a un mensaje con caracteres de control de seis bytes: entre letras corrientes hacen falta 1639; uno solo basta si el resto son 8191 comillas, barras o saltos.
- Al importar, ese mensaje es una barrera: no se puede elegir ni cruzar, como el que pasa de 8192 bytes (`IMP_BARRIER`).
- Formatos, esquemas, ejemplos y lectores no cambian. Un recibo emitido antes con un mensaje de entre 16 385 y 24 519 bytes escritos se sigue verificando, y el expediente que lo guarda no pasa por la regla al abrirse ni al ampliarse: `text_fits` solo se llama al emitir y al importar. Esto último se afirma por lectura del código; no hay un expediente así guardado con el que probarlo.

**Medida parcial.** No es una medida entera: sobre `87875c72` se midieron, con los dieciocho operadores, solo los cuatro archivos de producción que cambian (`limits.rs`, `line.rs`, `source/issue.rs`, `transcript/record.rs`); el resto vale por la medida entera de arriba, sobre `70715990`, y no se ha repetido. Guiones y resultados en `planning/mutacion/rustA15/`.

| | Mutantes | Muertos | Supervivientes | No compilan |
|---|---|---|---|---|
| Los cuatro archivos en la medida entera | 356 | 262 | 1 | 93 |
| Los cuatro archivos ahora | 372 | 272 | 5 | 95 |
| Total, con el resto heredado de la medida entera | 7600 | 5149 | 36 | 2414 |

284 por esquema y 88 uno a uno; ningún plazo agotado, ninguno sin recompilar, y el control negativo pasa. El total incluye el mutante inviable de `diagnostics`. Los supervivientes son el que ya constaba (`line.rs:77`, antes `:60`) y cuatro nuevos, que no son equivalentes sino **código sin ejecutar**:

| Mutante | Motivo |
|---|---|
| `source/issue.rs:263`: sin la anotación de `issuance.self_check_failed` (`stmt`) y `:265`: el nombre del evento vacío, sin su primera letra y sin la última (3, `str`) | La comprobación propia de una emisión no falla con ninguna entrada. Antes los mataba la prueba del mensaje que no cabía, que era un defecto. Sobreviven porque nada ejecuta esas líneas, no porque dé igual lo que digan: si un defecto futuro las alcanzara, el nombre del evento no tiene prueba. |

Todas las mutaciones de la regla nueva mueren: cada operando de `text_fits`, sus dos comparaciones, las dos constantes y la suma de las comillas, y `len()` por `chars().count()` en las dos medidas.

### Una restauración por paso y el recibo comprobado una vez

Fecha: 26 de diciembre de 2026. La corrección es la [decisión 0049](0049-una-restauracion-por-paso-y-el-recibo-comprobado-una-vez.md); aquí queda su medida.

**Medida parcial.** Sobre `b8d63768` se midieron, con los dieciocho operadores, los catorce archivos de producción del dominio que cambian; el resto vale por la medida entera de arriba, sobre `70715990`, con la parcial de `87875c72`, y no se ha repetido. Guiones y resultados en `planning/mutacion/rustA16/`.

| Archivo | Mutantes | Muertos | Supervivientes | No compilan | En la medida entera (mutantes / muertos / supervivientes) |
|---|---|---|---|---|---|
| `app/cases.rs` | 62 | 26 | 0 | 36 | 52 / 25 / 0 |
| `app/export.rs` | 83 | 55 | 0 | 28 | 82 / 55 / 0 |
| `app/grant.rs` | 80 | 33 | 0 | 47 | 80 / 33 / 0 |
| `app/import.rs` | 132 | 70 | 0 | 62 | 132 / 70 / 0 |
| `app/initial.rs` | 63 | 25 | 0 | 38 | 63 / 25 / 0 |
| `app/request.rs` | 39 | 8 | 0 | 31 | 36 / 10 / 0 |
| `app/retry.rs` | 107 | 54 | 0 | 53 | 102 / 54 / 0 |
| `protocol/document/compact.rs` | 60 | 46 | 1 | 13 | 56 / 43 / 0 |
| `protocol/document/mod.rs` | 144 | 94 | 0 | 50 | 139 / 94 / 0 |
| `protocol/source/mod.rs` | 130 | 62 | 0 | 68 | 130 / 62 / 0 |
| `protocol/source/snapshot.rs` | 310 | 212 | 0 | 98 | 308 / 211 / 0 |
| `protocol/viewer/mod.rs` | 137 | 91 | 0 | 46 | 137 / 91 / 0 |
| `protocol/viewer/snapshot.rs` | 163 | 109 | 0 | 54 | 162 / 108 / 0 |
| `protocol/viewer/verify.rs` | 229 | 127 | 2 | 100 | 209 / 116 / 1 |
| **Total** | **1739** | **1012** | **3** | **724** | 1688 / 997 / 1 |

1730 por esquema y 9 uno a uno; ningún plazo agotado y el control negativo pasa. En `app/request.rs` hay dos muertos menos porque dos mutantes que antes compilaban ya no lo hacen: los casos de uso devuelven el expediente, y un cuerpo sustituido por `Ok(())` no tiene ese tipo.

Tres supervivientes. Uno ya constaba; los otros dos son nuevos:

| Mutante | Motivo |
|---|---|
| `viewer/verify.rs:152` (antes `:88`): `outer.len()` por `chars().count()` (`unit`) | El que ya constaba: es un JWS compacto ya verificado, limitado a ASCII. |
| `document/compact.rs:41`: `SEGMENTS + 1` por `SEGMENTS + 2` (`const`) | Equivalente: con cualquier número de trozos mayor que tres el veredicto es el mismo, y lo que se reserva sigue sin depender del texto. Lo que se fija es que no se pidan tres (un cuarto segmento se pegaría al tercero y se rechazaría por otra razón, y esa mutación muere) ni todos (la prueba de memoria). |
| `viewer/verify.rs:336`: `jws != self.compact` forzado a `false` (`cond`) | **Código sin ejecutar**, no equivalente. Es la negativa a entregar a la biblioteca de SD-JWT el contenido de un JWS que no sea el recibo comprobado. La biblioteca pide siempre el JWS de la presentación que acaba de leer, que es ese recibo: ninguna entrada llega a la rama. Se queda como defensa ante una versión de la biblioteca que pidiera otra cosa, y no se le inventa una prueba que llame al método por dentro. Si un día se alcanzara, lo que la biblioteca recibe no tiene prueba. |

Todas las mutaciones de la regla nueva mueren: cada operando de «misma clave y mismos bytes», la conjunción por una disyunción, las dos igualdades negadas y el filtro entero. Las matan las pruebas que cuentan lecturas del recibo (un registro que nunca recuerda) y las dos que alcanzan lo que no se debe recordar (un recibo distinto con la misma clave, y el mismo con otra).

**`desktop`, fuera de esta decisión.** El cambio toca también cuatro archivos de `crates/desktop/src/handlers`, que no son del dominio ni de esta medida. Se midieron aparte solo los mutantes de las líneas que cambian: 71 de los 838 de esos archivos, con las pruebas de `sealedlines-desktop`. 24 muertos, 45 que no compilan y 2 supervivientes, los dos en `handlers/mod.rs` y los dos por la misma falta, que ya existía: ninguna prueba miraba qué queda en pantalla cuando una salida comprometida no llega a escribirse (`:281`) ni cuando no se puede dibujar como códigos (`:288`). Tienen ahora cada uno su prueba (`pending_export_shows_the_case_as_it_was_saved` y `reserved_output_that_cannot_be_drawn_stays_in_the_case_on_screen`, en `crates/desktop/src/tests/restores.rs`), y con cada una de las dos sentencias borrada a mano falla la suya y solo ella. Esa comprobación es a mano: la copia de medida ya no existía y los dos mutantes no se han vuelto a pasar por el guion. `store` no cambia en producción.

## Corrección (decimotercera auditoría)

La decimotercera auditoría (A, sobre `a763a8b0`, idéntico en este alcance a `a8d8575e`) dio 10 en arquitectura y 9 en código, con tres bloqueantes, los tres de pruebas, y dieciséis menores. No encontró defectos funcionales. Aplicó 37 mutaciones a mano, casi todas de las formas que esta decisión listaba como «sin operador», y nueve sobrevivieron. Corrige esta decisión en tres puntos, y en los tres tiene razón.

### Qué decía de más esta decisión

**El criterio de la sección 1 no estaba cumplido para las formas sin operador.** La decisión decía que las mutaciones de la auditoría anterior con esas formas morían y que no había medida sistemática de ellas. Las dos frases eran ciertas, y juntas dejaban creer que los rechazos estaban cerrados. No lo estaban: quitar una llamada de una cadena, cambiar la unidad de una medida y mover el borde de una comparación seguían sin medirse, y ahí estaban las nueve. Es la quinta auditoría seguida que encuentra reglas sin prueba donde la técnica anterior no miraba.

**`source/delivery.rs:157` no era un superviviente equivalente: era código que sobraba.** El paso `selection` comparaba las posiciones y el recibo de lo recién verificado con los del expediente, y `verify` ya decide las dos cosas justo antes. Esta decisión retiró por ese motivo la cláusula gemela del lector y conservó esta. Se retira, con su paso `selection`.

**`app/demo.rs:338` tampoco era equivalente: faltaba una costura.** Una entrega que el lector ya tiene no es un rechazo, y no había forma de presentársela desde una prueba. Ahora la hay, `Demo::present`, y la prueba que la usa hace fallar esa mutación.

### Cuatro operadores más

Los mismos guiones, con cuatro operadores para las formas que el auditor usó:

| Operador | Qué hace |
|---|---|
| `chain` | Quita cada llamada a método de una cadena (`x.trim().len()` → `x.len()`). Además, por sentencia, quita a la vez todas las llamadas al mismo método (los dos lados de `a.f().eq(b.f())`). Donde quitar la llamada cambia el tipo, pone en su sitio la conversión sin efecto: `to_lowercase`, `to_uppercase` y sus variantes ASCII pasan a `to_owned`, y `nfc`, `nfd`, `nfkc` y `nfkd` a `chars`. |
| `unit` | Cambia la unidad de una medida de texto: `.len()` por `.chars().count()` y al revés, una a una y todas las `.len()` de una sentencia. |
| `bound` | Mueve el borde de una comparación: `>=` por `>`, `>` por `>=`, `<=` por `<` y `<` por `<=`. `cargo-mutants` ya daba `>` por `>=` y `<` por `<=`, no los otros dos; un mutante idéntico cuenta una vez. |
| `affix` | Cambia el extremo que mira un método de texto: `starts_with`, `ends_with` y `contains` entre sí; `strip_prefix` por `strip_suffix`; `trim`, `trim_start` y `trim_end` entre sí, y lo mismo sus `_matches`; `find` por `rfind`; `split_once` por `rsplit_once`; `first` por `last`. Uno a uno y todos los del mismo nombre de una sentencia. |

Lo que estos operadores no generan, a propósito:

- `chain` no quita las conversiones que, cuando el código compila sin ellas, dan el mismo valor: `clone`, `to_owned`, `to_string`, `into`, `as_ref`, `as_mut`, `as_str`, `as_slice`, `as_bytes`, `as_deref`, `borrow`, `iter`, `into_iter`, `copied`, `cloned`, `by_ref`, `to_vec`, `into_owned`, `to_path_buf`, `as_path`, `into_bytes`, `to_str`, `unwrap` y `expect`.
- `affix` no cambia `x.trim().is_empty()` por un solo lado, ni con `trim_matches`: un texto que queda vacío recortando un extremo es todo él recortable, y vale lo mismo.

**Validación.** Sobre `a763a8b0`, antes de ningún arreglo: el árbol sin mutar pasa en la copia de medida, también `diagnostics` en publicación. Las nueve mutaciones que el auditor da por supervivientes salen de los operadores y sobreviven las nueve; la de `.nfc()`, con la conversión sin efecto en su sitio, porque quitada sin más no compila. Ningún resultado se aceptó sin `Compiling <crate>` en la salida: `SINRECOMPILAR` es cero.

**Antes.** Los cuatro operadores nuevos sobre `a763a8b0`:

| Operador | Mutantes | Muertos | Supervivientes | No compilan |
|---|---|---|---|---|
| `chain` | 1529 | 150 | 21 | 1358 |
| `unit` | 100 | 3 | 20 | 77 |
| `bound` | 71 | 66 | 4 | 1 |
| `affix` | 112 | 51 | 25 | 36 |
| **Total** | **1812** | **270** | **70** | **1472** |

Por crate: `protocol` 47 supervivientes de 1240, `app` 9 de 356, `diagnostics` 14 de 197 y `qr` ninguno de 19. De los 340 mutantes que compilan sobrevivía uno de cada cinco.

### Los tres bloqueantes

**1. Reglas que se podían cambiar sin que fallara una prueba.** Las nueve del auditor y las demás que dio la medida: 70 supervivientes de los operadores nuevos. Lo que se añadió, por lo que era:

- *La unidad de cada límite.* El rótulo cuenta caracteres: 64 letras de dos bytes se emiten y 65 no. El texto de un mensaje, el autor de Telegram, la frase de un almacén, un JWS compacto y su cabecera cuentan bytes: lo que pasa del límite en bytes sin pasarlo en caracteres se rechaza, y lo que cabe justo en bytes se admite. El tamaño que deja en el registro un compacto rechazado son sus bytes.
- *El borde.* Una vista de consentimiento vence en el instante exacto en que se cumple su plazo y se firma un nanosegundo antes; las dos pruebas usan una sola lectura del reloj, y no dos como antes. La ventana de ráfaga del registro se cierra al segundo exacto. El relleno puede ser la última posición del recibo, la que coincide con su número de posiciones.
- *El extremo.* Un NUL o un retorno de carro se rechazan estén al principio, en medio o al final, en un archivo y en el texto de un mensaje. La búsqueda encuentra un trozo de la etiqueta. Una ubicación es su palabra al principio y el enlace justo detrás; una marca de edición, el final del mensaje.
- *Lo que se normaliza.* Dos etiquetas que solo cambian en un espacio de un extremo, en las mayúsculas o en la forma de composición se avisan como parecidas, lleve la diferencia la primera o la segunda. Un autor de Telegram se lee sin las marcas de dirección que lo rodean. Un marcador seguido de una marca de dirección y un punto sigue siendo barrera. Los valores de configuración del registro se leen sin sus espacios. La búsqueda encuentra con minúsculas lo escrito con mayúsculas.
- *Registro.* Un documento rechazado por otro que lleva dentro consta una vez y lo dice el de dentro, también el recibo y cada revelación de una entrega. Con una operación dentro de otra, el evento es de la de dentro. Crear un almacén con una frase bien repetida que no cumple la política deja su aviso. La vista de una ampliación dice sus bytes.
- *Forma.* Una versión que no es un número no es «otra versión»: es un rechazo de forma.

**2. Pruebas de contrato sobre un estado que la API no produce.** Las pruebas del lector insertaban la petición pendiente a mano, sin crearla. Ahora la hace `ViewerCase::make_request` con una fuente de azar que repite los bytes del identificador del ejemplo, y se comprueba que la petición creada es, campo a campo, la del ejemplo. Vale para el ejemplo v1, el v2 y los vectores de otras plataformas. `examples/interop/` no cambia. La revisión que afirman V05, V10 y las pruebas de registro cuenta ahora la petición: es una más que antes, que es lo que ocurre de verdad.

**3. Rechazos afirmados sin decir cuál.** El error público agrupa comprobaciones: seis bajo `ImportError::Header`, cuatro bajo `Encoding`, cinco bajo `Json`, y las de cada documento bajo `Format`, `Profile` o `Limit`. Se valoró llevar el motivo al tipo y se descartó: la persona recibe la misma indicación en todas las de un grupo, la interfaz traduce el código y no debe depender de cada regla, y el contrato IPC tiene prueba dorada. El motivo ya es observable como nombre fijo en el registro (`reason` de `import.rejected`, `kind` y `reason` de `document.rejected`, `step` de los demás), sin texto de terceros ni datos. Cada prueba afirma ahora ese motivo junto al error: las del importador, con una tabla de línea y motivo; las de contrato, con el documento y la regla. Los `is_err()` de las pruebas de los cuatro crates sobre un error que distingue reglas afirman ahora el error exacto.

Al hacerlo aparecieron dos pruebas que no probaban lo que decían. Una entrega «manipulada» del recorrido completo se rechazaba por su forma y no por su firma: el byte cambiado caía donde el base64 deja de ser canónico. Y un daño en lo guardado caía en material aleatorio y su resultado se descartaba. Las dos son ahora deterministas y afirman su error.

### Los dieciséis menores

1. **Marcas de dirección ante una cabecera.** Cambio de comportamiento, abajo.
2. **`OWN_TARGET` sin delimitador.** Un objetivo es propio si es `sealedlines` o sigue con `::` o con `_`, que es lo que emiten el ejecutable y los crates. Una tabla prueba los que llegan y otra los que no (`sealedlinesx::y`, `otra::sealedlines`, `sealedlines-app`…).
3. **0042, sección 6.** Corregidas las tres líneas.
4. **`source/delivery.rs:157`.** Retirado, arriba.
5. **`app/demo.rs`.** `Demo::present` y su prueba, arriba.
6. **Separadores repetidos.** `format.rs` define una vez el separador de un JWS, el de una presentación, cómo se toma su recibo y los elementos de una revelación; los seis sitios los usan.
7. **`captures[GRUPO]`.** Todos los grupos se leen con `.get()`.
8. **Un `use` entre constantes.** Movido.
9. **Texto `Display` de la biblioteca de SD-JWT.** Las dos pruebas afirman la variante y el código estable que este crate pone en ella.
10. **Ramas inalcanzables probadas forzando campos o llamando a funciones privadas.** Cerrado en parte; ver «Lo que no se cierra».
11. **Privacidad del registro sin caso.** Un campo fuera de lista puesto en una operación, al abrirla o después, sale tachado en `operation.completed`. La redacción se prueba también en formato de texto. Y `sealedlines_messages.rs` lee el código de producción del espacio de trabajo y falla si el mensaje de un evento se compone con datos; los dos mensajes que se elegían con `"{}"` se dan ahora como campo, desde el único archivo que la prueba admite.
12. **Retención.** La prueba afirma los tres archivos que quedan, no «tres o menos».
13. **Nombre real en un dato de prueba.** Sustituido por uno ficticio.
14. **Una salida reservada no se sustituye.** Lo dice el puerto, y lo prueban el doble en memoria y el caso de uso.
15. **Duplicación y nombres en pruebas.** Se borran las dos pruebas repetidas, `revealed()` y el borrador de 40 líneas viven una vez, el orden que prometía `exports.rs` se afirma y la cláusula muerta de `permissions.rs` se quita.
16. **Pruebas que dependían del azar.** Arriba el daño en lo guardado. Las fuentes v2 de las pruebas se emiten con el desplazamiento fijado; solo sortea la prueba que mira el sorteo, por la vía pública.

No se discrepa de ninguno.

### Cambios de comportamiento

- **Una línea que parece cabecera se rechaza lleve las marcas de dirección que lleve.** La línea dudosa admitía hasta dos marcas, las mismas que una cabecera. Con tres, una cabecera válida quedaba como texto del mensaje anterior, con los avisos `Continuation` e `Invisible`, y una mal formada se adjuntaba en vez de rechazarse. Ahora admite cualquier número: con más de dos, el archivo se rechaza con `IMP_HEADER` (`reason` `header`). La prueba que consagraba lo contrario (`imp20_header_admits_up_to_two_direction_marks_before_it`) afirma el rechazo con tres, cuatro y siete marcas. Una cabecera sigue admitiendo hasta dos.
- **El registro deja de admitir objetivos que solo empiezan por `sealedlines`.** Ningún crate propio ni dependencia se llama así; no cambia ningún evento que se emita hoy.
- **Del registro desaparecen valores que ninguna ejecución podía producir:** el paso `selection` de `delivery.self_check_failed` y los motivos `request_id` y `positions` de `delivery.rejected`, que serían `request` si un defecto los alcanzara.
- Nada más cambia para quien usa la aplicación: ni formatos, ni esquemas, ni ejemplos, ni textos, ni la API IPC.

### Lo que cambió en el código al cerrar los supervivientes

- **Código que no decidía nada, retirado.** El filtro de la primera revelación vacía en la copia alterada (el texto vacío no se descodifica como una revelación); `then_some(())` antes de `ok_or`; convertir a texto la extensión de un archivo antes de compararla; el candado de `stderr`, que `write_all` ya toma; y la validación del calendario al elegir el orden de fecha, que no puede fallar: la persona solo elige cuando ningún campo pasa de 12.
- **El lector de JSON estricto anota su rechazo.** Buscaba sus dos rechazos propios al principio del texto del error de serde. Ahora los anota al producirse y del error solo mira la clase.
- **El ejemplo guarda una ampliación, no una lista.** Concede una sola vez.
- **Una ampliación que no responde a una petición pendiente es un solo rechazo.** Que no nombrara petición o no revelara nada eran dos casos aparte que ninguna entrega verificada trae, y se probaban forzando los campos.

### Resultado

Sobre `c57fb1c4`, con los dieciocho operadores. Los cuatro nuevos se midieron enteros sobre los cuatro crates. De los catorce anteriores se midieron de nuevo todos los mutantes de los archivos de producción que cambiaron desde `a763a8b0`, todos los de `protocol/src/viewer` y `protocol/src/source` y todos los supervivientes anteriores: 5097 mutantes sobre `20d65187` y, tras el último arreglo, los 187 de `viewer/mod.rs` y de los supervivientes sobre `c57fb1c4`. El resto, 2679, se hereda de la medida de la duodécima.

| Operador | Mutantes | Muertos | Supervivientes | No compilan | Inviable | Mueren solo en publicación |
|---|---|---|---|---|---|---|
| Los de `cargo-mutants` | 1637 | 1359 | 7 | 271 | 0 | 0 |
| `clause` | 143 | 139 | 0 | 4 | 0 | 0 |
| `cond` | 388 | 386 | 0 | 2 | 0 | 4 |
| `stmt` | 320 | 302 | 0 | 18 | 0 | 0 |
| `const` | 339 | 328 | 4 | 7 | 0 | 0 |
| `regex` | 176 | 172 | 4 | 0 | 0 | 0 |
| `list` | 281 | 257 | 0 | 24 | 0 | 0 |
| `str` | 1306 | 1280 | 3 | 23 | 0 | 2 |
| `serde` | 4 | 4 | 0 | 0 | 0 | 0 |
| `letelse` | 37 | 9 | 0 | 28 | 0 | 0 |
| `tail` | 485 | 154 | 0 | 330 | 1 | 1 |
| `arm` | 486 | 391 | 1 | 94 | 0 | 0 |
| `let` | 388 | 229 | 1 | 158 | 0 | 0 |
| `jump` | 4 | 4 | 0 | 0 | 0 | 0 |
| `chain` | 1525 | 170 | 1 | 1354 | 0 | 0 |
| `unit` | 100 | 10 | 13 | 77 | 0 | 0 |
| `bound` | 41 | 40 | 0 | 1 | 0 | 0 |
| `affix` | 113 | 73 | 4 | 36 | 0 | 0 |
| **Total** | **7773** | **5307** | **38** | **2427** | **1** | **7** |

| | Mutantes | Muertos | Supervivientes | No compilan | Inviable |
|---|---|---|---|---|---|
| `protocol` | 5328 | 3749 | 35 | 1544 | 0 |
| `app` | 1545 | 924 | 0 | 621 | 0 |
| `diagnostics` | 863 | 623 | 3 | 236 | 1 |
| `qr` | 37 | 11 | 0 | 26 | 0 |

`bound` consta con 41 y no con 71 porque treinta de sus mutantes son idénticos a otros de `cargo-mutants` y cuentan allí; los 71 mueren salvo el que no compila. Los muertos incluyen los siete que mueren solo en publicación. Ningún plazo agotado y ninguno sin recompilar.

De los cuatro operadores nuevos: de 70 supervivientes a 18, y los 18 son equivalentes (abajo). Las nueve mutaciones de la auditoría mueren.

### Supervivientes, uno a uno

Treinta y ocho, y un mutante inviable. Diecinueve vienen de la lista de la duodécima; salen de ella los cuatro de `source/delivery.rs:157` y el de `app/demo.rs:338`, que ya no existen o mueren. Entran dieciocho de los operadores nuevos y uno de un cambio de esta corrección.

**Los que siguen de la duodécima (19), con el mismo motivo que allí:** el cuerpo de `expecting` (6: `document/strict.rs:94` y `transcript/telegram.rs:47`, `:83`, `:130`, `:158`, `:181`); `visit_unit` en `document/strict.rs:109`; los tres búferes de `entropy.rs:39`, `:44` y `:57`; `None => 0` en `source/issue.rs:62`; el paso `"key_encoding"` de `source/issue.rs:159` (3); los cuatro de la gramática en `transcript/whatsapp.rs:14`; y `Header => Ok(())` en `document/mod.rs:76`. El inviable es el mismo: `diagnostics/config.rs:76`.

**Los nuevos (19):**

| Mutante | Motivo |
|---|---|
| `transcript/whatsapp.rs:282`, `:284`, `:286` (3) y `:316`: `len()` por `chars().count()` en los campos de una fecha (6, `unit`) | Equivalentes: los campos son grupos `[0-9]` de la gramática, que solo casan cifras ASCII. Un byte por carácter. |
| `document/delivery.rs:22`, `:27` y `:32`: `len()` por `chars().count()` en la presentación, el recibo y cada revelación (3, `unit`) | Equivalentes: el esquema de la entrega, que se aplica antes, solo admite en la presentación letras ASCII, cifras, `_`, `-`, `.` y `~`. El límite en bytes sí se prueba donde el texto puede no ser ASCII: el JWS compacto y su cabecera. |
| `transcript/telegram.rs:237`: `date.len()` por `chars().count()` (`unit`) | Equivalente: la cláusula siguiente exige que cada byte sea una cifra o un separador ASCII; con un carácter de más de un byte falla igual. |
| `viewer/verify.rs:78`: `outer.len()` por `chars().count()` en el campo `bytes` de `signature.verified` (`unit`) | Equivalente: es un JWS compacto ya verificado, que el esquema del sobre limita a ASCII. |
| `diagnostics/sanitize.rs:77` y `:88`: `value.len()` por `chars().count()` (2, `unit`) | Equivalentes: un identificador corto y la forma de un UUID exigen después que todos los bytes sean ASCII; un valor con otros caracteres se redacta con cualquiera de las dos medidas. |
| `transcript/markers.rs:175` y `:196`: `trim_end_matches` por `trim_matches` (2, `affix`) | Equivalentes: en la primera el texto ya llega recortado por delante; en la segunda solo se mira cómo termina. |
| `line.rs:60`: `find` por `rfind` al leer el nombre de una operación (`affix`) | Equivalente: los tres nombres son distintos, y solo uno puede coincidir. |
| `source/snapshot.rs:255`: `find` por `rfind` al buscar la revelación de una posición (`affix`) | Equivalente: una instantánea con dos revelaciones para una posición se rechaza antes (`stored_issuance_with_two_disclosures_for_one_position_is_rejected`, con la falsa delante y detrás). |
| `diagnostics/lib.rs:137`: sin `.lossy(true)` (`chain`) | Equivalente con la biblioteca fijada (`tracing-appender` 0.2.6), cuyo escritor ya descarta por omisión. Se conserva porque descartar en lugar de detener es la decisión, y no debe depender del valor por omisión de una versión; el descarte tiene su prueba (`sealedlines_dropped.rs`). |
| `document/strict.rs:40`: `Cell::new(None)` por `Default::default()` (`let`) | Equivalente: es el mismo valor. Viene del cambio del lector estricto de esta corrección. |

### Lo que no se cierra

Esto era así al escribir esta corrección. Se cerró después: ver «Cierre de la decimotercera auditoría», arriba.

**El menor 10, en parte.** Se retiran dos de sus casos: la validación del calendario al elegir el orden, que se probaba forzando un campo a cero, y los dos motivos de una ampliación que se probaban forzando campos de la entrega verificada. Siguen probándose por una función privada o forzando un campo, con su comentario que lo dice:

- `declared_shape` y `restore_lines` al restaurar (`receipt_count`, `receipt_version` y la revelación que falta), detrás del esquema del recibo.
- `Placement::padded` con un tramo mayor que el mayor cubo (`bucket`), detrás del límite de mensajes.
- El paso `compare` de la comprobación propia, que se alcanza cambiando un mensaje del expediente desde dentro.
- Las comprobaciones del recibo en `viewer/verify/tests.rs` que el esquema de la entrega ya garantiza.

Quitarlas pide que la verificación reciba un recibo y una entrega tipados en lugar de JSON ya validado, como sugiere la auditoría. Es un cambio del núcleo de la verificación, mayor que el resto de esta corrección, y no se hace aquí.

### Lo que sigue sin mutar

Vale lo que dice la corrección de la duodécima, con estos cambios:

- **Tienen operador desde ahora:** quitar una llamada de una cadena de métodos, cambiar la unidad de una medida, mover el borde de una comparación y cambiar el extremo que mira un método de texto.
- **`chain` es una muestra, no el conjunto.** De sus 1525 mutantes compilan 171, y de los 1354 que no compilan no se sabe nada. Quitar una llamada casi siempre cambia el tipo. No quita llamadas que no son de método (`f(x)` → `x`), ni las conversiones de la lista de arriba, ni llamadas de sentencias distintas a la vez, y solo sustituye por una conversión sin efecto las ocho de su tabla.
- **`unit`** solo conoce `len()` y `chars().count()`: no `bytes().count()`, ni anchuras, ni duraciones. **`bound`** no cambia `==` ni `!=`, que ya muta `cargo-mutants`. **`affix`** solo conoce los pares de su tabla.
- **Siguen sin operador:** cambiar una variante por otra (`Rotation::DAILY`), quitar un campo de una tupla que se compara, añadir entradas a una lista y cambiar el orden de los argumentos. No hay medida de ellas.
- Los mutantes de los catorce operadores anteriores en archivos sin cambios se heredan de la medida de la duodécima (2679), salvo los de `protocol/src/viewer` y `protocol/src/source`, que se midieron de nuevo enteros porque en sus pruebas se retiró o se rehízo alguna. En los demás archivos las pruebas solo se añaden o se endurecen. La medida se hizo con una sola copia del árbol.
- Los archivos de pruebas y su soporte siguen sin mutarse con los operadores propios.
- Todo en macOS (aarch64). Nada en Linux ni en Windows.

## Corrección (duodécima auditoría)

La duodécima auditoría (A, sobre `4bffc085`) dio 10 en arquitectura y 9 en código, con cuatro bloqueantes y ocho menores. Aplicó 60 mutaciones a mano, casi todas de las formas que la medida de abajo no generaba, y 30 sobrevivieron. Corrige esta decisión en dos puntos, y en los dos tiene razón.

### Qué decía de más esta decisión

**Cuatro supervivientes no eran equivalentes.** `diagnostics/config.rs:77`, `:82` y `:90` y `diagnostics/lib.rs:206` constaban como «equivalentes en la compilación de desarrollo». Una regla que solo existe en el perfil de publicación y que ningún control ejecuta en ese perfil no está probada: está sin ejecutar. Una de ellas es de privacidad (en producción no se llama al aviso de pánico anterior, que imprime el mensaje). Ahora `scripts/functional.sh` ejecuta `cargo test --release --locked -p sealedlines-diagnostics` después de las pruebas del espacio de trabajo, y los cuatro mueren ahí. Se eligió la línea del control y no una reescritura con el perfil como parámetro: con el perfil como parámetro seguiría habiendo una expresión, la que lo lee, que solo se puede probar en publicación. Solo cambia de perfil ese crate, así que no se repite el resto de la batería.

**«Salvo las constantes» inducía a error.** De lo que no está dentro de una función solo se mutaron los literales enteros. Las expresiones regulares, las listas de texto y los atributos de `serde` no se mutaron, y ahí estaban los cuatro bloqueantes. Tampoco se mutaban las cláusulas de un `let-else`, la expresión final de un bloque, los brazos de `match` que no son un bloque, los `let` ni los saltos.

### Los cuatro bloqueantes

| Bloqueante | Prueba |
|---|---|
| Anclas de las cabeceras de WhatsApp y línea dudosa (`transcript/whatsapp.rs`) | `transcript/tests/line_start.rs`: una cabecera de Android o de iOS citada a mitad de línea, con o sin U+200E, sigue siendo un solo registro con el texto íntegro; una línea `[fecha hora` mal formada, con y sin marcas de dirección, es `ImportError::Header`; una continuación que cita una fecha no se rechaza; hasta dos marcas de dirección delante abren mensaje. Además, cada campo que no es de cifras o falta, cada separador o letra del indicador de otra clase y un texto pegado delante no dan cabecera. |
| Cuarto segmento de un JWS (`document/compact.rs`) | `log_compact_with_a_fourth_segment_is_rejected_naming_the_segments`, y el texto sin ningún punto en `log_compact_without_its_three_segments…`. El `let-else` desaparece: `segments()` cuenta los segmentos en un solo sitio, que comparte la copia alterada del ejemplo. |
| Marcadores de barrera (`transcript/markers.rs`, 133 entradas) | `crates/protocol/tests/markers.rs` contra `crates/protocol/tests/data/markers.txt`: una tabla escrita a mano, independiente de las constantes, con cada marcador en una línea de ejemplo por lista, perfil e idioma, leída por `ImportSession::parse`. Afirma el número de casos por lista (101, 9, 8, 7 y 8, más 18 y 5 parecidos que no lo son) y que no hay líneas repetidas. Borradas una a una, las 133 entradas hacen fallar la prueba. |
| `deny_unknown_fields` de las dos instantáneas | Un caso con un campo de más en `viewer/tests/log_restore.rs` y en `source/tests/log_restore.rs` (`snapshot_json`, `PROTO_FORMAT`). Son las dos únicas estructuras de producción de los cuatro crates que llevan el atributo. |

### Los ocho menores

1. Perfil de publicación: la línea del control, arriba.
2. `calendar.rs`, el día en el orden: `imp21_earlier_day_of_the_same_month_at_the_same_time_goes_backwards`.
3. `is_token` no admite barras: `piece_of_a_path_is_redacted_in_an_allowed_field`.
4. `OWN_TARGET`: `target_that_only_resembles_the_product_never_reaches_the_log` (`sealed_other`, `sealed`, `sealedline::connection`).
5. Rotación diaria: el archivo vigente lleva su fecha (`sealedlines_process.rs`).
6. Claves de Telegram: cada clave compatible con el texto, sola, no es barrera; `media_type` y `file`, cada una sola, sí; cada clave de edición o reenvío, sola, avisa.
7. U+200F en `edge`: `imp22_right_to_left_mark_at_an_edge_does_not_hide_a_marker`.
8. `has_similar_labels`: `imp12_labels_differing_only_in_an_outer_space_are_warned_as_similar`, por los dos lados.

No se discrepa de ninguno.

### Cómo se amplió la medida

Los mismos dos guiones, con nueve operadores más sobre el código de producción de los cuatro crates:

| Operador | Qué hace |
|---|---|
| `regex` | En cada expresión regular (también las que se componen con `format!` y la constante que intercalan): quita cada ancla; en cada clase quita cada elemento, la niega y la cambia por `.`; en cada cuantificador lo quita, cambia `+` por `*` y al revés y mueve cada cota en uno; quita cada átomo opcional; borra cada rama de una alternativa. |
| `list` | Borra cada entrada de cada lista o tabla literal, dentro y fuera de funciones, y cada alternativa literal de `matches!` y de un patrón `A \| B`. |
| `str` | Cada literal de texto: vacío, sin el primer carácter y sin el último. Cada carácter: otro. |
| `serde` | Quita cada argumento de cada atributo `#[serde(…)]`; los nombres, además, los cambia. |
| `letelse` | Cada componente de la expresión de un `let-else`, por un valor que siempre casa; y la salida del `else`, por la alternativa (`continue` por `break`, el valor por omisión). |
| `tail` | La expresión final de una función con sentencias antes, de cada rama de `if`/`else`, de cada bloque y de cada cierre con llaves, por el valor por omisión de su tipo. |
| `arm` | Borra cada brazo sin bloque que tenga un comodín detrás, le pone la expresión del brazo siguiente, borra cada alternativa no literal de su patrón y fuerza sus guardas. |
| `let` | Borra cada `let _ = …;` y sustituye los demás inicializadores por el valor por omisión. |
| `jump` | `break` por `continue` y al revés, y borrarlos. |

**Validación.** Sobre `811a2cfc`, antes de ningún arreglo: el árbol sin mutar pasa en cada copia, también `diagnostics` en publicación; 43 mutaciones de control, entre ellas todas las que la auditoría cita con su veredicto, dan el mismo veredicto que el auditor (las de los bloqueantes y los menores sobreviven; los cuatro de `diagnostics` sobreviven en desarrollo y mueren en publicación; siete de las que la auditoría da por muertas mueren); un mutante sin efecto (el mensaje de un `expect`) sale superviviente y recompilado. Los 25 mutantes de control que admiten el esquema dan lo mismo por esquema y uno a uno. Ningún resultado se aceptó sin `Compiling <crate>` en la salida: `SINRECOMPILAR` es cero. Para `diagnostics`, lo que sobrevive en desarrollo se repite con `cargo test --release` y cuenta como muerto si muere ahí, que es lo que ahora ejecuta el control.

**Antes.** Los nueve operadores nuevos sobre `811a2cfc`: 3209 mutantes, 2223 muertos, 660 que no compilan, uno inviable y **325 supervivientes** (128 de `list`, 96 de `str`, 73 de `regex`, 10 de `arm`, 9 de `letelse`, 5 de `tail`, 2 de `serde`, 2 de `let`).

### Resultado

Sobre `a8d8575e`, con todos los operadores. Se midieron de nuevo todos los mutantes de los archivos de producción que cambiaron desde `811a2cfc` y todos los supervivientes anteriores; el resto se hereda de la medida de su archivo sin cambios, que vale porque entre esos commits las pruebas solo se añaden.

| Operador | Mutantes | Muertos | Supervivientes | No compilan | Inviable | Mueren solo en publicación |
|---|---|---|---|---|---|---|
| Los de `cargo-mutants` | 1652 | 1374 | 8 | 270 | 0 | 0 |
| `clause` | 142 | 136 | 2 | 4 | 0 | 0 |
| `cond` | 394 | 391 | 1 | 2 | 0 | 4 |
| `stmt` | 316 | 299 | 0 | 17 | 0 | 0 |
| `const` | 343 | 332 | 4 | 7 | 0 | 0 |
| `regex` | 178 | 174 | 4 | 0 | 0 | 0 |
| `list` | 283 | 259 | 0 | 24 | 0 | 0 |
| `str` | 1314 | 1288 | 3 | 23 | 0 | 2 |
| `serde` | 4 | 4 | 0 | 0 | 0 | 0 |
| `letelse` | 34 | 7 | 0 | 27 | 0 | 0 |
| `tail` | 480 | 150 | 1 | 328 | 1 | 1 |
| `arm` | 484 | 389 | 1 | 94 | 0 | 0 |
| `let` | 386 | 228 | 0 | 158 | 0 | 0 |
| `jump` | 4 | 4 | 0 | 0 | 0 | 0 |
| **Total** | **6014** | **5035** | **24** | **954** | **1** | **7** |

| | Mutantes | Muertos | Supervivientes | No compilan | Inviable |
|---|---|---|---|---|---|
| `protocol` | 4155 | 3601 | 23 | 531 | 0 |
| `app` | 1193 | 872 | 1 | 320 | 0 |
| `diagnostics` | 648 | 552 | 0 | 95 | 1 |
| `qr` | 18 | 10 | 0 | 8 | 0 |

Los muertos incluyen los siete que mueren solo en publicación. Ningún plazo agotado y ninguno sin recompilar. Las mutaciones de la auditoría mueren todas.

### Supervivientes, uno a uno

Veinticuatro, y un mutante inviable. Sustituye a la lista de diecinueve de la corrección anterior: quince siguen, los cuatro de `diagnostics` salen (mueren en publicación) y entran nueve de los operadores nuevos.

| Mutante | Motivo |
|---|---|
| `document/strict.rs:76` y `transcript/telegram.rs:47`, `:83`, `:130`, `:158`, `:181`: el cuerpo de `expecting` (6) | Como antes: texto que `serde` añade a un mensaje que no sale del módulo; el método es obligatorio. |
| `document/strict.rs:91`: `visit_unit` → `Ok(Default::default())` | Equivalente: el valor por omisión es `Null`. |
| `source/delivery.rs:157`: `\|\|` por `&&`, la condición a falso y cada cláusula borrada (4) | Como antes: `verify`, justo antes y con los mismos datos, ya rechaza las dos diferencias. Defensa de lo que se firma. |
| `entropy.rs:39`, `:44`, `:57`: `[0; N]` → `[1; N]` (3) | Equivalentes: la fuente de azar sobrescribe el búfer entero. |
| `source/issue.rs:62`: `None => 0` → `1` | Equivalente: desplazamiento de un tramo que la emisión ya rechazó por su tamaño. |
| `source/issue.rs:159`: el paso `"key_encoding"` vacío o recortado (3, `str`) | Sin entrada que lo alcance: es el fallo de codificar en PKCS#8 una clave recién generada, que la biblioteca no produce con una clave válida, y no hay otra vía para dar la clave al firmante. Se conserva para que, si ocurriera, el error tenga nombre (0042, sección 6). Los otros pasos de esa lista dejaron de serlo: `public_key` se retiró y `sd_jwt_issue` y `bucket` se prueban. |
| `transcript/whatsapp.rs:14`: `{1,4}` → `{1,5}` en el primer y en el tercer campo de la fecha (2, `regex`) | Equivalentes: `year_position` solo admite campos de hasta dos cifras o de cuatro, y descarta el de cinco con el mismo resultado que si la gramática no casara. La cota de la gramática evita además que un número largo llegue a leerse. |
| `transcript/whatsapp.rs:14`: cada uno de los dos separadores `[/.\-]` → `.`, por separado (2, `regex`) | Equivalentes uno a uno: `read_header` exige que los dos separadores sean iguales, y el que no se muta sigue exigiendo su clase. Los dos a la vez no lo serían, y `21x12x26, 9:15 - …` tiene su caso. La biblioteca de expresiones regulares no admite referencias hacia atrás para escribirlo una sola vez. |
| `document/mod.rs:76`: `Header => Ok(())` → `envelope::validate(value)` (`arm`) | Equivalente: `envelope::validate` solo mira `key`, `delivery` y `receiptId`, y el esquema de la cabecera (`schemas/header.schema.json`) solo admite `alg` y `typ`. |
| `app/demo.rs:338`: el final de la comprobación de las copias rechazadas → `Ok(())` (`tail`) | Solo difiere si el lector acepta una copia falsa o cambia de estado al rechazarla, es decir, con un verificador defectuoso; `refused_untouched` se prueba aparte con sus cuatro combinaciones. Es el ejemplo, no una regla del producto. |
| `diagnostics/config.rs:76`: el valor de `impl Default` → `Default::default()` (`tail`, inviable) | El mutante se llama a sí mismo y desborda la pila. No dice nada de las pruebas. |

### Lo que cambió en el código al cerrar los supervivientes

Además de las pruebas de la auditoría, los 325 supervivientes de los operadores nuevos se cerraron así:

- **Tablas probadas contra una fuente escrita a mano.** Los marcadores (arriba) y los 40 campos permitidos del registro: `crates/diagnostics/tests/sealedlines_fields.rs` emite cada campo, afirma que llega, el número de campos y que quince nombres parecidos se redactan. Las 21 entradas que podían borrarse se emiten en producción; no sobraba ninguna.
- **El motivo de cada rechazo.** Unas ochenta pruebas afirmaban el error y no su `reason` o su `step`. Ahora lo afirman con el valor exacto los rechazos del lector (`envelope`, `version`, `payload`, `kind`), del emisor (`bucket`, `sd_jwt_issue`, `already_exposed`, `receipt_count`, `receipt_version`, `disclosures`, `initial_verify`), del recibo (`claim_count`, `digest`) y de la revelación (`text`, también con un retorno de carro), y en `app` el bloqueo automático (nivel y motivo, también con el reloj atrasado) y la vista que falta.
- **Gramática de las cabeceras.** Cada clase y cada cota de las tres expresiones de `whatsapp.rs`, mutadas una a una, hacen fallar una prueba, salvo los cuatro equivalentes de la tabla. El ancla final se conserva y se prueba directamente.
- **Ramas que ninguna entrada alcanzaba, retiradas.** `public_jwk` ya no puede fallar (usa las coordenadas afines de la clave) y desaparece el paso `public_key`; la serialización de un `Value` ya no tiene rama de error (`structure`, `history`); un sobre inicial sin clave lo rechaza la propia lectura de la clave; el desplazamiento y las posiciones de un tramo salen de una sola lectura; los dos textos centinela del JSON estricto se sustituyen por la palabra fija de su categoría; el calendario recorre solo los registros con fecha, sin un `continue` que daba igual cambiar por `break`; el texto inventado de los errores de firma («No se pudo firmar…») se sustituye por el código estable; y `location = "desconocida"` del aviso de pánico se retira: la ubicación sale de una función pura, `panic_site`, que se prueba con rutas de Unix y de Windows como texto.
- **Casos sueltos.** La coordenada `x` que falta, el anidamiento de Telegram tras un escape, la última trama que completa una transferencia, `request_id` de una ampliación firmada, la revisión restaurada, que una petición no es una clase de entrega, la confirmación del tramo entero, el modo del almacén prestado, el guion y el separador de la línea de texto del registro, la duración de una operación y el carácter de sustitución.

Ningún formato, esquema, ejemplo ni texto visible cambia. Del registro desaparecen valores que ninguna ejecución podía producir: los pasos `public_key`, `structure` e `history` por serialización, y `location="desconocida"` en `process.panic` (si faltara la ubicación, el campo no saldría).

### Lo que sigue sin mutar

- Los archivos de pruebas y su soporte, con los operadores propios (los de `cargo-mutants` sí se les aplican: 189 muertos y 35 que no compilan).
- **954 mutantes no compilan** y no dicen nada de las pruebas. Pesan sobre todo en `tail` (328 de 480), `let` (158 de 386), `arm` (94 de 484) y `letelse` (27 de 34): sustituir por el valor por omisión no compila cuando el tipo no lo tiene. En esos cuatro operadores la medida es una muestra de lo que compila, no el conjunto.
- `regex`: no cambia ni borra literales sueltos, no muta grupos enteros ni banderas, ni dos cosas a la vez (por eso los dos separadores iguales constan como equivalentes uno a uno).
- `list`: no añade entradas ni las reordena; un array de tamaño fijo no compila.
- `str`: solo vacía y recorta; no cambia un texto por otro ni las mayúsculas. Quedan fuera a propósito los mensajes de `expect`, `panic!` y las aserciones, el mensaje (no los campos) de un evento del registro, los textos de `Error::custom` y de `io::Error`, y el cuerpo de `expecting`.
- `serde`: no cubre las implementaciones manuales de `Deserialize` (les llegan `arm`, `str` y `stmt`). Solo hay tres atributos en los cuatro crates.
- `letelse`: solo patrones `None`, `Some(_)` y `Ok(_)`; seis `let-else` con otros patrones o con `else { return }` sin valor no tienen mutación viable. No cubre `if let` ni `while let` como un todo.
- `tail`: no el cuerpo que es solo su expresión final (lo hace `cargo-mutants`), ni los cierres sin llaves, ni cambiar `Ok(x)` por un error.
- `arm`: no borra brazos sin comodín detrás (no compila) ni cambia la expresión de un brazo con bloque.
- `let`: no los inicializadores literales, los cierres ni los `if`/`match`.
- Sin operador: quitar una llamada de una cadena de métodos (`.trim()`), cambiar una variante por otra (`Rotation::DAILY`), quitar un campo de una tupla que se compara, añadir entradas a una lista, cambiar el orden de los argumentos. Las de la auditoría con esas formas se aplicaron a mano y mueren; no hay medida sistemática de ellas.
- Forzar a verdadero un `while`, y la única sentencia de un `if` sin `else` (es forzar su condición a falso).
- Los mutantes de archivos sin cambios no se volvieron a ejecutar tras añadir pruebas.
- Todo en macOS (aarch64). Nada en Linux ni en Windows; la ruta de Windows del aviso de pánico se prueba como texto.

## Corrección (undécima auditoría)

Lo que sigue es la corrección de entonces. Su tabla, sus supervivientes y su lista de lo no mutado quedan sustituidos por los de la duodécima, arriba.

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
  - `const`: cada literal entero, más uno y menos uno, dentro de las funciones y en las constantes de módulo. (Corregido tras la auditoría 14: en las constantes de módulo solo mutaba los literales que no estuvieran entre paréntesis, corchetes o llaves, y no miraba los `static`. Los plazos escritos como `Duration::from_secs(…)` y los cubos de `BUCKETS` no se mutaron hasta que existió `callint`.)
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
| `diagnostics/config.rs:77`, `:82` y `:90`, `if development` → verdadero, y `diagnostics/lib.rs:206`, `if cfg!(debug_assertions)` → verdadero (4) | **No son equivalentes** (duodécima auditoría): solo existen en el perfil de publicación y ningún control los ejecutaba ahí. Ahora el control prueba ese perfil. Lo que decía: equivalentes en la compilación de desarrollo, que es donde se ejecutan las pruebas: `development` es verdadero. Las pruebas afirman el valor de cada perfil (`defaults_follow_the_build_profile` y el aviso de pánico anterior). Con `cargo test --release` los cuatro mueren: comprobado. |

### Lo que no se ha mutado

- Con los cuatro operadores nuevos: los archivos de pruebas y su soporte (`tests/`, `tests.rs`, `test_support*`, `testing.rs`, `probe.rs`), los módulos `#[cfg(test)]` y los ejemplos (`examples/`). A los de soporte sí se les aplicaron los operadores de `cargo-mutants`: 224 mutantes, 189 muertos y 35 que no compilan.
- Tampoco: el código que no está dentro de una función, salvo los literales enteros de las constantes (por ejemplo, las expresiones regulares, las listas de texto, los atributos de `serde` y el inicializador de las gramáticas de cabecera); las sentencias `let`, `break` y `continue`; la expresión final de un bloque; los brazos de un `match` que no son un bloque; la única sentencia de un `if` sin `else`, que es lo mismo que forzar su condición a falso; la condición de un `if let` como un todo; forzar a verdadero un `while`; y las guardas de `match`, que cubre `cargo-mutants`.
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

- *Valores publicados que solo se usaban por su nombre.* Los límites del formato, la versión y la disposición de la trama, la profundidad del JSON de Telegram, los códigos con que se guarda el cotejo, la página de la revisión y la de la lista, la política de la frase, el límite de ráfaga y el tamaño de un código del registro. Una prueba que escribe `LIMITE + 1` no nota que `LIMITE` cambie: ahora cada uno se afirma con su número. (No cada uno: los cuatro plazos, `IDLE_LIMIT`, `CLOCK_SLACK`, `PREVIEW_LIFETIME` y la ventana del límite de ráfaga, siguieron sin su número hasta el cierre de la auditoría 14.)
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

Se mide con los operadores de `cargo-mutants` 27.1.0 y con los cuatro que la herramienta no tiene, entre ellos el borrado de cláusulas y de sentencias, que es lo que hacen los auditores. La forma de medir vigente está en las dos «Corrección», con los nueve operadores que añade la de la duodécima auditoría; la que aquí se describía, `cargo-mutants` más 27 borrados a mano, no cubría el criterio.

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
- `cargo test --release --locked -p sealedlines-diagnostics`, que forma parte de `scripts/functional.sh`.
- Mutación, como se describe en «Corrección»: la lista de `cargo mutants -p sealedlines-protocol -p sealedlines-qr -p sealedlines-diagnostics -p sealedlines-app --list --json` más los cuatro operadores propios, cada mutante contra `cargo test -p <crate> --locked --lib --tests` en una copia con su propio `target`. Los guiones y sus resultados no se confirman en el repositorio.
- Si se usa `cargo-mutants` para ejecutar: sin `CARGO_TARGET_DIR` y sin `build.target-dir` compartidos cuando `--jobs` es mayor que uno, y comprobando después que ningún mutante muerto se compiló como `Fresh` (`Fresh sealedlines-` antes del primer `*** result:` de su registro).
- En la décima auditoría: 27 sustituciones de texto, una por una, con `cargo test -p <crate> --locked` detrás de cada una; todas hacían fallar al menos una prueba.
- `node --test scripts/architecture/clippy-config.test.mjs` (14 de 14).
- `sh scripts/check.sh`.
