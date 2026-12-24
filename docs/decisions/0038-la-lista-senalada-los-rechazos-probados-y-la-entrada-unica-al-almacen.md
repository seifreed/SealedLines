# 0038 · La lista de caracteres señalados, los rechazos probados y una sola entrada al almacén

Fecha: 24 de diciembre de 2026

## Contexto

La octava auditoría (Rust A: `protocol`, `qr`, `diagnostics` y `app`; y JavaScript, hallazgo M2) no encontró defectos funcionales graves. Dejó:

- A1. `session::unlock` era pública y abría un almacén, o lo destruía bajo coacción, sin mirar la vigilancia de sesión. La regla vivía solo en `open_or_create`.
- A2. Las listas `disallowed-methods` de `crates/app` y `crates/protocol` prohibían `std::fs::*` pero no los métodos de `Path` que consultan el disco, ni `Instant::elapsed`, `SystemTime::elapsed` o `thread::sleep`. La decisión 0032 presenta la lista como garantía.
- C2. Rechazos de seguridad e integridad que ninguna prueba ejecutaba.
- C3. Casos de uso probados solo desde `store` y `desktop`, no en su crate.
- Catorce menores.
- M2. Los comentarios decían que todo carácter que no se ve cruza como código. El conjunto dejaba pasar U+00AD, U+180E, U+3164 y el bloque de etiquetas U+E0000–U+E007F, entre otros: texto oculto dentro de un mensaje firmado.

C1 (la rama `None => Cancelled` de `commit_initial`, `make_request` y `retry_export`) queda fuera de esta decisión: cambia las llamadas del escritorio, que se están rehaciendo en paralelo (decisión 0037), y se cierra después de integrarlo.

## Decisión

### 1. La lista de caracteres señalados (M2, amplía la decisión 0035)

El conjunto pasa a ser:

- controles (categoría Cc: C0, DEL y C1), salvo el salto de línea y el tabulador, que componen el texto;
- los separadores de línea y de párrafo U+2028 y U+2029;
- la anotación interlineal U+FFF9–U+FFFB;
- **todo punto con la propiedad `Default_Ignorable_Code_Point` de Unicode**, que es la lista de lo que un motor de texto no pinta cuando no lo entiende, salvo U+FE0E y U+FE0F: U+00AD, U+034F, U+061C, U+115F–U+1160, U+17B4–U+17B5, U+180B–U+180F, U+200B–U+200F, U+202A–U+202E, U+2060–U+206F, U+3164, U+FE00–U+FE0D, U+FEFF, U+FFA0, U+FFF0–U+FFF8, U+1BCA0–U+1BCA3, U+1D173–U+1D17A y U+E0000–U+E0FFF.

Escrito como rangos, que es como figura en `contracts/shown-text.json` (`marked`):

`U+0000-U+0008`, `U+000B-U+001F`, `U+007F-U+009F`, `U+00AD`, `U+034F`, `U+061C`, `U+115F-U+1160`, `U+17B4-U+17B5`, `U+180B-U+180F`, `U+200B-U+200F`, `U+2028-U+202E`, `U+2060-U+206F`, `U+3164`, `U+FE00-U+FE0D`, `U+FEFF`, `U+FFA0`, `U+FFF0-U+FFFB`, `U+1BCA0-U+1BCA3`, `U+1D173-U+1D17A`, `U+E0000-U+E0FFF`.

Reglas que acompañan a la lista:

