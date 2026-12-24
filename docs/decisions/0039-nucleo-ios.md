# 0039 · El núcleo del verificador móvil es un crate común; iOS lo recibe por una frontera de C

Fecha: 24 de diciembre de 2026

## Motivo

«SealedLines Verify» va a existir también para iPhone, con el mismo alcance que en Android (decisión 0023): abrir un `.slines`, leer códigos QR con la cámara, enseñar el veredicto y cotejar la referencia dictada. Solo verifica.

Hasta ahora `crates/mobile` era a la vez dos cosas: la sesión de verificación (`session.rs`, que elige las proyecciones que cruzan a la interfaz) y el puente JNI que la publica a la máquina virtual de Android. iOS necesita la primera y no puede usar la segunda: Swift llama a funciones de C, no a JNI. Y el veredicto tiene que ser el mismo en los dos teléfonos, byte a byte, porque el contrato de la interfaz (`mobile/android/app/src/test/resources/contract/`) es uno solo.

## Decisión

### 1. Tres crates: el núcleo, y un borde por plataforma

| Crate | Tipo | Declara | Qué hace |
| --- | --- | --- | --- |
| `sealedlines-verifier` (`crates/verifier`) | biblioteca de Rust | dominio, aplicación, adaptador de códigos, `serde`, `serde_json` | La sesión (`session.rs`, movido sin cambiar una línea, con sus pruebas) y el JSON de cada respuesta. `#![forbid(unsafe_code)]`. |
| `sealedlines-mobile` (`crates/mobile`) | `cdylib` | `sealedlines-verifier`, `jni` | Puente JNI de Android. Traduce `byte[]` y `String` y nada más. |
| `sealedlines-ios` (`crates/ios`) | `staticlib` | `sealedlines-verifier` | Frontera de C de iOS. Traduce punteros y longitudes y nada más. |

`sealedlines-verifier` ofrece `Answers` (una sesión que responde con el JSON de la interfaz) y las mismas operaciones sobre la única sesión del proceso (`open_file`, `scan_frame`, `compare`, `reset`), además de los dos límites y de `INTERNAL`, el rechazo `MOBILE_INTERNAL`. La sesión del proceso, el candado y la escritura del JSON, que antes estaban en el puente JNI, viven ahí: los dos bordes dan el mismo JSON porque ninguno lo escribe.

Android no cambia: el paquete se sigue llamando `sealedlines-mobile`, la biblioteca `libsealedlines_mobile.so` y los símbolos `Java_org_sealedlines_verify_Core_*` son los mismos. Su biblioteca no lleva ningún símbolo `sealedlines_*` de iOS, y la de iOS no compila `jni`.

La medida de arquitectura (`scripts/architecture/dependencies.mjs`, decisión 0031) fija las tres listas: el núcleo con sus cinco dependencias, el puente solo con el núcleo y `jni`, la frontera solo con el núcleo. Una flecha entre los dos bordes, o de un borde al dominio, incumple.

### 2. La frontera: siete funciones de C

`mobile/ios/Core/sealedlines.h` (módulo `SealedLinesCore`, `module.modulemap` al lado):

```c
int64_t sealedlines_file_limit(void);
int64_t sealedlines_pixel_limit(void);
char *sealedlines_open_file(const uint8_t *bytes, size_t length);
char *sealedlines_scan_frame(uint32_t width, uint32_t height, const uint8_t *luma, size_t length);
char *sealedlines_compare(const uint8_t *text_utf8, size_t length);
void sealedlines_reset(void);
void sealedlines_string_free(char *answer);
```

Cada `char *` es el JSON del núcleo en UTF-8 terminado en NUL. Pasa a ser de quien llama, que lo libera con `sealedlines_string_free`. Nunca es `NULL`.

Lo que llega mal no provoca comportamiento indefinido que este lado pueda evitar, y se responde con el rechazo que la interfaz ya conoce, `{"status":"rejected","code":"MOBILE_INTERNAL"}`:

| Entrada | Respuesta |
| --- | --- |
| Puntero nulo con longitud distinta de cero | `MOBILE_INTERNAL`, sin leer nada |
| Longitud mayor que `isize::MAX` (no puede ser la de ningún bloque) | `MOBILE_INTERNAL`, sin leer nada |
| Referencia que no es UTF-8 | `MOBILE_INTERNAL`; la sesión sigue en pie |
| Pánico dentro del núcleo | `MOBILE_INTERNAL`; se olvida la sesión, que pudo quedar a medias |
| JSON con un byte nulo (no puede ocurrir: `serde_json` lo escapa) | `MOBILE_INTERNAL` |
| Puntero nulo con longitud cero | Entrada vacía: lo que diga el dominio. Swift entrega así un `Data` vacío. |
| Imagen cuya longitud no es `width * height` | Aviso `QR_IMAGE` del lector, igual que en Android |
| `sealedlines_string_free(NULL)` | Nada |

Lo que la frontera no puede comprobar, y queda como contrato de quien llama (lo cumple una sola clase de Swift): que un puntero no nulo apunte de verdad a `length` bytes legibles durante la llamada, y que a `sealedlines_string_free` solo se le dé, una vez, una respuesta de este núcleo.

Hay cinco bloques `unsafe`, de una expresión cada uno y con su comentario `SAFETY`: leer los bytes prestados (`slice::from_raw_parts`, tras comprobar el puntero y la longitud), las tres llamadas con las que las funciones públicas pasan su contrato a esa lectura, y recuperar la cadena para liberarla (`CString::from_raw`). Los pánicos se detienen con `catch_unwind` (el perfil de `release` no usa `panic = "abort"`).

### 3. La cabecera no puede divergir de lo exportado

- La prueba `header_declares_exactly_what_is_exported` de `crates/ios` lee el código de la frontera, deriva el prototipo de C de cada función marcada con `#[unsafe(no_mangle)]` (nombre, tipos y orden de los parámetros, tipo devuelto) y exige que sea, línea a línea, lo que declara `sealedlines.h`. Una función nueva, retirada o con otra firma la hace fallar hasta que la cabecera la siga. Un tipo sin equivalente conocido en C también.
- `scripts/ios.sh` lee los nombres de la cabecera y exige con `nm` que cada segmento de la biblioteca compilada exporte exactamente esos símbolos `sealedlines_*`, ni uno más.

### 4. `scripts/ios.sh`

Solo en macOS (en otro sistema se detiene con un mensaje). Comprueba las herramientas y la versión mayor mínima de Xcode (`xcode` en `scripts/tools.properties`), añade los destinos de Rust del toolchain fijado y compila `sealedlines-ios` con `--locked --release` para `aarch64-apple-ios`, `aarch64-apple-ios-sim` y `x86_64-apple-ios`. Une los dos del simulador con `lipo` y crea `target/ios/SealedLinesCore.xcframework` con `xcodebuild -create-xcframework`: dos carpetas, `ios-arm64` e `ios-arm64_x86_64-simulator`, cada una con `libSealedLinesCore.a`, `Headers/sealedlines.h` y `Headers/module.modulemap`. Comprueba arquitecturas y símbolos y escribe la huella SHA-256 de cada biblioteca.

Con `--core` termina ahí. Sin esa opción exige `mobile/ios/SealedLinesVerify.xcodeproj`, comprueba el formato de las fuentes Swift (`swift format lint --strict`), crea un simulador propio (o usa el de `IOS_SIMULATOR_UDID`), lo arranca y espera a que esté listo (`simctl bootstatus`), ejecuta `xcodebuild test` con `CODE_SIGNING_ALLOWED=NO`, escribe un diagnóstico si las pruebas fallan, y apaga y borra solo lo que arrancó o creó. No firma ni instala en ningún teléfono.

El núcleo se compila con el destino de despliegue por omisión de Rust (iOS 10.0 con Rust 1.100.1), el más bajo que admite: una biblioteca más antigua que la aplicación enlaza sin avisos sea cual sea la versión mínima que fije el proyecto de Xcode, y el núcleo no llama a ninguna API de iOS.

## Alternativas

