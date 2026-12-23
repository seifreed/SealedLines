# 0023 · SealedLines Verify para Android: núcleo Rust por JNI y pantalla nativa mínima

2026-12-23. SealedLines gana presencia en móvil con una aplicación Android que **solo verifica**: abre una entrega inicial desde un archivo `.slines` o la lee de los códigos animados de otra pantalla y muestra el veredicto del mismo verificador que usa el escritorio. No crea expedientes, no guarda nada y no declara el permiso `INTERNET`. No cambia el formato de intercambio, el de trama ni el contrato IPC del escritorio.

## Motivo

Quien recibe una entrega suele tener a mano un teléfono, no un equipo con la aplicación instalada. El formato de trama de la [decisión 0013](0013-intercambio-por-codigos.md) ya permite pasar una entrega de una pantalla a una cámara. Faltaba un lector móvil que no reimplementara la criptografía.

## Alternativas

| Vía                                                                           | Núcleo                       | Piezas nuevas                                                                                                                                                                                                                                   | Resultado                                                                                                                                           |
| ----------------------------------------------------------------------------- | ---------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------- |
| **a) Objetivo Android de Tauri 2** en un paquete aparte                       | El mismo Rust                | Proyecto Android generado por Tauri, `tauri`, `wry` y sus complementos para Android, una segunda interfaz web con su compilación npm, vista web del sistema, permisos de cámara de la vista web y un complemento de diálogo para abrir archivos | Descartada: más dependencias y más superficie (vista web) para tres pantallas, y la cámara dentro de la vista web de Android depende del fabricante |
| **b) Biblioteca Rust por JNI y pantalla nativa con las API de la plataforma** | El mismo Rust                | Un crate `cdylib` con `jni`, un proyecto Gradle con tres clases Java y ninguna dependencia de terceros en la aplicación                                                                                                                         | **Elegida**                                                                                                                                         |
| c) UniFFI o un generador de enlaces                                           | El mismo Rust                | Generador, tiempo de ejecución y Kotlin                                                                                                                                                                                                         | Descartada: cinco funciones no justifican un generador                                                                                              |
| d) Página web autocontenida abierta en el navegador del teléfono              | Otro (`verify/`, TypeScript) | Ninguna en Android                                                                                                                                                                                                                              | Es otro entregable (el verificador sin instalación); no reutiliza el núcleo Rust ni lee códigos con la misma función                                |
| e) Reescribir el verificador en Kotlin                                        | Otro                         | Bibliotecas JOSE y SD-JWT de la JVM                                                                                                                                                                                                             | Descartada: tercera implementación del formato                                                                                                      |

## Decisión

1. **Crate `sealedlines-mobile`** (`crates/mobile`), miembro del área de trabajo. Depende solo de `sealedlines-protocol` (regla añadida a `scripts/architecture.sh`): no enlaza el almacén, SQLCipher ni OpenSSL, así que la compilación cruzada es Rust puro. Tiene dos archivos:
   - `session.rs`, con `#![forbid(unsafe_code)]`: la sesión en memoria. Abre un archivo con `Envelope::read`, `verify_initial` y `ViewerCase::open`; lee imágenes con `codes::read_image` y `codes::Assembler`; coteja la referencia con `ViewerCase::compare_receipt`. Devuelve proyecciones (`Report`, `Scan`, `Compared`) que se serializan como JSON. Las pruebas de este módulo se ejecutan en el escritorio con el resto del área de trabajo.
   - `lib.rs`: seis funciones nativas con `jni` 0.22.5, la última versión estable del registro. Lo único `unsafe` son los atributos `#[unsafe(export_name = …)]` que publican cada función con el nombre que busca la máquina virtual; no hay ningún bloque `unsafe`. `jni` envuelve cada llamada y convierte un fallo en una excepción de Java, sin cruzar la frontera.
