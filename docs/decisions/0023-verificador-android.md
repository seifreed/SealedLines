# 0023 · SealedLines Verify para Android: núcleo Rust por JNI y pantalla nativa mínima

2026-12-23. SealedLines gana presencia en móvil con una aplicación Android que **solo verifica**: abre una entrega inicial desde un archivo `.slines` o la lee de los códigos animados de otra pantalla y muestra el veredicto del mismo verificador que usa el escritorio. No crea expedientes, no guarda nada y no declara el permiso `INTERNET`. No cambia el formato de intercambio, el de trama ni el contrato IPC del escritorio.

## Motivo

Quien recibe una entrega suele tener a mano un teléfono, no un equipo con la aplicación instalada. El formato de trama de la [decisión 0013](0013-intercambio-por-codigos.md) ya permite pasar una entrega de una pantalla a una cámara. Faltaba un lector móvil que no reimplementara la criptografía.

## Alternativas

| Vía                                                                           | Núcleo                       | Piezas nuevas                                                                                                                                                                                                                                   | Resultado                                                                                                                                           |
| ----------------------------------------------------------------------------- | ---------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------- |
| **a) Objetivo Android de Tauri 2** en un paquete aparte                       | El mismo Rust                | Proyecto Android generado por Tauri, `tauri`, `wry` y sus complementos para Android, una segunda interfaz web con su compilación npm, vista web del sistema, permisos de cámara de la vista web y un complemento de diálogo para abrir archivos | Descartada: más dependencias y más superficie (vista web) para tres pantallas, y la cámara dentro de la vista web de Android depende del fabricante |
| **b) Biblioteca Rust por JNI y pantalla nativa con las API de la plataforma** | El mismo Rust                | Un crate `cdylib` con `jni`, un proyecto Gradle en Java y ninguna dependencia de terceros en la aplicación                                                                                                                                      | **Elegida**                                                                                                                                         |
| c) UniFFI o un generador de enlaces                                           | El mismo Rust                | Generador, tiempo de ejecución y Kotlin                                                                                                                                                                                                         | Descartada: cinco funciones no justifican un generador                                                                                              |
| d) Página web autocontenida abierta en el navegador del teléfono              | Otro (`verify/`, TypeScript) | Ninguna en Android                                                                                                                                                                                                                              | Es otro entregable (el verificador sin instalación); no reutiliza el núcleo Rust ni lee códigos con la misma función                                |
| e) Reescribir el verificador en Kotlin                                        | Otro                         | Bibliotecas JOSE y SD-JWT de la JVM                                                                                                                                                                                                             | Descartada: tercera implementación del formato                                                                                                      |

## Decisión

1. **Crate `sealedlines-mobile`** (`crates/mobile`), miembro del área de trabajo. _Así era el 2026-12-23. Desde la [decisión 0039](0039-nucleo-ios.md) la sesión (`session.rs`, sus pruebas y el JSON de cada respuesta) vive en `sealedlines-verifier` (`crates/verifier`); `crates/mobile` depende de ese crate y de `jni`, y solo tiene `lib.rs` (el puente JNI) y `tests.rs`. Lo que sigue describe el reparto original._ Depende solo de `sealedlines-protocol` (regla añadida a `scripts/architecture.sh`): no enlaza el almacén, SQLCipher ni OpenSSL, así que la compilación cruzada es Rust puro. Tiene dos archivos:
   - `session.rs`, con `#![forbid(unsafe_code)]`: la sesión en memoria. Abre un archivo con `Envelope::read`, `verify_initial` y `ViewerCase::open`; lee imágenes con `codes::read_image` y `codes::Assembler`; coteja la referencia con `ViewerCase::compare_receipt`. Devuelve proyecciones (`Report`, `Scan`, `Compared`) que se serializan como JSON y no llevan texto redactado: cada rechazo o aviso viaja como código estable y sus cifras. Las pruebas de este módulo se ejecutan en el escritorio con el resto del área de trabajo.
   - `lib.rs`: seis funciones nativas con `jni` 0.22.5, la última versión estable del registro. Lo único `unsafe` son los atributos `#[unsafe(export_name = …)]` que publican cada función con el nombre que busca la máquina virtual; no hay ningún bloque `unsafe`. `jni` envuelve cada llamada y convierte un fallo en una excepción de Java, sin cruzar la frontera.
2. **Aplicación `org.sealedlines.verify`** (`mobile/android`), en Java y solo con las API de Android: `Activity`, selector de documentos del sistema, `camera2` e `ImageReader`. Sin AndroidX, sin Kotlin, sin vista web. La pantalla presenta el JSON del núcleo y no decide nada (desde la [decisión 0047](0047-android-verify-se-cierra-por-mutacion.md) lo lee `NativeEngine`, y el estado de la aplicación recibe las respuestas ya leídas): los códigos de rechazo son los del dominio y su texto sale de los recursos de la aplicación, en el idioma de la persona.
3. **Qué comprueba.** Una entrega inicial, v1 o v2. Una ampliación suelta se identifica y se explica que solo puede comprobarse en el expediente de escritorio que la pidió (la regla del visor exige la petición pendiente); una petición se identifica como tal. Es el mismo alcance que el visor ante un archivo sin expediente.
4. **Cámara.** La imagen pasa al núcleo como luminancia (plano Y), en el mayor tamaño que no supere `codes::MAX_PIXELS`. El núcleo busca los códigos, recompone el envío y, al completarse, verifica los bytes sin devolverlos a Java. La cámara se abre al entrar en la pantalla de lectura y se cierra al salir de ella, al cancelar, al terminar y al pasar la aplicación a segundo plano. Al girar la pantalla se suelta y se vuelve a abrir, y las tramas ya recibidas se conservan.
5. **Privacidad.** El manifiesto solo pide `CAMERA`; `scripts/android.sh` falla si la APK declara cualquier otro permiso. Sin copia de seguridad ni traspaso entre dispositivos. La ventana lleva `FLAG_SECURE`: el contenido no aparece en capturas ni en la vista de aplicaciones recientes (hasta la decimocuarta auditoría no lo afirmaba ninguna prueba; ahora lo hacen tres de `MainActivityTest`, [decisión 0047](0047-android-verify-se-cierra-por-mutacion.md)). El estado vive en un objeto en memoria que la actividad entrega a su sucesora en el giro de pantalla (`onRetainNonConfigurationInstance`), sin campos estáticos; no se escribe en el estado guardado de la actividad ni en disco. El campo de cotejo no aprende del teclado ni se guarda. El crate no instala ningún suscriptor de `tracing`: no hay registro.
6. **Compilación.** `sh scripts/android.sh` compila el núcleo para `arm64-v8a`, `armeabi-v7a` y `x86_64` con el enlazador del NDK (sin `cargo-ndk`), ejecuta las pruebas Java, monta la APK de depuración con el envoltorio de Gradle y comprueba los permisos. Queda fuera de `scripts/check.sh`, que sigue funcionando sin SDK de Android: allí el crate se compila para el equipo y pasa Clippy y sus pruebas. Toda la salida va a `target/android`.