- **Es una lista cerrada, escrita punto a punto en los cuatro sitios.** No se toma de las tablas de Unicode de cada entorno (`char::is_*`, `\p{Default_Ignorable_Code_Point}`, `Character.getType`), salvo la categoría Cc, que Unicode no cambia. Rust, Node, el navegador y Android traen versiones de Unicode distintas; si cada uno consultara la suya, el mismo recibo podría leerse distinto según el verificador, que es lo que la decisión 0035 cerró. Los rangos reservados del bloque U+E0000–U+E0FFF y U+FFF0–U+FFF8 se incluyen enteros porque Unicode ya los declara no pintables para lo que se asigne ahí en el futuro.
- **La regla no mira el contexto.** Un carácter de la lista se señala esté donde esté.
- **La lista es lo que dice el contrato, no «todo lo que no se ve».** Los comentarios de `Segments.tsx`, `Segment.java`, `shown.rs` y `display.mjs` nombran ahora la lista y lo que queda fuera.

Qué pasa con las secuencias legítimas, y por qué:

| Secuencia | Qué se ve | Motivo |
|---|---|---|
| Bandera de subdivisión (Inglaterra, Escocia, Gales): U+1F3F4 + etiquetas + U+E007F | La bandera negra y, detrás, el código de cada etiqueta | Las etiquetas son justo el canal de texto oculto que motiva el hallazgo: cada una lleva una letra ASCII que nadie ve. Distinguir las tres secuencias válidas exigiría una tabla de secuencias de emoji en cuatro lenguajes y abriría el caso «bandera válida seguida de más etiquetas». Se pierde la imagen de tres banderas; el mensaje sigue leyéndose y lo que se enseña es exactamente lo firmado. |
| Emoji compuesto con unión de ancho cero (familias, profesiones): … U+200D … | Los emoji sueltos con `U+200D` entre ellos | Ya era así desde la 0035. Entre letras, U+200D es un invisible que parte o une palabras; saber si une dos emoji exige las tablas de emoji de cada entorno, con el mismo riesgo de divergencia. |
| Selector de presentación de emoji o de texto: U+FE0F, U+FE0E | Nada: se conserva dentro del texto | Acompaña a casi todo emoji (❤️, 1️⃣, ☎︎). Señalarlo pondría un código en la mayoría de los mensajes con emoji y enseñaría a quien lee a no mirar los códigos, que es peor que el canal que deja. |
| Los demás selectores de variación: U+FE00–U+FE0D, U+E0100–U+E01EF, y los mongoles U+180B–U+180D, U+180F | Su código | Sirven para elegir una variante de un ideograma, de un símbolo matemático o de una letra mongola. Son raros en una conversación y un selector por carácter visible basta para llevar un byte oculto cada uno. Un nombre japonés con variante de ideograma se lee con el ideograma base y el código detrás. |
| Espacios (U+00A0, U+2000–U+200A, U+202F, U+205F, U+3000) | Tal cual | Ocupan sitio: se ven como hueco. No esconden texto ni cambian el orden. |

Lo que queda sin cubrir, dicho expresamente: U+FE0E y U+FE0F repetidos detrás de un carácter no se ven y pueden llevar bits (no letras legibles); tampoco se señalan los homoglifos, las formas de normalización ni los espacios de distinto ancho. La lista no pretende impedir la esteganografía dentro de texto visible, sino que no haya **texto ni órdenes de dirección que no se vean**. El contrato lo declara en `unmarked`.

Cambios en el contrato `contracts/shown-text.json`:

- `marked` crece con los rangos nuevos y aparece `unmarked` (`U+FE0E`, `U+FE0F`) con su motivo.
- Trece casos nuevos: guion opcional, unión de grafemas y vocales jemeres, rellenos de hangul, separador y selectores mongoles, controles en desuso, anotación interlineal y reservados, texto oculto con etiquetas, bandera de subdivisión, emoji con unión de ancho cero, selectores de presentación que se conservan, los demás selectores de variación, controles de taquigrafía y de notación musical, y el último reservado del bloque de etiquetas.
- **Un caso existente cambia:** «vecinos de fuera de cada rango» traía U+206A como vecino no señalado del rango U+2060–U+2069. U+206A–U+206F son controles de formato en desuso que no se pintan y ahora se señalan, así que sale de ese caso (pasa al caso «controles de formato en desuso») y entran los vecinos de los rangos nuevos. El caso se endurece, no se relaja: nada que antes se señalaba deja de señalarse.
- El archivo no está en el manifiesto de contratos congelados (`scripts/architecture/contracts.sha256` cubre `examples/` y `schemas/`): no hizo falta `--add` ni se tocó ninguna línea del manifiesto.