- **Un solo crate con las dos fronteras y `cfg` por plataforma.** Un `cdylib` + `staticlib` con `jni` solo para `target_os = "android"`. El código JNI dejaría de compilarse en el escritorio, donde hoy pasa Clippy y se revisa en cada control; y sin `cfg`, la biblioteca de Android llevaría los símbolos de iOS e iOS compilaría `jni`. Descartada.
- **`crates/ios` dependiendo de `sealedlines-mobile`.** Obliga a que `mobile` sea también `rlib` y arrastra `jni` a iOS. Descartada.
- **Incluir `session.rs` en los dos crates con `#[path]`.** Dos copias compiladas de la sesión, sus pruebas ejecutadas dos veces y el JSON escrito en dos sitios. Descartada.
- **UniFFI o `swift-bridge`.** Generan la cabecera y el Swift, pero añaden dependencias y un generador para siete funciones cuyo único tipo compuesto es una cadena JSON que ya tiene contrato y lector estricto en la interfaz. Descartadas; la cabecera a mano queda vigilada por una prueba.
- **`cbindgen` para generar la cabecera.** Una herramienta más que fijar y auditar, y la cabecera pasaría a ser un producto de la compilación en lugar de un archivo que la aplicación puede leer en el repositorio. La prueba da la misma garantía sin dependencia.
- **Responder `NULL` ante una entrada inválida.** Obliga a cada llamada de Swift a tratar un caso que la interfaz ya sabe pintar como rechazo. Descartada: una sola forma de respuesta.
- **Abortar el proceso ante un pánico** (`panic = "abort"` o dejarlo cruzar). Cerraría la aplicación con un archivo hostil que encontrara un fallo del núcleo. Descartada.
- **Un `.framework` dinámico.** Habría que firmarlo y empaquetarlo dentro de la aplicación; la biblioteca estática se enlaza y desaparece.

## Consecuencias

- El área de trabajo tiene diez crates. `cargo build --workspace` compila también la biblioteca estática de iOS en los seis ejecutores (solo para Clippy y pruebas, como ya ocurría con el `cdylib` de Android).
- `crates/mobile/src/session.rs` y `session/tests.rs` están ahora en `crates/verifier/src/`, sin cambios de contenido. `Contract.java` y varias decisiones anteriores nombran las pruebas «de `crates/mobile`»: son las de `crates/verifier`.
- Un cambio en la frontera de C exige cambiar la cabecera en el mismo commit; un cambio en el JSON sigue exigiendo cambiar los ejemplos del contrato, que ahora leen tres juegos de pruebas (el núcleo, la frontera de iOS y Java).
- La frontera no instala ningún gancho de pánico: el mensaje de un pánico saldría por la salida de errores del proceso, como en cualquier programa de Rust. El núcleo no entra en pánico con ninguna entrada conocida.
- La versión mínima de Xcode es la que se usó (27). Con otra anterior el guion se detiene; bajarla es cambiar una línea de `scripts/tools.properties` tras comprobarla.

## Pruebas

Ejecutadas en macOS (Apple Silicon), Xcode 27.3, Rust 1.100.1:

- `cargo test --locked -p sealedlines-ios`: 13 pruebas. Llaman a las funciones `extern "C"` con los nueve archivos de `examples/interop` y `examples/interop-v2` y comparan cada respuesta con la de `Answers`; leen por códigos los dos ejemplos iniciales, imagen a imagen, contra la sesión; cotejan la referencia antes de abrir, con otra, con la buena y tras `reset`, contra los ejemplos del contrato de Android; y cubren puntero nulo con y sin longitud, longitud imposible, imagen con otra longitud, UTF-8 no válido, pánico, respuesta con byte nulo, liberación de cada cadena y de `NULL`, y la cabecera.
- `cargo test --locked -p sealedlines-verifier`: las 25 pruebas de la sesión, las mismas que antes en `crates/mobile`, sin cambiar ninguna.
- `npm run architecture -- --enforce`: 10 crates medidos, 0 incumplimientos. `scripts/architecture/dependencies.test.mjs` añade que ni el puente ni la frontera pueden declarar `serde_json` ni nombrarse entre sí.
- `sh scripts/ios.sh --core`: xcframework con los tres segmentos y los siete símbolos en cada uno.
- Un programa de Swift de prueba (fuera del repositorio) que importa `SealedLinesCore` enlazó contra los tres segmentos y, ejecutado en un simulador de iPhone con `simctl spawn`, abrió `examples/interop/01-inicial.slines` (`verified`), cotejó su referencia (`matched`), recibió `MOBILE_INTERNAL` con un puntero nulo y `QR_IMAGE` con una imagen incoherente.
- `sh scripts/check.sh` y `sh scripts/android.sh --lint`: salida 0 (Android compila, pasa sus pruebas JVM y Lint con la biblioteca que sale de `sealedlines-mobile`).

Sin verificar: un iPhone real (no hay certificados de firma), y la parte de `scripts/ios.sh` que compila y prueba la aplicación, que depende del proyecto de Xcode.