## Versiones

Consultadas el 2026-12-23 en su registro oficial.

| Pieza                              | Versión             | Nota                                                                                                 |
| ---------------------------------- | ------------------- | ---------------------------------------------------------------------------------------------------- |
| `jni`                              | 0.22.5              | crates.io. El árbol ya contenía 0.21.1 por Tauri; ahora conviven las dos.                            |
| Gradle                             | 9.9.4               | Envoltorio con `distributionSha256Sum`; la huella de `gradle-wrapper.jar` coincide con la publicada. |
| Complemento de Android para Gradle | 9.5.3               | Última estable; 9.6.0 está en candidata.                                                             |
| NDK                                | 30.0.16248370 (r30) | Alinea las bibliotecas a 16 KiB por defecto.                                                         |
| Plataforma de compilación          | 37.2                | `targetSdk` 37, `minSdk` 29 (Android 10).                                                            |
| JDK                                | 17                  | El que exige el complemento.                                                                         |
| JUnit                              | 6.1.3               | Maven Central. Solo pruebas en la JVM; 6.2.0 está en versión preliminar.                             |
| `org.json`                         | 20261213            | Maven Central. Solo pruebas en la JVM: la misma API que trae Android.                                |
| `androidx.test:runner`             | 1.7.0               | Repositorio de Google. Solo en la APK de pruebas en dispositivo; 1.8.0 está en alfa.                 |

`eol-cli` no cataloga el NDK ni el complemento de Android: se usa el listado de `sdkmanager` y el repositorio Maven de Google.

## Consecuencias y límites

- `Cargo.lock` añade `jni` 0.22.5, `jni-macros`, `simd_cesu8`, `simdutf8`, `android_system_properties` y `windows-link`. Solo los enlaza `sealedlines-mobile`; el ejecutable de escritorio no cambia.
- `minSdk` 29: `SessionConfiguration` de `camera2` y el tema claro/oscuro del sistema existen sin bibliotecas de compatibilidad desde Android 10.
- «Abrir con» ofrece la aplicación cuando la ruta del documento acaba en `.slines` y, si la ruta no lleva nombre, cuando su tipo es `application/octet-stream` (ver la revisión de la sexta auditoría). En cualquier otro caso se usa «Abrir un archivo».
- La APK de depuración va firmada con la clave de depuración local de Android, distinta en cada equipo: dos compilaciones no son idénticas byte a byte. No hay variante de distribución ni certificado; no se publica en ninguna tienda.
- El lector `rqrr` no leyó en el emulador un código visto muy en oblicuo y sí de frente. No se ha probado con la cámara de un teléfono real ni con una pantalla real.

## Pruebas

- `cargo test -p sealedlines-mobile`: 23 pruebas (20 antes de la revisión de abajo) sobre `examples/interop/` y `examples/interop-v2/`: veredicto y referencia de la entrega inicial, cubo v2, copia alterada (`PROTO_SIGNATURE`), bytes ilegibles, exceso de tamaño, ampliación y petición sueltas, contrato JSON con la interfaz, lectura por códigos con el mismo veredicto que por archivo, progreso, imagen sin códigos, imagen mal formada, dimensiones negativas, código de otro envío sin perder el progreso, envío alterado, y cotejo que coincide, difiere o no tiene recibo.
- `sh scripts/android.sh --lint` en macOS ARM64: tres bibliotecas, APK de depuración, Android Lint con los avisos como errores y permisos de la APK (solo `android.permission.CAMERA`). `zipalign -c -P 16` confirma la alineación a 16 KiB.
- Emulador Android 15 (API 35, ARM64), con la APK instalada por `adb`:
  - `examples/interop/01-inicial.slines` elegido en el selector del sistema: «Entrega comprobada», referencia `456Dnf6b…k1bQ` igual a `esperado.json`, posición 3 revelada y posiciones 1 y 2 privadas.
  - Cotejo con otra referencia: «Los identificadores no coinciden». Con la correcta: «Coincide con la referencia de este recibo». El veredicto se conserva al girar la pantalla.
  - Copia con un carácter de la firma cambiado: «Entrega no válida», `PROTO_SIGNATURE`.
  - Cámara de la escena virtual del emulador: los ocho códigos de la misma entrega, mostrados de uno en uno, desordenados y con uno repetido, llevan el progreso de 1 a 7 de 8 y terminan en «Entrega comprobada» con la misma referencia. El código único de `02-pedir-contexto.slines` termina en «No es una entrega inicial».
  - El registro del sistema no contiene la referencia ni el texto revelado.
- Sin ejecutar: un teléfono real, Android 10 a 14 y 16 o posterior, dispositivos con páginas de 16 KiB, las ABI `armeabi-v7a` y `x86_64` (solo compiladas), TalkBack y el trabajo `android` de la integración continua.

## Revisión del 2026-12-23: tercera auditoría

La auditoría de `planning/AUDITORIA-3-JS.md` puso a la aplicación un 5,5 con siete hallazgos (22 a 28). Esta revisión los resuelve; lo que sigue sustituye a lo que arriba se contradiga.

### Estado y resultados atrasados (23, 24, 25)

`MainActivity` (381 líneas) hacía de todo y guardaba el veredicto en campos `static`. Ahora:

| Clase                                                                   | Qué hace                                                                                             | Android |
| ----------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------- | ------- |
| `Presenter`                                                             | Estado y transiciones: inicio, archivo, lectura, veredicto, cotejo, «atrás»                          | No      |
| `ViewState`, `Report`, `ScanEvent`, `Comparison`                        | Valores inmutables; las tres últimas leen el JSON del núcleo                                         | No      |
| `Texts`, `Languages`                                                    | Recurso de cada código del núcleo; idiomas que se ofrecen                                            | No      |
| `CameraLifecycle`, `BoundedInput`                                       | Vida del dispositivo de cámara; lectura acotada                                                      | No      |
| `MainActivity`                                                          | Recibe a la persona y al sistema (archivo, permiso, «atrás», ciclo de vida) y lo pasa al `Presenter` | Sí      |
| `Screens`, `ReportView`, `LanguageMenu`                                 | Pintan un `ViewState`; las posiciones salen de `item_line.xml`                                       | Sí      |
| `Scanner`, `CameraFeed`                                                 | Vista previa y elección de cámara; dispositivo, sesión e imágenes                                    | Sí      |
| `DocumentReader`, `BackNavigation`, `NativeEngine`, `VerifyApplication` | Documento elegido; «atrás»; puente al núcleo; hilos del proceso                                      | Sí      |