Dónde se comprueba, ahora punto a punto en los tres lenguajes y no solo por casos:

- Rust: `shown_marked_set_is_exactly_the_one_of_the_shared_contract` recorre todos los `char` contra `marked`.
- Verify: `display: el conjunto señalado es exactamente el del contrato común, punto a punto`, y otra prueba que afirma que todo `Default_Ignorable_Code_Point` del Unicode de Node se señala salvo lo declarado en `unmarked`. Si una versión futura de Unicode añadiera un punto no pintable fuera de los rangos, esa prueba lo dice y la lista se amplía a mano en los cuatro sitios.
- Android: `markedSetIsExactlyTheOneOfTheSharedContract` recorre ahora hasta U+10FFFF. `Segment.mustBeMarked` recibe un punto de código, no un `char`: parte de la lista no cabe en uno, y un trozo de texto se recorre por puntos de código (`Segment.hasMarked`).
- Escritorio: la prueba de `Lines` toma los rangos del contrato en vez de repetirlos.

Consecuencias de M2:

- El importador avisa (`Invisible`) también de estos caracteres en el cuerpo de un mensaje; sale de la misma función.
- Verify (línea de órdenes y página) escribe `U+00AD`, `U+E0067`… donde antes dejaba el carácter. `verify/README.md` lo recoge.
- Un informe móvil con uno de estos caracteres dentro de un trozo `text` es fallo de contrato (`MOBILE_UNREADABLE`), como ya lo era para el resto de la lista: el núcleo y la aplicación Android se compilan juntos.
- No cambian `examples/`, `schemas/`, los formatos de archivo ni la forma del contrato IPC. Cambia el contenido de los segmentos de un mensaje que lleve estos caracteres.

### 2. Una sola entrada al almacén (A1)

`session::unlock` es privada. La única entrada es `open_or_create`, que exige la vigilancia de sesión antes de preparar la carpeta. Las pruebas de coacción de `crates/store` pasan por ella con `Watching`.

### 3. La lista de prohibiciones cubre el disco por `Path`, el reloj transcurrido y la espera (A2, amplía la 0032 §5)

`crates/app/clippy.toml` y `crates/protocol/clippy.toml` prohíben además `Path::{exists, try_exists, is_file, is_dir, is_symlink, metadata, symlink_metadata, canonicalize, read_dir, read_link}`, `std::fs::{exists, canonicalize, hard_link}`, `Instant::elapsed`, `SystemTime::elapsed` y `thread::sleep`. `scripts/architecture/clippy-config.test.mjs` falla si falta alguno en esos dos crates.

`crates/desktop` no entra en la lista nueva: adapta rutas y diálogos, y lo está rehaciendo otra tarea. Si debe entrar, es una decisión de esa capa.

### 4. Rechazos de seguridad con su prueba (C2)

Cada rechazo señalado tiene una prueba que afirma el error y el `step` o `reason` del registro, con claves efímeras; `examples/interop` no se regenera.

Algunos no eran alcanzables: el esquema los rechaza antes. Se resolvieron de dos maneras:

