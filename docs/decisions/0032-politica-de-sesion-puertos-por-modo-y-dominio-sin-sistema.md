# 0032 · Política de sesión en la aplicación, puertos por modo y un dominio que no toca el sistema

Fecha: 24 de diciembre de 2026

## Contexto

La cuarta auditoría de Rust puntuó la arquitectura con un 8 y el código con un 7,5. Sus hallazgos se agrupan en cuatro causas:

- **Reglas en la capa equivocada.** El plazo de inactividad, la vigencia de la vista de consentimiento y cuándo se da por emitido un borrador se decidían en `sealedlines-desktop`; «sin vigilancia de sesión no se abre» se decidía en `src-tauri`. El puerto `Clock::wall` no lo usaba ningún caso de uso.
- **El dominio llevaba infraestructura.** `sealedlines-protocol` leía `Instant::now` para anotar duraciones, pedía azar al sistema y dibujaba y leía códigos QR con `qrcode` y `rqrr`.
- **Puertos anchos.** `CaseStore` mezclaba fuente y lector y obligaba a comprobar el modo al ejecutar en tres sitios; `StoreGate` mezclaba almacenes, registro de guarda y silenciado del diagnóstico; `WriteStep` nombraba pasos del disco.
- **Errores que decían otra cosa.** Un expediente ausente salía como «no se puede abrir el almacén», borrar sin confirmar como un fallo de escritura, y los fallos de la frase de coacción como una entrada mal escrita. La referencia del recibo se normalizaba en el móvil y no en el escritorio.

La decisión 0031 retiró además las expresiones regulares que vigilaban el código Rust: tres garantías quedaban sin vigilancia y pasan aquí al compilador.

## Decisión

### 1. Política de sesión: `sealedlines_app::policy`

- `Activity` guarda la última actividad en hora de pared y decide el bloqueo automático: `IDLE_LIMIT` (300 s) sin actividad, o un reloj que retrocede. Deja el único evento `session.auto_lock`.
- `Consent<P>` es la vista de consentimiento en curso: se enseña con un identificador, vale una vez, para esa vista y durante `TICKET_LIFETIME` (el `PREVIEW_LIFETIME` del dominio). `check` dice si sirve sin gastarla; `redeem` la canjea y deja el único `consent.ticket_rejected`. El controlador comprueba la vista **antes** de abrir el diálogo de guardar.
- `session::open_or_create` recibe la vigilancia de sesión como puerto (`SessionWatch`) y, si no está en marcha, no crea ni abre nada (`AppError::Unwatched`, evento `session.monitor_unavailable`). `src-tauri` solo enciende o apaga un testigo (`WatchFlag`).
- `initial::commit_initial` recibe el trabajo previo (`&mut Drafting`) y marca el borrador como emitido cuando la entrega queda comprometida. Exportar otra vez o conceder una ampliación ya no descartan un borrador pendiente.

El reloj es siempre el puerto `Clock`; las pruebas de la política usan `FakeClock` y no esperan.

### 2. Puertos por modo, con garantía de tipos

- `CaseIndex` (lo común: lista, existencia, borrado y salidas reservadas), `SourceStore` y `ViewerStore`. La puerta entrega `OpenStore`, que es uno u otro. Cada caso de uso pide el que necesita: una operación de la fuente sobre el almacén del lector **no compila**, así que desaparecen las comprobaciones de modo en ejecución (`require` en la aplicación, en el almacén y en el doble en memoria) y el evento `vault.mode_mismatch`. Los casos de uso que valen en los dos modos (abrir un expediente, abrir un archivo de intercambio, repetir una salida) reciben `AnyStore` y hacen con cada variante lo suyo.
- En `sealedlines-store`, `Vault<M: Side>` lleva el lado en el tipo: `SourceVault` implementa `SourceStore` y `ViewerVault`, `ViewerStore`. Que un archivo de un modo no se abre como del otro sigue comprobándose al abrir, contra lo que el propio archivo declara.
- `StoreGate` (crear, abrir, destruir), `DuressGuard` (registro de guarda), `UnlockRecord` (constancia de un desbloqueo) y `SessionWatch` son puertos distintos; `session::Access` reúne los que necesita abrir un almacén.
- `WriteStep` nombra los pasos de la promesa del puerto (`prepare`, `write`, `publish`, `confirm`), no los del disco.
- El tamaño de página de la lista (`CASES_PER_PAGE`) es parte del puerto. Una página más allá del último expediente está vacía.