2. **Aplicación `org.sealedlines.verify`** (`mobile/android`), en Java y solo con las API de Android: `Activity`, selector de documentos del sistema, `camera2` e `ImageReader`. Sin AndroidX, sin Kotlin, sin vista web. La pantalla presenta el JSON del núcleo y no decide nada: los textos de rechazo y sus códigos son los del dominio.
3. **Qué comprueba.** Una entrega inicial, v1 o v2. Una ampliación suelta se identifica y se explica que solo puede comprobarse en el expediente de escritorio que la pidió (la regla del visor exige la petición pendiente); una petición se identifica como tal. Es el mismo alcance que el visor ante un archivo sin expediente.
4. **Cámara.** La imagen pasa al núcleo como luminancia (plano Y), en el mayor tamaño que no supere `codes::MAX_PIXELS`. El núcleo busca los códigos, recompone el envío y, al completarse, verifica los bytes sin devolverlos a Java. La cámara se abre al entrar en la pantalla de lectura y se cierra al salir de ella, al cancelar, al terminar y al pasar la aplicación a segundo plano.
5. **Privacidad.** El manifiesto solo pide `CAMERA`; `scripts/android.sh` falla si la APK declara cualquier otro permiso. Sin copia de seguridad ni traspaso entre dispositivos. La ventana lleva `FLAG_SECURE`: el contenido no aparece en capturas ni en la vista de aplicaciones recientes. El veredicto vive en la memoria del proceso para sobrevivir a un giro de pantalla; no se escribe en el estado guardado de la actividad ni en disco. El campo de cotejo no aprende del teclado ni se guarda. El crate no instala ningún suscriptor de `tracing`: no hay registro.
6. **Compilación.** `sh scripts/android.sh` compila el núcleo para `arm64-v8a`, `armeabi-v7a` y `x86_64` con el enlazador del NDK (sin `cargo-ndk`), monta la APK de depuración con el envoltorio de Gradle y comprueba los permisos. Queda fuera de `scripts/check.sh`, que sigue funcionando sin SDK de Android: allí el crate se compila para el equipo y pasa Clippy y sus pruebas. Toda la salida va a `target/android`.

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

`eol-cli` no cataloga el NDK ni el complemento de Android: se usa el listado de `sdkmanager` y el repositorio Maven de Google.

## Consecuencias y límites

- `Cargo.lock` añade `jni` 0.22.5, `jni-macros`, `simd_cesu8`, `simdutf8`, `android_system_properties` y `windows-link`. Solo los enlaza `sealedlines-mobile`; el ejecutable de escritorio no cambia.
- `minSdk` 29: `SessionConfiguration` de `camera2` y el tema claro/oscuro del sistema existen sin bibliotecas de compatibilidad desde Android 10.
- «Atrás» sale de la aplicación desde cualquier pantalla. Interceptarlo en todas las versiones admitidas requiere AndroidX; se navega con los botones «Cancelar la lectura» y «Comprobar otra entrega».
- El filtro «Abrir con» solo actúa cuando el proveedor del archivo expone un nombre acabado en `.slines`; en otro caso se usa «Abrir un archivo».
- La APK de depuración va firmada con la clave de depuración local de Android, distinta en cada equipo: dos compilaciones no son idénticas byte a byte. No hay variante de distribución ni certificado; no se publica en ninguna tienda.
- Sin verificación de huellas de las dependencias de compilación de Gradle (`verification-metadata.xml`): los artefactos del complemento difieren por sistema y habría que generar el archivo en cada uno. Pendiente.
- La aplicación está solo en castellano.
- El lector `rqrr` no leyó en el emulador un código visto muy en oblicuo y sí de frente. No se ha probado con la cámara de un teléfono real ni con una pantalla real.

## Pruebas

- `cargo test -p sealedlines-mobile`: 20 pruebas sobre `examples/interop/` y `examples/interop-v2/`: veredicto y referencia de la entrega inicial, cubo v2, copia alterada (`PROTO_SIGNATURE`), bytes ilegibles, exceso de tamaño, ampliación y petición sueltas, contrato JSON con la interfaz, lectura por códigos con el mismo veredicto que por archivo, progreso, imagen sin códigos, imagen mal formada, dimensiones negativas, código de otro envío sin perder el progreso, envío alterado, y cotejo que coincide, difiere o no tiene recibo.
- `sh scripts/android.sh --lint` en macOS ARM64: tres bibliotecas, APK de depuración, Android Lint con los avisos como errores y permisos de la APK (solo `android.permission.CAMERA`). `zipalign -c -P 16` confirma la alineación a 16 KiB.
- Emulador Android 15 (API 35, ARM64), con la APK instalada por `adb`:
  - `examples/interop/01-inicial.slines` elegido en el selector del sistema: «Entrega comprobada», referencia `456Dnf6b…k1bQ` igual a `esperado.json`, posición 3 revelada y posiciones 1 y 2 privadas.
  - Cotejo con otra referencia: «Los identificadores no coinciden». Con la correcta: «Coincide con la referencia de este recibo». El veredicto se conserva al girar la pantalla.
  - Copia con un carácter de la firma cambiado: «Entrega no válida», `PROTO_SIGNATURE`.
  - Cámara de la escena virtual del emulador: los ocho códigos de la misma entrega, mostrados de uno en uno, desordenados y con uno repetido, llevan el progreso de 1 a 7 de 8 y terminan en «Entrega comprobada» con la misma referencia. El código único de `02-pedir-contexto.slines` termina en «No es una entrega inicial».
  - El registro del sistema no contiene la referencia ni el texto revelado.
- Sin ejecutar: un teléfono real, Android 10 a 14 y 16 o posterior, dispositivos con páginas de 16 KiB, las ABI `armeabi-v7a` y `x86_64` (solo compiladas), TalkBack y el trabajo `android` de la integración continua.