- **Estados que ya no existen.** `Envelope::request()` entrega una petición tipada (`Requested`: recibo, identificador y posición, los tres siempre). Con ella desaparecen de `preview_request` y de `ViewerCase::restore` las ramas «petición sin identificador» y «sin posición», y la de «no es una petición» pasa a ser una sola. `SourcePreview` guarda una `Proposal` (`Initial { slots }` o `Request { id, slot }`) en vez de una lista de posiciones más un identificador opcional, y se van los `if let Some(slot) = slots.first()` que callaban si faltaba (menor 5). En la restauración de la fuente, leer el contenido de una ampliación guardada es un solo paso (`grant_payload`): `grant_envelope` y `grant_compact` no podían darse porque `Envelope::read` ya lo había comprobado.
- **Defensa en profundidad que se conserva y se prueba directamente.** La presentación que no es un SD-JWT, la que trae vínculo de clave y la que supera su tamaño las rechaza antes el esquema de la entrega. Las comprobaciones propias siguen ahí por si el esquema se relajara, y sus pruebas llaman a `verify_receipt` y a `delivery::validate` sin pasar por el esquema (`viewer/verify/tests.rs`, `document/tests/delivery.rs`).

Además, `ViewerCase::restore` registra como pendiente solo una petición activa (menor 6). Antes registraba también las canceladas mientras reaplicaba las entregas, y aceptaba una instantánea con una petición cancelada y satisfecha, estado que `cancel_request` no puede producir. Ahora es un fallo de integridad (`delivery`, `PROTO_REQUEST_MISMATCH`). Dos peticiones guardadas con el mismo identificador siguen rechazándose, esté o no cancelada alguna.

### 5. Casos de uso probados en su crate (C3)

`crates/app/src/tests/` gana `desk.rs` (una fuente que ya entregó y el lector que aceptó, sobre `MemoryStore`, `MemoryFiles` y `FakeClock`) y pruebas de `cases`, `request`, `grant`, `retry` y `demo`, más `destination_taken`, el rechazo por tamaño de un envío por códigos y `AppError`. Un cambio de regla en `list_page`, `preview_retry`, `reserved_codes`, `check_request`, `check_decision` o `Demo` falla ya con `cargo test -p sealedlines-app`.

### 6. Menores

1. `publish` devuelve `ExportResult`: no puede fallar, y de eso depende que una salida comprometida marque el borrador como emitido.
2. `crates/protocol/src/document` define su `LOG_TARGET`: `document.read`, `document.rejected` (también el de `compact.rs`) y `schema.initialized` salen con `component = document`. Antes los dos últimos salían como `compact` y `schemas`.
3. `retry::Loaded` y `ViewerCase::request_bytes` pasan a `pub(crate)`; se retira el reexporte `transcript::{Fragment, fragments}`, que solo usaban pruebas.
4. Comentarios corregidos en `grant.rs`, `transcript/tests.rs`, `diagnostics/src/layer.rs`, `transcript/mod.rs`, y la prueba del límite del mensaje del registro, que cuenta caracteres y ahora lo demuestra con letras de dos bytes.
5. `SourcePreview`: véase el punto 4.
6. `ViewerCase::restore`: véase el punto 4.
7. `reserved_codes` documenta que no aplica `reissued`. No se le añade la regla: recibe el índice, no el expediente, y cambiar su firma toca el escritorio. Quien vuelve a sacar una salida antigua pasa por `preview_retry`.
8. `AppError` implementa `Display` y `std::error::Error`, con nombres fijos y la causa en `source()`.
9. El comentario de `Demo::answer` dice lo que ocurre: si el lector no incorporase lo que la fuente acaba de firmar, el paso no se puede repetir. Es un defecto interno, no un estado alcanzable.
10. La rama del pánico capturado en `QrCodes::read` tiene prueba (`unreadable_if_it_panics`). Que el gancho de pánicos lo anote además como `process.panic` sigue pendiente (decisión 0033): silenciarlo exige tocar la raíz de composición.
11. `telegram.rs`: la lista de claves pasa a ser solo la que se consulta (`IGNORED_TEXT_KEYS`); las que el lector del mensaje atiende ya no figuran en ella.
12. `altered_copy` ya no lleva una frase: añade un signo al texto. Sigue en el dominio, porque rehacer un JWS sin firmarlo necesita piezas del formato que no se publican.
13. `app/src/test_support.rs` y `ports.rs` no se parten en esta decisión (véase «Discrepancias»).
14. `list_page` sigue leyendo la página siguiente para `has_next` (aceptado en la 0033: cambiar el puerto toca tres adaptadores). Ahora tiene prueba en los bordes.