### 3. El dominio no lee el reloj, no abre el azar y no dibuja códigos

- **Reloj.** Se retira `metrics.rs`. Los eventos del dominio no llevan `duration_ms`; la duración de cada acción consta en `operation.completed`, que mide la capa de diagnóstico, y la de las operaciones del almacén en sus propios eventos. La capa de diagnóstico recibe su reloj (`DiagnosticsLayer::with_clock`) y sus pruebas lo adelantan en lugar de dormir.
- **Azar.** El dominio define el puerto `Entropy` (rellenar bytes con azar criptográfico). `SourceCase::new_v2` y `ViewerCase::make_request` lo reciben por parámetro; los casos de uso lo llevan en `Exchange`. El adaptador de producción es `sealedlines_store::SystemEntropy`, sobre `getrandom`. Dentro del dominio, un único módulo (`entropy.rs`) entrega esos bytes a bibliotecas mantenidas: `p256` construye la clave (`try_generate_from_rng`), `uuid` el identificador (`Builder::from_random_bytes`) y `rand` muestrea el desplazamiento con su generador criptográfico sembrado con la fuente inyectada. No hay criptografía propia: solo se cambia de dónde salen los bytes. Las sales de las revelaciones las sigue generando la biblioteca de SD-JWT, que no admite una fuente inyectada.
- **Identidad de una conversación importada.** Ya no es un identificador aleatorio: es la huella SHA-256 del archivo leído. Solo ata una revisión de tramo a su conversación y no sale de la memoria.
- **Códigos QR.** El dominio conserva las tramas, la regla de qué deja cada lectura (`Assembler::read`) y la forma admisible de una imagen. Dibujar y buscar códigos son puertos de la aplicación (`CodeDrawer`, `CodeReader`) que implementa el crate nuevo `sealedlines-qr` con `qrcode` y `rqrr`. El caso de uso `sealedlines_app::codes` (`draw` y `Scan`) lo usan igual el escritorio y el puente de Android, que por eso depende ahora de la aplicación y del adaptador.

### 4. Errores y eventos que dicen lo que pasa

- Una petición o una ampliación de un expediente que el almacén no guarda es `Error::UnknownReceipt`.
- Borrar sin confirmar es `UI_CONFIRMATION` con el motivo `confirm_delete`.
- Cada causa de la frase de coacción tiene su código (`DURESS_CURRENT`, `DURESS_PHRASE`, `DURESS_SAME`, `DURESS_WRITE`). No salen en el registro: esas acciones no dejan constancia.
- `ViewerCase::compare_receipt` recorta los espacios de la referencia dictada y devuelve el cotejo. Es el único sitio que normaliza.
- `Display` de los errores del dominio y de la aplicación es su código estable. Los textos para la persona viven solo en el catálogo de la interfaz.
- `verify_initial` devuelve `VerifiedInitial`, que une lo comprobado con los bytes exactos del sobre; `ViewerCase::open` no puede fallar.
- Un hecho, un evento: se retiran `import.range_accepted`, `case.deleted` y `request.created` del controlador; quedan `import.accepted`, `case.delete` y `request.prepared`.

### 5. Garantías que pasan al compilador