- **Identificador de petición.** Abrir un archivo, empezar una lectura y volver al inicio piden un identificador nuevo y encolan el vaciado de la sesión del núcleo. Un resultado solo se acepta con el identificador vigente, comprobado en el hilo del núcleo antes de llamar al verificador y en el principal antes de pintar. Un veredicto atrasado ya no cierra el lector.
- **Un solo hilo habla con el núcleo.** Verificación, tramas de la cámara, cotejo y vaciado pasan por el mismo hilo, en orden. Como el vaciado de una petición se encola al crearla, una llamada atrasada que llegara a ejecutarse queda siempre seguida de su vaciado: no puede dejar un recibo en el núcleo ni una trama suelta en la lectura siguiente.
- **Giro de pantalla.** El `Presenter` pasa de una actividad a la siguiente por `onRetainNonConfigurationInstance`, que es API de la plataforma y no está obsoleta. Un resultado que llega entre las dos se guarda en el estado y se pinta al engancharse la nueva. Si el sistema destruye la actividad sin girar, el estado se pierde y el núcleo se vacía.
- Alternativa descartada: conservar el estado en la clase `Application`. Viviría más que la pantalla que lo enseña y obligaría a olvidarlo a mano en cada salida.

### Fuga de la cámara (22)

`close()` paraba el hilo de la cámara con `quitSafely()`; si la apertura seguía en curso, su aviso `onOpened` se descartaba y el dispositivo quedaba abierto hasta morir el proceso.

- El hilo del núcleo y de la cámara lo crea `VerifyApplication` y dura lo que el proceso, así que ningún aviso se descarta. Es el mismo hilo que serializa las llamadas al núcleo.
- `CameraLifecycle` garantiza que todo dispositivo entregado se cierra exactamente una vez: el que llega cuando la lectura ya terminó se cierra al llegar.
- Alternativas descartadas: parar el hilo desde `onClosed` (hay que contar dispositivos pendientes y el hilo no para nunca si el servicio de cámara no responde) y un hilo por actividad (el aviso tardío sigue llegando a un hilo que puede haber terminado).

### «Atrás» (27)

«Atrás» vuelve al inicio desde la lectura y desde el veredicto y olvida el resultado; en el inicio lo atiende el sistema y sale. Sin AndroidX y sin suprimir avisos:

- **Android 16 o posterior**: `OnBackInvokedCallback`, registrado solo mientras hay adónde volver, de modo que el gesto de salir conserva su animación. Para aplicaciones con destino 36 o superior el sistema ya no entrega la tecla.
- **Android 10 a 15**: la tecla «atrás» en `onKeyUp`, que no está obsoleto. `onBackPressed` sí lo está y no se usa.
- Descartado: declarar `android:enableOnBackInvokedCallback` en el manifiesto para usar el aviso también en Android 13 a 15. Android Lint lo marca como `UnusedAttribute` con `minSdk` 29 y solo se podría silenciar. Sin el atributo esas versiones siguen entregando la tecla, que es lo que se usa.

### Idiomas (28)

Los siete del escritorio. El núcleo dejó de enviar texto en castellano: `Report`, `Scan` y `Compared` llevan códigos, y `Texts` elige el recurso. `mobile/android/app/src/test/resources/contract/codes.txt` enumera los códigos que el núcleo puede enviar (24 ese día; 26 el 2026-12-26, y el recuento no está escrito en ninguna prueba para que no envejezca); una prueba Rust (`every_code_the_core_can_send_is_in_the_interface_contract`, hoy en `crates/verifier`) falla si el dominio añade uno y una prueba Java si alguno no tiene texto propio (desde la [decisión 0047](0047-android-verify-se-cierra-por-mutacion.md), si no tiene el texto que lleva su nombre). Los textos de esos códigos son los de `ui/src/i18n/<idioma>/core.ts`; el resto reutiliza su glosario. Ningún hablante nativo los ha revisado todavía.

Calificadores de recursos, probados en emulador con `LanguagesTest`:

| Carpeta                         | Resultado                                                                                                                                                                                                                                                            |
| ------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `values-b+ca+ES+valencia`       | El complemento de Android 9.5.3 pierde la variante al compilar (el recurso queda como `ca-ES-`) y el enlazado lo funde con `values-ca` sin avisar. `aapt2` a mano sí la conserva                                                                                     |
| `values-b+ca+Latn+ES+valencia`  | Conserva la variante, pero Android lo prefiere a `values-ca` para `ca-ES` porque coincide la región: el catalán de España vería valenciano                                                                                                                           |
| **`values-b+ca+Latn+valencia`** | **Elegida.** `ca`, `ca-ES`, `ca-AD`, `ca-FR` y `ca-IT` ven catalán; `ca-ES-valencia` y `ca-valencia`, valenciano                                                                                                                                                     |
| **`values-oc`**                 | **Elegida** para el aranés: `oc`, `oc-ES`, `oc-FR` y `oc-ES-aranes`. Es el criterio del escritorio (cualquier occitano). La carpeta `b+oc+ES+aranes` no se probó: lleva región y variante, como la primera fila, y dejaría sin aranés al occitano de fuera de España |
| `values-es` (generada)          | Android busca entre todos los idiomas preferidos antes de recurrir a `values`: con «español, inglés» elegía `values-en`. Una tarea de Gradle copia `values` a `values-es` al compilar                                                                                |

- **Selector en el inicio.** Los ajustes de Android no ofrecen valenciano ni occitano: en el emulador de Android 15 la lista de idiomas de la aplicación solo muestra català, English, español, euskara y galego. Por eso el inicio lleva un selector con los siete, que usa el idioma por aplicación del sistema (`LocaleManager`, Android 13 o posterior); la elección la guarda el sistema, no la aplicación. En Android 10 a 12 el selector no aparece y se sigue el idioma del sistema.
- Desde Android 14 la aplicación declara además sus idiomas al sistema (`setOverrideLocaleConfig`). El atributo `android:localeConfig` del manifiesto se descartó por el mismo aviso `UnusedAttribute`.
- Como el estado guarda códigos y no textos, cambiar de idioma con un veredicto a la vista lo vuelve a escribir en el idioma nuevo.

### Otros (26)

El aviso «Hecho» del teclado devuelve `true` cuando coteja y cierra el teclado; el tamaño de lectura es una constante con nombre en `BoundedInput`.

### Dependencias de compilación verificadas

`mobile/android/gradle/verification-metadata.xml` fija el SHA-256 de 217 componentes (artefactos y metadatos), generado desde una carpeta de Gradle vacía. El único artefacto distinto por sistema es `aapt2`: se añadieron los de GNU/Linux y Windows con la huella del archivo descargado de `maven.google.com`, cuyo SHA-1 coincide con el publicado. Comprobado: una compilación desde cero pasa con el archivo, y un proyecto de prueba resuelve los dos artefactos añadidos y falla si se altera una huella.