## Discrepancias con el informe

- **C2, líneas que no se pueden ejecutar por la entrada pública.** No se escribió una prueba «por el camino normal» para lo que el esquema rechaza antes; se eliminó el estado o se probó la comprobación directamente (punto 4).
- **Menor 12.** El informe pide sacar `altered_copy` del dominio. Se retira la frase, que era lo que no correspondía al dominio; la función se queda por el motivo dicho.
- **Menor 13.** Partir `test_support.rs` (561 líneas, soporte de pruebas) y `ports.rs` (386, por debajo del límite de 400) mueve los tipos que usan `store`, `desktop`, `mobile` y `src-tauri`. Con `crates/desktop` y `src-tauri` rehaciéndose en paralelo, el cambio solo añade conflictos; queda para después de integrar la 0037, junto con C1.

## Alternativas descartadas (M2)

- **Acotar los comentarios y no ampliar la lista.** Deja abierto el canal de las etiquetas, que es el de uso real conocido (texto ASCII invisible dentro de un mensaje), en un producto cuya promesa es que lo que se lee es lo firmado.
- **Usar las propiedades de Unicode de cada entorno** (`\p{Default_Ignorable_Code_Point}`, `\p{Cf}`). Cuatro versiones de Unicode, cuatro conjuntos.
- **Señalar toda la categoría Cf.** Incluye signos que sí se pintan (U+0600–U+0605, U+06DD, U+070F): se señalaría texto visible de mensajes en árabe o siríaco.
- **Dejar pasar las secuencias de emoji válidas** (banderas de subdivisión, uniones de ancho cero). Exige tablas de secuencias por versión de Unicode en cuatro lenguajes y una regla con contexto; un fallo ahí es texto oculto que pasa.
- **Señalar también U+FE0F.** Un código en casi cada mensaje con emoji.
- **Dejar pasar un solo selector de variación detrás de un carácter visible.** Regla con contexto para un beneficio pequeño (ideogramas con variante), y un selector por letra sigue siendo un byte oculto por letra.

## Consecuencias

- Cambia lo que enseñan los cuatro verificadores para mensajes con los caracteres nuevos, y el aviso `Invisible` del importador.
- Cambia el campo `component` de dos eventos de detalle (`document.rejected` de un JWS compacto y `schema.initialized`).
- `sealedlines_protocol` publica `Requested`; deja de publicar `transcript::Fragment`, `transcript::fragments` y `ViewerCase::request_bytes`. `sealedlines_app::retry::Loaded` deja de ser pública.
- Una instantánea del lector con una petición cancelada y su ampliación incorporada ya no se restaura. La aplicación no puede haberla escrito.
- Los pasos `grant_envelope` y `grant_compact` de `case.restore_failed` desaparecen; nunca se emitieron.

## Pruebas

- Rust: `cargo test -p sealedlines-protocol` (`source::tests::rejections`, `source::tests::restore_rejections`, `viewer::verify::tests`, `viewer::tests::log_restore`, `document::tests::delivery`, `shown::tests`), `cargo test -p sealedlines-app` (`tests::{cases, request, grant, retry, demo, export}`), `cargo test -p sealedlines-qr`.
- Verify: `verify/test/display.mjs`, `verify/web/test/shown.mjs`, `verify/test/cli.mjs`.
- Escritorio: `ui/src/components/components.test.tsx`.
- Android: `ShownTest` (`sh scripts/android.sh --lint`).
- Configuración: `scripts/architecture/clippy-config.test.mjs`.
- No ejecutado: nada bajo `cfg(windows)` ni `cfg(target_os = "linux")` (no se tocó); las pruebas en dispositivo de Android (`--device`).