- **Lo que una capa no puede tocar.** `crates/protocol`, `crates/app` y `crates/desktop` tienen su `clippy.toml` con `disallowed-methods`, `disallowed-types` y `disallowed-macros`: `std::fs`, `std::env`, `std::process`, `std::net`, `Instant::now`, `SystemTime::now` y `thread_local!`; el dominio, además, `Uuid::new_v4`, `rand::rng`, `rand::random` y `rand::rngs::SysRng`. Cada crate niega esos tres lints en su código de producción desde la raíz (`cfg_attr(not(any(test, feature = "testing")), deny(...))`): las pruebas y su soporte sí leen reloj, disco y azar reales. Desde la decisión 0038, `crates/protocol` y `crates/app` prohíben además los métodos de `Path` que consultan el disco, `Instant::elapsed`, `SystemTime::elapsed` y `thread::sleep`. `scripts/functional.sh` pasa Clippy una segunda vez solo sobre esas tres bibliotecas, sin soporte de pruebas, que es donde la negación está activa.
- **Umbrales.** Clippy lee un solo `clippy.toml` por crate, así que esos tres repiten los umbrales de la raíz. `scripts/architecture/clippy-config.test.mjs` falla si divergen, si falta una prohibición básica o si un crate deja de negar los lints.
- **Sin `#[allow]`.** `clippy::allow_attributes` y `clippy::allow_attributes_without_reason` están en `deny`.
- **Contrato IPC.** Los archivos de `crates/desktop/tests/golden/` son la única copia de cada texto esperado: las pruebas Rust ya no repiten los literales. Un `match` sin comodín sobre `Action` (`golden_entry`) y otro sobre `Screen` (`golden_entries`) dejan de compilar si una variante nueva no nombra su caso dorado.
- **Dependencias.** `scripts/architecture/dependencies.mjs` recoge el crate nuevo y los cambios: el dominio ya no declara `qrcode` ni `rqrr`; `sealedlines-qr` declara solo esas dos; el almacén declara `getrandom`; el puente JNI puede depender del dominio, la aplicación y el adaptador de códigos; la raíz de composición nombra también el adaptador de códigos.

## Alternativas descartadas

- **Un puerto de azar con operaciones del dominio** (`identifier`, `signing_key`, `offset`). El adaptador habría tenido que construir claves P-256: la criptografía saldría del dominio y cada adaptador podría hacerlo a su manera. Con un puerto de bytes, las bibliotecas siguen en un único módulo.
- **Medir las duraciones del dominio en la aplicación.** Habría duplicado eventos para un mismo hecho, que es justo lo que corrige el hallazgo 10.
- **`ViewerCase::open(verificada, bytes)`.** Dejaría pasar unos bytes que no son los comprobados; `VerifiedInitial` los une al construirse.
- **Comprobar el modo una sola vez al ejecutar.** Menos cambio, pero la garantía seguiría dependiendo de que nadie olvide la comprobación, como pasaba en `cancel_request`, `reactivate_request` y `compare_receipt`.
- **Aplicar las listas prohibidas también a las pruebas.** Exigiría `#[expect]` en cada prueba que escribe un archivo temporal o lee el reloj; las pruebas ejercitan a propósito el sistema real.

## Consecuencias

- Persistencia y formatos no cambian: `examples/` y `schemas/` intactos, y los almacenes existentes se abren igual.
- Contrato IPC: aparece el motivo `confirm_delete`; `monitor_unavailable` pasa de rechazo del adaptador a motivo de la vista (la apertura rechazada devuelve una vista con `error`, no una promesa rechazada); desaparece `demo_prepare`, que no se podía producir; un borrador que el núcleo rechaza lleva `PROTO_DRAFT` en `error_code`, como en el registro. Las traducciones de `confirm_delete` a los seis idiomas son nuevas y necesitan la misma revisión de hablantes que el resto.
- Registro: los eventos de política salen con el componente `app`; `vault.wipe_failed` con el del almacén también en un borrado voluntario; los pasos de una escritura fallida se llaman `prepare`, `write`, `publish` y `confirm`.
- Las pruebas «un almacén rechaza lo del otro modo» desaparecen: lo que comprobaban ya no compila.
- `sealedlines-mobile` enlaza `sealedlines-app` y `sealedlines-qr`.

## Pruebas

- `cargo test -p sealedlines-app policy` — inactividad, vigencia de la vista, vigilancia de sesión y borrador emitido, con reloj falso.
- `cargo test -p sealedlines-app exchange_` — expediente ausente como `UnknownReceipt`.
- `cargo test -p sealedlines-qr` — el adaptador real contra el caso de uso de lectura.
- `cargo test -p sealedlines-diagnostics --test sealedlines_burst` — ventana de ráfaga sin esperas.
- `cargo test -p sealedlines-desktop` — códigos por causa, confirmación de borrado, vista comprobada antes del diálogo y doradas compartidas.
- `cargo clippy -p sealedlines-protocol -p sealedlines-app -p sealedlines-desktop --lib --locked -- -D warnings` — listas prohibidas.
- `node --test scripts/architecture/clippy-config.test.mjs` — umbrales repetidos y prohibiciones presentes.