### Pruebas de la revisión

- `cargo test -p sealedlines-mobile`: 23 pruebas; las del contrato comparan cada proyección con su ejemplo.
- JVM, `testDebugUnitTest`: 99 pruebas JUnit. Las de `Presenter` usan hilos de pega que solo avanzan cuando la prueba lo dice y reproducen cada orden de llegada: veredicto atrasado con el lector abierto, con otro archivo y tras volver al inicio; resultado que llega durante el giro; trama de una lectura cancelada; cotejo atrasado.
- Dispositivo, `connectedDebugAndroidTest`: 21 pruebas, en emuladores de Android 13 (API 33), 15 (API 35) y 17 (API 37), ARM64. `CameraReleaseTest` cancela la lectura en el mismo hilo que la pide, antes de que pueda llegar `onOpened`, y espera a que el sistema anuncie la cámara libre. `CoreContractTest` usa el núcleo real por JNI y el `org.json` de la plataforma con `examples/interop/` y `examples/interop-v2/`. `LanguagesTest` comprueba qué recurso elige Android para cada idioma y cada orden de preferencia.
- `sh scripts/android.sh --lint`: avisos del compilador (`-Xlint:all -Werror`) y de Android Lint como errores, sin supresiones.
- A mano en los tres emuladores, con la APK instalada por `adb`:
  - `01-inicial.slines` v1 y v2 por el selector de documentos y por «Abrir con»: «Entrega comprobada», referencia de `esperado.json`, 1 mensaje a la vista y 2 (v1) o 15 (v2) posiciones privadas. Copia alterada: `PROTO_SIGNATURE`. Petición y ampliación sueltas: «No es una entrega inicial».
  - Cotejo que difiere y que coincide, este con «Hecho» del teclado; el veredicto y el cotejo siguen tras girar.
  - Cámara de la escena virtual con las ocho tramas desordenadas y una repetida: el progreso se conserva tras dos giros a mitad de lectura y termina en «Entrega comprobada»; al acabar no queda ningún cliente de cámara.
  - Abrir el lector y cerrarlo enseguida, 20 veces en Android 15 y 15 en Android 17 con esperas de 0 a 0,4 s: tantas desconexiones como conexiones en el servicio de cámara y ningún cliente al final.
  - «Atrás» desde el veredicto y desde la lectura vuelve al inicio y suelta la cámara; en el inicio sale. En Android 13 y 15 por tecla; en Android 17 por `OnBackInvokedCallback`.
  - Permiso de cámara denegado y concedido desde el diálogo del sistema.
  - Idioma del sistema en `ca-ES-valencia`, `oc-ES` y `gl-ES`: valenciano, aranés y gallego. Selector del inicio: valenciano, aranés, castellano (con inglés como segundo idioma del sistema), euskera y «el del sistema». Cambio de idioma con un rechazo a la vista en los siete.
- Sin ejecutar: un teléfono real y su cámara, Android 10 a 12, 14 y 16 (no hay imagen instalada; el camino de «atrás» por tecla y la ausencia de selector en 10 a 12 no se han visto en ejecución), dispositivos con páginas de 16 KiB, las ABI `armeabi-v7a` y `x86_64`, TalkBack, y el trabajo `android` de la integración continua con la verificación de dependencias en GNU/Linux.

### Límites que siguen

- El fallo del complemento de Android con las variantes de idioma hay que volver a comprobarlo al subir su versión; `LanguagesTest` en dispositivo lo detecta.
- Las pruebas en dispositivo no forman parte de `scripts/android.sh` ni de la integración continua: necesitan un emulador.
- Las pruebas de la JVM usan la implementación de `org.json` de Maven Central, no la de Android; `CoreContractTest` cubre la de la plataforma en dispositivo.

## Revisión del 2026-12-24: cuarta auditoría

La auditoría de `planning/AUDITORIA-4-JS.md` puso a la aplicación un 8 con los hallazgos 22 a 25. Esta revisión los resuelve; lo que sigue sustituye a lo que arriba se contradiga.

### Un informe que no se entiende entero es un rechazo (22)

`Report` saltaba las posiciones que no eran un objeto, daba posición 0 a la que no traía número y aceptaba un «verified» sin lista de posiciones: la pantalla enseñaba «Entrega comprobada» con un recibo distinto del firmado.

- `Fields` lee cada objeto del núcleo de forma estricta: solo los campos esperados y cada uno con su tipo, sin conversiones ni valores por defecto. Lo usan `Report`, `ScanEvent` y `Comparison`.
- Un «verified» exige referencia no vacía y todas las posiciones, numeradas desde 1 y sin saltos, que es como las escribe el núcleo; una posición revelada trae alias y texto, y una privada, ninguno. Un campo desconocido también invalida el informe: la aplicación y el núcleo viajan en la misma APK, así que no hay versiones que conciliar, y enseñar como comprobado algo que trae un dato que nadie pinta es peor que rechazarlo.
- El rechazo lleva un código propio, `MOBILE_UNREADABLE`, distinto de `MOBILE_INTERNAL` (que envía el núcleo si no puede escribir una proyección). Lo pone la aplicación, nunca el núcleo. Está en `codes.txt`, que con él enumera 26 códigos (aquí constaban 25: la cifra no contaba `PROTO_DRAFT`, añadido la víspera en `08e1ea70`); la prueba Rust comprueba además que ningún código propio coincide con uno del dominio. Tiene texto en los siete idiomas, sin revisar por hablantes nativos.
- Una respuesta de lectura que no se entiende termina la lectura con ese rechazo (antes dejaba la cámara buscando para siempre), y un cotejo ilegible es `FAILED` con el mismo código, nunca una coincidencia.
- Una excepción al llamar al núcleo (`jni` convierte sus fallos en `RuntimeException`) es un rechazo `MOBILE_INTERNAL`; antes cerraba el proceso en el hilo del núcleo.
- Alternativa descartada: tolerar campos desconocidos por compatibilidad futura. No hay compatibilidad que proteger y contradice «lo que no se entiende es un rechazo».

### Proveedor de documentos ajeno (23)

La actividad está exportada para «Abrir con», así que el documento lo sirve cualquier aplicación. Las excepciones de su proveedor que cruzan de proceso (`IllegalStateException`, `IllegalArgumentException`, `NullPointerException`, `UnsupportedOperationException`, `SecurityException`) llegaban al hilo de lectura y cerraban la aplicación. `DocumentReader` convierte cualquier `RuntimeException` de la apertura, la lectura o el cierre en fallo de lectura: «No se pudo abrir ese archivo». Recibe la apertura como una función, así que se prueba en la JVM.

### Referencia y cotejo, anuncios, núcleo y sensor (24)

- **Giro con el cotejo hecho.** La referencia escrita vive en `ViewState` junto al resultado de cotejarla, solo en memoria. Sobreviven juntas al giro, y corregir la referencia retira el resultado, que era de otra. Un cotejo que llega cuando la referencia ya es otra se descarta. Alternativa descartada: borrar el resultado al girar; se perdía un dato que la persona acababa de obtener.
- **Anuncios repetidos.** El `Presenter` no vuelve a pintar el mismo progreso o el mismo aviso, y `Labels` solo escribe en un rótulo cuando su texto cambia. El veredicto se anuncia una vez, como título de su panel; su rótulo ya no es además región viva.
- **`Presenter.Engine`.** Los dos límites del núcleo son métodos del puerto. `Scanner` y `DocumentReader` ya no llaman a `Core`; solo lo hace `NativeEngine`.
- **Orientación del sensor.** `PreviewGeometry` calcula el giro de la imagen con `SENSOR_ORIENTATION`, el giro real de la pantalla y el sentido de la cámara, y da a la vista previa el mayor tamaño que conserva la proporción. El sistema gira por su cuenta el contenido de un `SurfaceView`; la aplicación solo decide el tamaño. La vista previa se coloca cuando su hueco tiene medida (antes podía colocarse con el tamaño de la imagen si la pantalla aún no se había medido) y se reajusta si cambia.
- La pantalla de lectura tiene una disposición apaisada (`layout-land/pane_scan.xml`): con las piezas en columna a la imagen le quedaba una franja de un tercio del alto.

### Pruebas de lo que no las tenía (25)

| Clase                         | Lógica sacada a Java puro                                           | Prueba                                                                   |
| ----------------------------- | ------------------------------------------------------------------- | ------------------------------------------------------------------------ |
| `Screens`                     | `CameraGate`: cuándo se enciende y se suelta la cámara              | `CameraGateTest` (JVM); `MainActivityTest`, `ScanScreenTest`, `LabelsTest` |
| `ReportView`                  | `Texts.comparison`; la referencia pasa al `Presenter`               | `TextsTest`, `PresenterTest` (JVM); `MainActivityTest`                   |
| `Scanner`                     | `PreviewGeometry`                                                   | `PreviewGeometryTest` (JVM); `ScanScreenTest`                            |
| `MainActivity`, `LanguageMenu` | Nada más que extraer: reciben al sistema y delegan                 | `MainActivityTest`                                                       |
| `BackNavigation`              | Nada más que extraer                                                | `MainActivityTest`, `ScanScreenTest`, por tecla y por aviso              |
| `DocumentReader`              | Recibe la apertura como función                                     | `DocumentReaderTest` (JVM); `MainActivityTest`                           |

Las pruebas en dispositivo usan solo la instrumentación de la plataforma (`Instrumentation`, `UiAutomation`), sin dependencias nuevas: `verification-metadata.xml` no cambia. La APK de pruebas declara un proveedor de documentos (`ForeignDocuments`) que corre en otro proceso y con otro usuario, como una aplicación ajena de verdad. `VerifyApplication.engine(…)` es la costura por la que una prueba sustituye el verificador para inyectar respuestas que el núcleo real no da; la aplicación no la llama.

Android Lint revisa también las fuentes de prueba (`checkTestSources`).

### Otros cambios del repaso

- Una cámara que falla antes de abrirse se cierra una sola vez (`CameraFeed` la cerraba dos veces si ya la tenía la lectura).
- Los textos de un cotejo salen de `Texts`, como el resto.

### Pruebas de la revisión

- `cargo test -p sealedlines-mobile`: 24 pruebas.
- JVM, `testDebugUnitTest`: 220 pruebas JUnit.
- Dispositivo, `connectedDebugAndroidTest`: 58 pruebas (57 ejecutadas y 1 omitida por versión en cada emulador), en emuladores propios de Android 15 (API 35) y Android 17 (API 37), ARM64, con la cámara de la escena virtual:
  - entrega servida por otra aplicación, copia alterada, petición y ampliación;
  - proveedor que lanza cada una de las cinco excepciones o no tiene el documento, y la aplicación sigue comprobando después;
  - informe con una posición ilegible y núcleo que lanza una excepción, inyectados;
  - giro real de la pantalla con el cotejo hecho (coincide y difiere) y con la referencia a medias;
  - lectura con la cámara en las cuatro orientaciones: la vista previa conserva la proporción de la imagen girada (calculada en la prueba con la fórmula de la documentación de `camera2`, no con el código de la aplicación), siguen llegando imágenes y la lectura es la misma; media vuelta no recrea la pantalla ni suelta la cámara;
  - «atrás» desde el veredicto, desde la lectura y en el inicio: por tecla en Android 15 y por `OnBackInvokedCallback` en Android 17;
  - selector de idioma.
- Cada corrección se comprobó al revés: con el código anterior fallan 43 pruebas de `ReportTest`; quitando por separado la captura de `RuntimeException`, la proporción de la vista previa, la referencia en el estado, la lectura estricta o la escritura condicional de los rótulos, fallan las pruebas en dispositivo correspondientes (la del proveedor, con la `IllegalStateException` del proveedor en el hilo de lectura).
- A mano, en el emulador de Android 15: capturas de la pantalla de lectura en las cuatro orientaciones; la imagen de la escena conserva su posición respecto al panel y su proporción en las cuatro.
- `sh scripts/android.sh --lint`, sin supresiones.
- Sin ejecutar: un teléfono real y su cámara, un dispositivo con el sensor montado a 0, 180 o 270 grados (el del emulador está a 90; los demás casos solo se prueban en la JVM), la cámara delantera, Android 10 a 14 y 16, TalkBack (se prueba que el rótulo no se reescribe, no lo que el lector dice), dispositivos con páginas de 16 KiB y las ABI `armeabi-v7a` y `x86_64`.

## Revisión del 2026-12-24: quinta auditoría

La auditoría de `planning/AUDITORIA-5-JS.md` puso a la aplicación un 9 con dos hallazgos (H6 y H7). Esta revisión resuelve H6 y lo que apareció al comprobarlo; H7 (ejecutar las pruebas en dispositivo en el control) es de los flujos y queda fuera de este cambio. Lo que sigue sustituye a lo que arriba se contradiga.

### El veredicto no se queda en las vistas que dejan de verse (H6)

Las tres pantallas son paneles de la misma ventana y solo se ocultan. Al volver al inicio, los `TextView` de las posiciones, la referencia del recibo, la referencia escrita y `ReportView.shown` conservaban el recibo descifrado hasta el siguiente veredicto.

- `ReportView.clear()` vacía el título, la explicación y el código del veredicto, la referencia del recibo, las posiciones (`removeAllViews`), su recuento, el campo de cotejo, su resultado y el título del panel, y olvida el informe pintado. `Screens.render` lo llama siempre que la pantalla no es la del veredicto. Llamarlo dos veces no cambia nada.
- Un veredicto que no es una entrega comprobada vacía también el recibo del anterior: la vista no depende de que alguien pase antes por el inicio.
- Qué ocurre en cada salida:

| Salida                                              | Estado (`Presenter`)                        | Vistas                                                |
| --------------------------------------------------- | ------------------------------------------- | ----------------------------------------------------- |
| «Comprobar otra entrega», «atrás»                   | Inicio; núcleo vaciado                      | Vacías                                                |
| Abrir otro archivo, también con «Abrir con»         | Inicio con «Comprobando»; núcleo vaciado    | Vacías mientras se comprueba el nuevo                 |
| Leer códigos                                        | Lectura (solo el número de tramas)          | Vacías                                                |
| Giro de pantalla                                    | Se conserva en memoria                      | Las de la pantalla anterior se destruyen con ella     |
| Otra aplicación delante (segundo plano)             | Se conserva en memoria                      | Se conservan; `FLAG_SECURE` las deja fuera de capturas y de recientes |
| Cierre de la actividad                              | Inicio; núcleo vaciado                      | Se destruyen                                          |

El veredicto se conserva en segundo plano a propósito: el paso siguiente es cotejar la referencia que la fuente da por otro canal, que a menudo llega por otra aplicación del mismo teléfono. Borrarlo obligaría a abrir la entrega otra vez cada vez que se consulta. No se escribe en el estado guardado de la actividad: una prueba serializa ese estado y busca en él el recibo, el alias, el mensaje y la referencia escrita.

### El autorrelleno del sistema recibía la pantalla del veredicto

Para comprobar H6 a mano se volcó el montón de Java de la aplicación tras volver al inicio. El texto escrito había desaparecido, pero el mensaje revelado y la referencia del recibo seguían vivos, retenidos por un `android.app.assist.AssistStructure` que colgaba de una referencia global de JNI. Era la estructura de la pantalla que la plataforma construye para el autorrelleno: al tocar el campo de cotejo se abría una sesión de «autorrelleno aumentado» (en el emulador, hacia Android System Intelligence; `dumpsys autofill` listaba una petición `aug:` por cada veredicto con el campo tocado). `android:importantForAutofill="no"` en el campo no lo evita: el autorrelleno aumentado se dispara precisamente para las vistas no importantes, y la estructura incluye el texto de todas las vistas de la ventana. Con otro servicio de autorrelleno instalado, el destinatario sería ese servicio.

`MainActivity.getSystemService` devuelve `null` para el gestor de autorrelleno, que es lo que la plataforma devuelve en un dispositivo sin autorrelleno: todas las vistas de la ventana piden el gestor a su contexto y, sin él, ninguna abre sesión. La raíz del diseño lleva además `importantForAutofill="noExcludeDescendants"`. Nada de la aplicación se rellena solo, así que no se pierde ninguna función.

| Alternativa                                                             | Por qué no                                                                                   |
| ----------------------------------------------------------------------- | -------------------------------------------------------------------------------------------- |
| Solo `importantForAutofill` en la raíz                                  | No detiene el autorrelleno aumentado ni las peticiones que incluyen las vistas no importantes |
| Subclases de `EditText` y `Spinner` con `getAutofillType()` sin tipo    | Dos clases de vista para lo mismo, y una vista rellenable añadida más tarde volvería a abrir sesión |
| `AutofillManager.cancel()` al enfocar                                   | Llega tarde: la estructura ya se ha entregado                                                |

La captura de contenido del sistema no recibió nada en el emulador: con el veredicto delante, `dumpsys content_capture` muestra el servicio del sistema conectado (Android System Intelligence) y «no sessions». Esa comprobación no aísla el motivo: ese servicio solo atiende a una lista de 17 paquetes en la que la aplicación no está, y eso basta para que no haya sesión. Que una ventana con `FLAG_SECURE` quede además fuera de la captura de contenido, y que el asistente no reciba la jerarquía de una ventana segura, es comportamiento descrito de la plataforma que aquí no se ha ejecutado: haría falta un servicio de captura y un asistente de prueba que sí atendieran a la aplicación.

### Una pantalla que se cierra tarde no vacía el núcleo de su sucesora

La sesión del núcleo es una por proceso, pero cada actividad nueva tiene su `Presenter` y cada uno numeraba sus peticiones por separado. Android puede destruir una actividad cerrada después de que su sucesora ya esté delante (hasta varios segundos después): el `onDestroy` atrasado volvía al inicio y vaciaba un núcleo que ya guardaba el recibo de la otra, cuyo cotejo respondía entonces que no había recibo. El contador de peticiones pasa a ser de la sesión (`VerifyApplication` lo entrega a cada `Presenter`): la petición de una pantalla deja sin vigencia las de la otra, y `Presenter.close()` solo vuelve al inicio y vacía el núcleo si su petición sigue siendo la última.

### Formateador de Java en el control: no se añade

La auditoría lo anotó como opcional. Se probó `google-java-format` con su archivo `all-deps` (un solo artefacto que verificar en `gradle/verification-metadata.xml`) desde una tarea `JavaExec`:

- Las versiones 1.35.0 a 2.0.0 (la última estable, consultada en Maven Central el 2026-12-24) están compiladas para Java 21 y no arrancan con el JDK 17 que fija `gradle.properties`. La 1.34.1 arranca y falla con `NoClassDefFoundError: JCTree$JCAnyPattern`, una clase del compilador de Java 21. La 1.28.0 funciona con Java 17, pero fijarla contradice la regla de usar la última versión estable.
- Ejecutar la 2.0.0 exige un segundo JDK (21 o posterior) como cadena de herramientas de Gradle, que hoy no declaran ni `gradle.properties`, ni `scripts/android.sh`, ni el flujo de GitHub.
- El complemento Spotless añade decenas de artefactos a la verificación de huellas y necesita el mismo JDK.

Con la 2.0.0 en modo AOSP, el código actual cambiaría en 714 líneas (379 sin tocar los comentarios Javadoc): casi todo es el ajuste de los comentarios a 100 columnas. Cuando el proyecto pase a Java 21 bastan el artefacto `all-deps`, su huella y una tarea de la que dependan las pruebas. Mientras tanto, `-Xlint:all -Werror` y Android Lint con los avisos como errores siguen siendo el control del código Java.

### Pruebas de la revisión

- JVM, `testDebugUnitTest`: 224 pruebas (4 nuevas en `PresenterTest`: cierre de la pantalla, pantalla ya sustituida, archivo y cotejo de una pantalla sustituida).
- Dispositivo, `connectedDebugAndroidTest`, en un emulador propio de Android 15 (API 35, ARM64): 66 pruebas, 65 ejecutadas y 1 omitida por versión. `ForgottenVerdictTest` (8 nuevas) recorre todas las vistas de la ventana, también las ocultas, y busca el recibo, el alias, el mensaje y la referencia escrita tras «Comprobar otra entrega», tras «atrás», tras girar y volver al inicio, al empezar a leer códigos, con otro documento todavía comprobándose y al pintar un rechazo sobre una entrega comprobada; comprueba que el estado guardado no los lleva y que ninguna vista obtiene un gestor de autorrelleno.
- Cada corrección se comprobó al revés: con el código anterior fallan 6 de las 7 primeras pruebas de `ForgottenVerdictTest` («Una vista conserva…»; la del estado guardado ya pasaba); sin la respuesta `null` de `getSystemService` falla la del autorrelleno (48 vistas con gestor); con `close()` vaciando siempre falla `closingAScreenAlreadyReplacedLeavesTheCoreToItsSuccessor`.
- A mano, en el mismo emulador y con `examples/interop/01-inicial.slines`: veredicto, referencia escrita y cotejada, otra aplicación delante y vuelta (el veredicto sigue), «atrás». Volcado del montón de Java con recolección previa (`am dumpheap -g`): con el veredicto delante aparecen el mensaje, la referencia del recibo y la escrita; en el inicio, con la actividad viva, ninguna de las tres aparece en ninguna codificación (antes de corregir el autorrelleno seguían el mensaje y la referencia del recibo, retenidos por la estructura entregada). `dumpsys autofill` no registra ninguna petición nueva de la aplicación.
- `sh scripts/android.sh --lint`, sin supresiones.
- Sin ejecutar o sin resultado útil: en un emulador de Android 13 (API 33) pasan 61 de 66 y se omite 1; fallan cuatro pruebas de `ScanScreenTest` porque no llegan imágenes de la cámara, igual que con el código anterior a esta revisión en ese mismo emulador. No se ha mirado la memoria nativa (núcleo Rust, cachés de texto de la plataforma), ni un teléfono real, ni otro servicio de autorrelleno que el del emulador, ni Android 10 a 12, 14, 16 y 17.

## Revisión del 2026-12-24: sexta auditoría

La auditoría de `planning/AUDITORIA-6-JS.md` puso a la aplicación un 9,5 con un hallazgo que bloquea (3), uno menor (4) y uno opcional (11), todos razonados sin ejecutar. Esta revisión los reproduce en un emulador, los corrige y resuelve lo que quedó sin resultado en la anterior: las pruebas de la pantalla de lectura en Android 13. Lo que sigue sustituye a lo que arriba se contradiga.

### Un permiso de cámara interrumpido no es un permiso denegado (3)

Cuando la petición de permiso se retira sin que la persona conteste, Android entrega a la actividad una respuesta sin resultados. `MainActivity` la trataba como una denegación: volvía al inicio con el aviso «No hay permiso para usar la cámara» y, al volver al inicio, dejaba sin vigencia la petición en curso.

Orden real de las llamadas, registrado en un emulador de Android 15 con la aplicación recién instalada (sin permiso), la petición de permiso delante y un «Abrir con» de `01-inicial.slines` enviado en ese momento (la actividad es `singleTask`, así que el sistema retira el diálogo):

1. `onNewIntent` con el `ACTION_VIEW`: empieza la comprobación del archivo.
2. `onRequestPermissionsResult` con cero resultados.
3. `onResume`.

Con el código anterior el paso 2 invalidaba la comprobación del paso 1: la pantalla quedaba en el inicio con el aviso de permiso denegado y el archivo recién abierto no llegaba a dar veredicto. La segunda consecuencia que la auditoría daba por razonada es, por tanto, la que ocurre. Lo mismo pasa sin «Abrir con» si se pide el permiso dos veces seguidas: la plataforma responde a la segunda petición con cero resultados mientras la primera sigue delante (en el emulador, `Activity: Can request only one set of permissions at a time`).

Ahora una respuesta sin resultados no cambia nada: nadie ha contestado. La pantalla sigue como esté, también si ya comprueba el archivo que interrumpió la petición. Una denegación de verdad llega con su resultado y sigue dando el aviso.

### El «Abrir con» que el sistema repite desde la lista de recientes (4)

Si la aplicación se abrió con «Abrir con» y la persona la cierra con «atrás», la tarea sigue en la lista de recientes con ese `ACTION_VIEW` como origen. Al elegirla, el sistema crea la actividad otra vez con el mismo documento y la marca `FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY` (en el emulador, `flags=0x10100000` y sin estado guardado). Con el código anterior reaparecía el veredicto que la persona había cerrado (el proveedor de pruebas sigue dejando leer el documento); con un proveedor que retira el permiso habría aparecido «No se pudo abrir ese archivo» sin que nadie hubiera pedido abrir nada.

`MainActivity` no abre un `ACTION_VIEW` que lleva esa marca: ya se atendió. La aplicación empieza en el inicio, sin aviso. Volver a una aplicación que no se cerró no pasa por aquí: no hay actividad nueva ni documento repetido, y el veredicto sigue en memoria como describe la revisión anterior.

### «Abrir con» por nombre y por tipo (11)

El filtro era un único `pathPattern=".*\\.slines"`. En ese lenguaje de patrones cada `.*` llega solo hasta la primera aparición del carácter siguiente, así que el patrón solo casaba rutas con un único punto: ni `mi.entrega.slines` ni una carpeta `com.example.app`. Tampoco hay ruta que casar cuando el proveedor entrega el documento con un número (`/document/1234`, el adjunto de una mensajería).

Ahora hay tres filtros, todos de documentos entregados por otra aplicación (`content:`):

| Filtro                                   | Casa                                                                                   |
| ---------------------------------------- | -------------------------------------------------------------------------------------- |
| Nombre, con cualquier tipo               | Rutas acabadas en `.slines` con uno a ocho puntos en total, carpetas incluidas          |
| Nombre, sin tipo                         | Las mismas rutas cuando el proveedor no declara tipo (un filtro con tipo no las casa)   |
| Tipo `application/octet-stream`, sin ruta | Cualquier documento de tipo desconocido, que es como llega un `.slines` sin nombre      |

| Alternativa                                   | Por qué no                                                                                                    |
| --------------------------------------------- | ------------------------------------------------------------------------------------------------------------- |
| `android:pathSuffix=".slines"`                | Solo existe desde Android 12; en Android 10 y 11 se ignora y Lint lo marca con la API mínima 29               |
| Un tipo propio (`application/vnd.…`)          | Ningún proveedor lo asigna: el tipo sale de la extensión, y Android no conoce `.slines`                        |
| Aceptar `*/*` sin ruta                        | La aplicación se ofrecería para cualquier archivo del teléfono                                                 |

Consecuencia: la aplicación aparece en «Abrir con» para cualquier archivo de tipo desconocido, no solo para entregas. Lo que no es una entrega da «Entrega no válida» con su código y nada más. Una ruta con más de ocho puntos y un tipo que no sea el desconocido sigue sin ofrecerse; queda «Abrir un archivo».

### Solo se lee lo que otra aplicación entrega

Hallado en el repaso. La actividad está exportada y un `Intent` explícito no pasa por los filtros: otra aplicación podía nombrarle una ruta `file:` o un recurso, que `ContentResolver.openInputStream` abre con los permisos de SealedLines Verify, no con los de quien la nombra. La aplicación no guarda nada y solo enseña lo que verifica como entrega, así que no había dato que sacar, pero leer rutas elegidas por otro no es una función de la aplicación. `MainActivity.open` solo lee direcciones `content:`; cualquier otra es «No se pudo abrir ese archivo». La prueba deja una entrega válida en la caché de la propia aplicación y se la nombra por su ruta: antes daba «Entrega comprobada».

### Las pruebas de lectura en Android 13 fallaban por la cámara del emulador

La revisión anterior dejó sin resultado útil cuatro pruebas de `ScanScreenTest` en un emulador de Android 13 («no llegan imágenes de la cámara»). No es un defecto de la aplicación en Android 13:

- Con la cámara trasera `-camera-back emulated`, la misma APK pasa en la imagen de Android 13 (`system-images;android-33;google_apis;arm64-v8a`) todas las pruebas, las seis de `ScanScreenTest` incluidas.
- Con `-camera-back virtualscene` en esa misma imagen fallan cinco de las seis. El servicio de cámara del sistema descarta todos los búferes antes de que lleguen a ninguna aplicación: `logcat` repite `Camera3-Stream: returnBuffer: Stream 0: timestamp -15969146 is not increasing. Prev timestamp -15969146` para los dos destinos de la sesión (más de 5.000 líneas en una ejecución). La escena virtual de esa imagen entrega siempre la misma marca de tiempo, negativa.
- Una lectura directa con `camera2`, sin ninguna clase de la aplicación (`CameraProbe`, en las pruebas), tampoco recibe de esa cámara las tres imágenes que espera en 20 segundos, y sí las recibe con la cámara `emulated`.
- La escena virtual no falla en todas las imágenes: en la de Android 15, con `-camera-back virtualscene`, `ScanScreenTest` pasa entero (sonda incluida) y `logcat` no tiene ninguna de esas líneas.

`ScanScreenTest` hace ahora esa lectura directa antes de sus pruebas, una vez por ejecución. Si la cámara del dispositivo no entrega imágenes a nadie, las seis fallan con un mensaje que lo dice y que nombra la escena virtual de Android 13; no se omiten ni se dan por buenas. Si la lectura directa recibe imágenes y la aplicación no, el fallo sigue siendo «no llegan imágenes de la cámara» y solo puede ser suyo. La sonda usa un único destino y la aplicación dos (vista previa y análisis): una cámara que fallara solo con dos destinos se seguiría viendo como fallo de la aplicación.

### Captura de contenido: lo que se comprobó y lo que no

La revisión anterior decía que con `FLAG_SECURE` la plataforma no abre sesión de captura de contenido. Se repitió con el veredicto delante y la frase de arriba queda corregida: no hay sesión, pero el emulador no permite saber si es por `FLAG_SECURE` o porque el servicio no atiende a la aplicación.

### Otros cambios del repaso

- El mensaje de una espera agotada en las pruebas en dispositivo («… no llegó a …; hay «…»») se escribía antes de esperar y enseñaba el texto del principio, no el que había al fallar. Ahora se escribe al agotarse el plazo.
- En la lista de recientes la tarjeta de la aplicación sale en blanco con el veredicto abierto: comprobado en el emulador de Android 15 con una captura de esa lista.

### Pruebas de la revisión

- JVM, `testDebugUnitTest`: 224 pruebas, sin cambios.
- Dispositivo, `sh scripts/android.sh --device` con `ANDROID_SERIAL`, en dos emuladores propios sin ventana y con `-camera-back emulated`: Android 15 (API 35, ARM64) y Android 13 (API 33, ARM64). En cada uno, 79 pruebas, 78 ejecutadas y 1 omitida por versión, sin fallos. Son 13 más que en la revisión anterior:
  - `MainActivityTest` (6): la respuesta de permiso sin resultados en el inicio, con un archivo comprobándose (el núcleo retenido hasta después) y con un veredicto delante; el «Abrir con» repetido desde recientes con un documento legible y con uno que el proveedor ya no tiene; y la ruta `file:` de una entrega válida guardada en la caché de la aplicación.
  - `OpenWithTest` (7): pregunta al gestor de paquetes del dispositivo (`cmd package resolve-activity`, categoría `DEFAULT`, limitado a la aplicación) por rutas con uno a ocho puntos, con tipo y sin él, por una con nueve (que solo se ofrece por el tipo desconocido), por documentos sin nombre de tipo desconocido, y por lo que no debe ofrecerse: otros tipos, otros nombres, `file:` y `https:`.
- Cada corrección se comprobó al revés en el emulador de Android 15, con las pruebas nuevas y el código anterior: fallan las 3 del permiso (el aviso de permiso denegado en lugar de «Comprobando»), las 2 de recientes, 3 de `OpenWithTest` (varios puntos, sin tipo y sin nombre) y la de la ruta `file:`.
- A mano, en el emulador de Android 15, con la APK y el proveedor de documentos de las pruebas instalados por `adb`, antes y después de corregir:
  - Permiso: aplicación recién instalada, «Leer códigos con la cámara», diálogo de permiso delante y `am start -a android.intent.action.VIEW` con `01-inicial.slines`. Antes: inicio con el aviso de permiso denegado. Después: «Entrega comprobada» con la referencia de `esperado.json`. El orden de llamadas es el de arriba en los dos casos.
  - Recientes: «Abrir con», «atrás» dos veces, lista de recientes y toque en la tarjeta. Antes: el veredicto otra vez. Después: inicio sin aviso.
  - Dos peticiones de permiso seguidas, desde una prueba temporal que no se conserva: la plataforma avisa de la segunda y el inicio sigue sin aviso.
- Cámara: `ScanScreenTest` en la imagen de Android 13 con `-camera-back virtualscene`, antes de añadir la sonda (5 fallos de 6) y después (6 de 6 con el mensaje de la cámara del dispositivo).
- `sh scripts/android.sh --lint`, sin supresiones.
- Sin ejecutar: un teléfono real y su cámara; Android 10 a 12, 14, 16 y 17 (no hay imagen instalada en este equipo; los filtros de «Abrir con» y la marca de recientes se han probado en 13 y 15); el orden de las llamadas del permiso interrumpido en Android 13 (allí solo las pruebas); un proveedor real que retire el permiso del documento al cerrarse la pantalla (se prueba con uno que dice no tener el documento); aplicaciones reales de mensajería o de archivos como origen de «Abrir con».
