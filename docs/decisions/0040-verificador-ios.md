# 0040 · SealedLines Verify para iOS: el mismo núcleo, pantalla nativa y siete idiomas derivados de Android

2026-12-24. SealedLines Verify llega al iPhone con el mismo alcance que en Android ([decisión 0023](0023-verificador-android.md)): **solo verifica**. Abre una entrega inicial desde un archivo `.slines` o la lee de los códigos de otra pantalla, enseña el veredicto del verificador de escritorio y permite cotejar la referencia dictada. No firma, no guarda ninguna entrega y no usa la red. No cambia el formato de intercambio, el de trama ni el contrato IPC del escritorio.

El proyecto no tiene certificados de Apple. Todo se compila y se prueba **sin firmar, en un simulador**, y queda preparado para que quien lo quiera en su iPhone ponga su equipo de desarrollo en Xcode. No se publica nada.

La frontera con el núcleo (la ABI de C, el `xcframework` y sus pruebas) es de la decisión 0039. Esta recoge la aplicación, los idiomas, la integración continua y lo que queda sin verificar.

## Motivo

Quien recibe una entrega suele tener un teléfono a mano, y una parte de esos teléfonos son iPhone. Android ya tenía verificador; sin el de iOS, esa persona dependía de un equipo con la aplicación de escritorio o de la página del verificador ([decisión 0022](0022-verificador-en-una-pagina.md)), que no lee códigos con la cámara.

## Alternativas

| Vía                                                                       | Núcleo                       | Resultado                                                                                                                                                                                                                                                                                                        |
| ------------------------------------------------------------------------- | ---------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| a) Objetivo iOS de Tauri 2                                                | El mismo Rust                | Descartada por lo mismo que en Android: `tauri`, `wry`, una segunda interfaz web con su compilación npm y la vista web del sistema para tres pantallas. La cámara dentro de la vista web pide además su propio permiso y no entrega la luminancia que el núcleo espera                                           |
| b) Envoltorio web: la página de `verify/` dentro de una `WKWebView`       | Otro (`verify/`, TypeScript) | Descartada: no reutiliza el núcleo Rust, no lee códigos con su misma función y mete un motor web entre el archivo y el veredicto. La página ya existe como entregable aparte, para quien no instala nada                                                                                                         |
| **c) Núcleo Rust por una ABI de C y pantalla nativa con el SDK de Apple** | El mismo Rust                | **Elegida.** Un `xcframework` con una biblioteca estática y una cabecera de siete funciones, y una aplicación en Swift sin paquetes de terceros (ni CocoaPods ni Swift Package Manager)                                                                                                                          |
| d) Leer los códigos con Vision (`VNDetectBarcodesRequest`) o AVFoundation | El mismo Rust para verificar | Descartada: sería un segundo lector de códigos, distinto del que usan el escritorio y Android y del que cubren las pruebas del núcleo. La imagen pasa al núcleo como luminancia y es él quien busca los códigos, recompone el envío y verifica los bytes sin devolverlos; la aplicación no ve nunca el contenido |
| e) UniFFI o un generador de enlaces                                       | El mismo Rust                | Descartada, como en Android: siete funciones no justifican un generador y su tiempo de ejecución                                                                                                                                                                                                                 |
| f) Reescribir el verificador en Swift                                     | Otro                         | Descartada: sería una implementación más del formato                                                                                                                                                                                                                                                             |

## Decisión

1. **El núcleo decide.** La aplicación llama a `sealedlines_open_file`, `sealedlines_scan_frame` y `sealedlines_compare` y pinta el JSON que devuelven, el mismo que recibe Android por JNI. Los rechazos y avisos viajan como códigos; su texto sale de los catálogos de la aplicación.
2. **Proyecto `mobile/ios/SealedLinesVerify.xcodeproj`**, esquema `SealedLinesVerify`, identificador `org.sealedlines.verify`, sin equipo de firma. Enlaza `target/ios/SealedLinesCore.xcframework`, que crea `sh scripts/ios.sh`. Las carpetas están sincronizadas con el sistema de archivos: un archivo nuevo entra sin tocar el `.pbxproj`.
3. **Privacidad, como en Android.** Único permiso, la cámara. Sin red: ni excepciones de transporte ni esquemas de URL. No se guarda ninguna entrega, ningún veredicto ni la referencia escrita, y el sistema no recibe con qué restaurar la pantalla. Los únicos logs nativos son códigos fijos de fallos, vía `Platform/Diagnostics.swift`; no incluyen contenido, rutas, IDs ni texto de errores. iOS puede conservar esos códigos según su política de logs del sistema, sin archivo ni retención propios de la app. El contenido se tapa cuando la aplicación no está delante, en el selector de aplicaciones y mientras la pantalla se graba o se duplica. iOS no permite impedir la captura que hace la propia persona con el resultado a la vista; Android sí (`FLAG_SECURE`), y es una diferencia entre las dos.
4. **Los textos son los de Android, derivados y comprobados.** `scripts/ios-strings.mjs --write` lee los siete `strings.xml` de `mobile/android` y escribe `Localizable.xcstrings` e `InfoPlist.xcstrings` en `mobile/ios/SealedLinesVerify/Resources/Localization/`. Sin `--write` compara, y `scripts/functional.sh` lo ejecuta en cada control: falla si falta o sobra una clave, si a un plural le falta una forma, si cambia un marcador o un texto, o si Android publica un idioma que iOS no lleva. Nadie traduce dos veces y un cambio en Android obliga a llevarlo a iOS.
5. **Integración continua sin artefacto.** `.github/workflows/ios.yml` ejecuta `sh scripts/ios.sh` en la imagen `xcode-27` con Xcode 27.3 elegido de forma explícita, y guarda los informes de las pruebas. Lo llama `check.yml`, así que es bloqueante también para la release. No sube ninguna aplicación y `release.yml` no adjunta nada de iOS: sin certificados no existe un IPA instalable, y una compilación para el simulador no sirve en ningún teléfono.

## Capas de la aplicación y su medida

La aplicación es un solo módulo de Swift, así que el compilador no impide que una carpeta use a otra. Las capas son carpetas de `mobile/ios/SealedLinesVerify/` y las hace cumplir una medida (novena auditoría, hallazgos B1, B2 y M11).

| Capa           | Qué contiene                                                                                                                                                                                                                                                                                                 | Puede nombrar            | Puede importar                                                                           |
| -------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------ | ---------------------------------------------------------------------------------------- |
| `Domain`       | Lo que dice el núcleo, ya leído: `Fields`, `Report`, `ScanEvent`, `Comparison`, `Segment`, `Shown` y los códigos de la frontera (`BoundaryCode`)                                                                                                                                                             | —                        | `Foundation`                                                                             |
| `Presentation` | El estado (`ViewState`), sus transiciones (`Presenter`, `Shell`), los textos (`TextKey`, `Texts`, `Catalog`, `Verdict`), las decisiones puras (`CameraGate`, `PrivacyCover`, `Delivery`) y los puertos: `Engine`, `Source`, `Documents`, `Camera`, `CameraAccess`, `Catalogs`, `LanguageMemory`, `Clipboard` | `Domain`                 | `Foundation`, `Observation`, `os`                                                        |
| `Platform`     | Los adaptadores del dispositivo: `CoreEngine`, `DeviceCamera`, `FileSource` y `Copies`, `BundleCatalogs`, `StoredLanguage`, `LocalClipboard`, `SystemDiagnostics`                                                                                                                                                                 | `Domain`, `Presentation` | `Foundation`, `UIKit`, `AVFoundation`, `UniformTypeIdentifiers`, `SealedLinesCore`, `os` |
| `UI`           | Las vistas de SwiftUI y sus piezas de UIKit                                                                                                                                                                                                                                                                  | `Domain`, `Presentation` | `Foundation`, `SwiftUI`, `UIKit`, `UniformTypeIdentifiers`                               |
| `App`          | La raíz de composición: `AppDelegate`, `SceneDelegate`, `AppServices`                                                                                                                                                                                                                                        | todas                    | `Foundation`, `SwiftUI`, `UIKit`                                                         |

- **Adaptadores y vistas no se conocen.** La imagen de la cámara es lo único que una vista necesita de un adaptador: el puerto `Camera` no la lleva (no importa UIKit), `DeviceCamera` sabe hacerla y la vista la recibe por una función que le da la raíz de composición (`CameraPreviews`). Esa función es el único sitio con una conversión de `Camera` a `DeviceCamera`, y está en `App`.
- **`Shell` no toca el sistema.** Recibe los documentos, los textos y la memoria del idioma por puertos; antes construía `FileSource` y leía `UserDefaults` y `Bundle` directamente.
- **La medida** está en `scripts/architecture/layers.mjs` y entra en `npm run architecture -- --enforce`, que ejecuta `scripts/functional.sh`. Lee las fuentes como texto (`scripts/architecture/swift.mjs` quita comentarios y literales, conservando el código de las interpolaciones): no necesita Xcode y corre en los seis ejecutores. Son siete filas del informe (la séptima, de la duodécima auditoría, abajo):
  - una fuente fuera de la carpeta de una capa;
  - una capa sin ninguna fuente (la medida no puede quedarse sin nada que medir);
  - un `import` que no está en la lista de su capa;
  - un tipo, alias, función o variable global que solo declaran capas de las que la fuente no puede depender, o un miembro que una de esas capas añade por extensión;
  - un tipo declarado con el mismo nombre en dos capas, que escondería a cuál se nombra;
  - una API del sistema que no es de la capa que la usa (décima auditoría, abajo);
  - un nombre del sistema que no está en la lista de lo que su capa puede nombrar (duodécima auditoría, abajo).
- No vigila nombres escritos a mano, que es lo que la [decisión 0031](0031-medida-por-hechos-estructurales.md) retiró de la medida de Rust: los nombres de cada capa salen de lo que sus fuentes declaran, y renombrar algo no la esquiva. **Límite:** no es un compilador. No ve un tipo exterior que llegue solo por inferencia a través de un miembro declarado dentro de un tipo (no por extensión). Tampoco ve un `init` que una capa exterior añada por extensión a un tipo interior: se usa escribiendo el nombre del tipo, que sí es alcanzable, y solo las etiquetas lo distinguen. Un literal de expresión regular entre barras se reconoce por lo que lleva delante y detrás (abajo), no por la gramática entera. Si la aplicación creciera, el paso siguiente es partirla en módulos de Swift y que lo impida el compilador.
- Ejecutada sobre las fuentes anteriores a este cambio da los ocho cruces del hallazgo B1, los dos `import` fuera de sitio y el nombre repetido (`Status`).

### Décima auditoría: lo que la medida no veía

- **El nombre del módulo delante.** `SealedLinesVerify.CoreEngine()` nombra lo mismo que `CoreEngine()`, pero iba tras un punto y la medida lo tomaba por un miembro. Ahora un nombre tras el nombre del módulo cuenta como nombre suelto, sea un tipo o una función global.
- **Un tipo anidado por extensión.** `extension Report { struct Painted {} }` en una capa exterior se usa como `Report.Painted`, otra vez tras un punto. Los nombres tras un punto se comparan también con los tipos que declara cada capa, no solo con los miembros añadidos por extensión.
- **Las variables locales no son miembros.** Una local llamada igual que un miembro añadido fuera por extensión excusaba el cruce, porque todo `let` o `var` que no fuera global contaba como miembro de un tipo. Ahora solo cuenta lo declarado directamente en el cuerpo de un tipo.
- **Los literales de expresión regular.** Una comilla dentro de `/"/` abría un texto que se tragaba el código siguiente. `#/…/#` se salta siempre. Una barra sola también divide: es un literal si delante no hay un operando (un nombre, un número o un cierre; sí puede haber `return`, `in`, `case` y similares), si detrás no hay un espacio y si la misma línea trae la barra que lo cierra. La aplicación no usa ninguno; el error posible de la regla es tomar por código un literal raro, que es el estado anterior.
- **Las API del sistema, por capa.** Permitir `Foundation` a `Domain` y `Presentation` les permitía también `FileHandle`, `UserDefaults` o `URLSession`, que es la clase de fallo del hallazgo B2 de la novena auditoría (una pieza de la presentación leyendo archivos). La tabla de capas lleva ahora lo que cada una no puede usar:

  | Grupo                 | Nombres                                                                                                                                                                                                                                           | Prohibido en           |
  | --------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------- |
  | Red y sincronización  | `URLSession*`, `NSURLSession*`, `URLRequest`, `NSURLConnection`, `NSUbiquitousKeyValueStore`, `NWConnection`, y las vistas que cargan una dirección: `AsyncImage`, `WKWebView`, `SFSafariViewController`                                          | todas las capas        |
  | Estado guardado       | `AppStorage`, `SceneStorage`, `NSKeyedArchiver`, `NSKeyedUnarchiver`, `SecItem*`, `CFPreferences*`                                                                                                                                                | todas las capas        |
  | Registro y salida     | `print`, `debugPrint`, `dump`, `NSLog`, `NSLogv`, `os_log`, `os_signpost`, `OSLog`, `OSSignposter`; `Logger` solo en `Platform/Diagnostics.swift`, que recibe `DiagnosticEvent` (enum cerrado)                                                                                                                                      | todas las capas; excepción exacta del adaptador |
  | Escribir un archivo   | `write` (`write(to:)`, `write(toFile:)` y lo que escribe `FileHandle`), `OutputStream`, `createFile`, `fopen`, `fwrite`, `fputs`, `puts`, `fileExporter`, `fileMover`, `UIImageWriteToSavedPhotosAlbum`, `UISaveVideoAtPathToSavedPhotosAlbum`    | todas las capas        |
  | Salidas del contenido | `ShareLink`, `Link`, `UIActivityViewController`, `UIDocumentInteractionController`, `openURL`, `OpenURLAction`, `textSelection`, `draggable`, `onDrag`, `UIDragInteraction`, `NSItemProvider`, `copyable`, `cuttable`, `UIPrint*`, `userActivity` | todas las capas        |
  | Actividad del sistema | `NSUserActivity`                                                                                                                                                                                                                                  | todas menos `App`      |
  | Dispositivo           | `FileManager`, `FileHandle`, `NSFileCoordinator`, `InputStream`, `UserDefaults`, `Bundle`, `NotificationCenter`, `ProcessInfo`, `UIPasteboard`, `AVCapture*` y `resourceBytes`                                                                    | todas menos `Platform` |
  | Leer una dirección    | las etiquetas `contentsOf` y `contentsOfFile`, con las que `Data` y `String` leen un archivo o una dirección remota                                                                                                                               | todas las capas        |

  La raíz de composición tampoco toca el dispositivo: une adaptadores, no hace de uno. Estas listas **sí** están escritas a mano, a diferencia del resto de la medida: son nombres del SDK de Apple, que ninguna fuente de la aplicación declara, y no cambian al renombrar nada del proyecto. No son exhaustivas (el SDK no lo permite): cubren lo que la aplicación promete no hacer y lo que ya se coló una vez. Un nombre nuevo se añade a la tabla con su caso en `layers-system.test.mjs`.

  Los grupos de registro, escritura, salidas y actividad son de la undécima auditoría (menor 6), con este criterio por capa:
- **Registro y salida estándar.** `print`, `NSLog`, `os_signpost` y otros registros de texto siguen prohibidos en todas las capas. La única excepción es `Platform/Diagnostics.swift`: recibe exclusivamente el enum `DiagnosticEvent` y registra códigos fijos de fallos con `OSLog`; nunca recibe texto, ruta, ID, contenido ni `Error`. El permiso de cámara denegado no se registra porque es una elección de la persona. El gate niega `Logger` en cualquier otro archivo. El sistema operativo controla la conservación de sus logs; la app no crea archivos ni retiene historial propio. `import os` sigue permitido donde hace falta el cerrojo (`OSAllocatedUnfairLock`).
  - **Escribir un archivo, en ninguna, tampoco en un adaptador.** La aplicación no escribe ninguno; los adaptadores leen y borran. Por eso el adaptador del portapapeles dejó de llamar `write` a poner sus elementos: el nombre queda libre para la medida.
  - **Compartir, enlaces, arrastre, impresión y `textSelection`, en ninguna.** Son las vías por las que un texto revelado saldría sin pasar por `LocalClipboard`. `textSelection` es la regresión más probable: haría copiable un `Text` de SwiftUI por el portapapeles general.
  - **`NSUserActivity`, solo en `App`**, y solo porque el delegado de la escena tiene que contestar al sistema que no hay actividad con la que restaurar (`stateRestorationActivity` devuelve `nil`). Ponerle una actividad a una vista (`userActivity`) está prohibido también ahí.
  - **Leer una dirección por un flujo** (`InputStream`, `resourceBytes`) es tocar el dispositivo: solo un adaptador.

  **Límite:** la medida ve nombres, no tipos. `UIApplication.open(_:)` no se puede prohibir por el nombre, porque `open` es un nombre propio de la aplicación (`Presenter.open`); necesita `UIApplication`, que solo nombran `AppDelegate` y `Voice`. Cuando se escribió esto pasaba lo mismo con `url.lines` por `Report.lines`; desde la decimotercera auditoría ya no (abajo). La medida se verificó por mutación: quitar de la tabla cualquiera de los 36 nombres nuevos o ampliados, o cualquiera de los grupos de una capa, hace fallar `layers-system.test.mjs`.

### Duodécima auditoría: la lista de lo permitido

La duodécima auditoría encontró once formas más de escribir, guardar, registrar o sacar el contenido que la lista de prohibidos no veía: `fileExporter`, `fileMover`, `copyable`, `UIDragInteraction`, `NSItemProvider`, `UIImageWriteToSavedPhotosAlbum`, `SecItemAdd`, `CFPreferencesSetAppValue`, `fputs`, `puts` y `Data(contentsOf:)` con una dirección remota en un adaptador. Es la tercera auditoría seguida que alarga esa lista, y la propia decisión decía que no podía ser exhaustiva. Añadir los once nombres no cambia eso: la siguiente auditoría encontraría el duodécimo.

**La regla se invierte.** Cada capa solo nombra del sistema lo que está en su lista (`scripts/architecture/layers-allowed.mjs`); lo que no está, incumple. Una API nueva del SDK, o una que nadie pensó en prohibir, queda vetada hasta que alguien la añada, y añadirla es un cambio de una línea que quien revisa ve. Es una fila nueva del informe, «nombres del sistema que no están en la lista de su capa».

Qué es «del sistema»: lo que no declara ninguna fuente de la aplicación (en cualquier capa; el cruce entre capas es otra fila), ni es un parámetro genérico de la fuente, ni un módulo que importa. Se miran tres clases de nombres:

| Clase   | Qué es                                                                                                                   | Ejemplos que ahora incumplen sin estar en ninguna lista de prohibidos                           |
| ------- | ------------------------------------------------------------------------------------------------------------------------ | ----------------------------------------------------------------------------------------------- |
| Tipo    | Todo lo que empieza por mayúscula, vaya o no tras un punto: tipos, protocolos, envoltorios de propiedad y funciones de C | `CLLocationManager`, `PHPhotoLibrary`, `HTTPCookieStorage`, `SecItemCopyMatching`, `@Published` |
| Función | Lo que se llama sin nada delante y la fuente no ha declarado ni recibido como parámetro                                  | `syslog`, `vprintf`, `system`                                                                   |
| Miembro | Lo que va tras un punto: propiedades, métodos, casos y modificadores de una vista                                        | `.onOpenURL`, `.exportsItemProviders`, `.pasteDestination`, `.base64EncodedString`, `url.lines` |

La decimotercera auditoría señaló que el último ejemplo era falso con las fuentes de verdad: `Report.lines` hacía de `lines` un nombre de la aplicación, y leer una dirección línea a línea pasaba la medida en cualquier capa. Las posiciones de un informe se llaman ahora `Report.positions`, ninguna fuente declara `lines`, y una prueba lo afirma sobre las fuentes reales, no sobre la aplicación sintética (`layers-allowed.test.mjs`, «con las fuentes de verdad…»). Otra prueba vigila que cada lista vaya en orden alfabético y sin repetir.

Hay una lista común a todas las capas con los tipos y los miembros del lenguaje y de su biblioteca estándar que no tocan nada fuera de la memoria (`String`, `Set`, `map`, `filter`…), y una por capa con lo demás. Hoy son, además de lo común: 6 tipos y 3 miembros en `Domain`; 6 y 3 en `Presentation`; 51 tipos, 3 funciones y 90 miembros en `Platform`; 55, 5 y 110 en `UI`; 18 y 14 en `App`.

Decisiones:

- **Se invierten las tres clases en las cinco capas**, no solo los tipos. La vía más probable de una fuga es un modificador de SwiftUI (`.fileExporter` es una línea), y eso es un miembro. Invertir los miembros solo en las capas que importan SwiftUI habría dejado `data.write(to:)` y los que vengan a la lista de prohibidos. El coste es que usar un miembro nuevo del sistema (`.sorted`, `.padding`) pide añadirlo a la lista: es el precio de vetar por omisión, y es un cambio de una palabra.
- **La lista de prohibidos se conserva** (`layers-forbidden.mjs`) y gana los once nombres del informe. Hace falta porque la lista de permitidos solo mira lo que la aplicación no declara: si un día una fuente declara un miembro llamado `write`, `data.write(to:)` dejaría de ser «del sistema». Lo prohibido por su nombre incumple se llame como se llame lo demás. `contentsOf` y `contentsOfFile` pasan a estar prohibidos también en `Platform`: son etiquetas, no miembros, y con ellas `Data` y `String` leen igual un archivo que una dirección remota. Los archivos se leen con `FileHandle`.
- **Un permiso que nadie usa se retira.** Una prueba (`layers-allowed.test.mjs`) lee las fuentes de verdad y falla si una lista guarda un nombre que ninguna fuente de su capa usa: así la lista no admite mañana lo que hoy no hace falta. Ya ha actuado tres veces en este mismo cambio, al retirar código que la mutación señaló.
- **Las listas están escritas a mano**, como las de prohibidos: son nombres del SDK. No son nombres del proyecto, que es lo que la decisión 0031 retiró de la medida de Rust.

La lectura de Swift (`swift.mjs`) distingue para esto los parámetros genéricos que declara la fuente (`func ask<Answer>`), lo que se llama sin nada delante, y los nombres que la fuente da a algo suyo (`let`, `var`, `func`, parámetros y los de cierres y bucles), que no son funciones del sistema aunque se llamen.

**Límite, que no cambia:** la medida ve nombres, no tipos. Un miembro del sistema que se llame igual que uno que la aplicación declara (`open`, `copy`) no es «del sistema» para ella. Un parámetro llamado como una función global la excusa en esa fuente; `print`, `puts` y las demás del registro están además en la lista de prohibidos, que no admite excusa.

## El portapapeles

Lo que la persona copia de un texto revelado es contenido de la entrega. La vista (`SensitiveTextView`) no escribe en ningún portapapeles: entrega lo seleccionado, ya sin aislantes, a `Shell.copy`, que lo lleva al puerto `Clipboard`. El adaptador `LocalClipboard` es el único sitio con `UIPasteboard`, y escribe un solo elemento de texto plano con `localOnly`, para que el portapapeles universal no lo lleve a los demás equipos de la persona. La escritura se le inyecta (por omisión, `UIPasteboard.general.setItems(_:options:)`), y así la prueba captura los elementos y las opciones: el sistema no deja leer después con qué opciones se escribió. Antes la prueba solo miraba el texto del portapapeles, y quitar `localOnly` la dejaba en verde (décima auditoría, B1).

La referencia que la persona escribe en el campo de cotejo sí se puede copiar al portapapeles general con el menú del sistema: es lo que ella ha escrito, no contenido de la entrega.

## Lo que deciden las pantallas, fuera de ellas

Las vistas pintan; lo que deciden está en funciones puras de `Presentation`, con sus pruebas (hallazgos B5 y B6):

- `Verdict(report)`: título, explicación, código y símbolo de cada veredicto, y si se enseñan la referencia y las posiciones (solo en una entrega comprobada).
- `Texts.scan(progress)`: el texto de estado de la lectura.
- `Catalog.label(revealed:alias:)`: el rótulo de una posición alrededor del alias, también cuando la traducción no deja hueco para él (va detrás; nunca se pierde).
- `PrivacyCover`: el contenido solo se ve con la escena activa y sin captura de pantalla; empieza tapado. `SceneDelegate` le pasa lo que dice el sistema y enseña u oculta la ventana tapa, que mientras tapa se queda con los toques y deja el contenido fuera del lector de pantalla (undécima auditoría, abajo).
- `Luma.copy` (en `Platform`): la copia de la luminancia fila a fila. El sistema puede alinear cada fila a más bytes que su ancho; se prueba con planos escritos a mano, porque en el simulador no hay cámara que lo enseñe.
- `PreviewTurn` (en `Platform`): el giro de la vista previa. Hallazgo B4: la conexión que hay que girar aparece en otra cola, después de montar la vista, y con el teléfono quieto en apaisado nada volvía a intentarlo. Ahora se aplica también cuando la sesión avisa de que ha arrancado (`AVCaptureSession.didStartRunningNotification`). La conexión va detrás de un protocolo y se prueba con una sesión sin entradas, que el simulador sí deja crear.

## Documentos entregados y copias

- **Varios documentos a la vez no se comprueban** (hallazgo M1). La sesión del núcleo guarda un solo recibo y la pantalla del veredicto no dice de qué archivo es. Antes se abría uno cualquiera (el primero de un conjunto sin orden): la persona podía atribuir el veredicto a otro archivo. Ahora, con más de un documento en la misma entrega, no se abre ninguno, se borran sus copias y el inicio dice «No se pudo abrir ese archivo». Alternativas descartadas: abrir el primero por nombre (igual de arbitrario para quien lo mira) y abrirlos en cola (la aplicación enseña un veredicto, no una lista). Un texto propio («ábrelos de uno en uno») necesita una clave nueva en Android, de donde se derivan los catálogos; queda propuesto.
- **Ninguna copia se queda.** Cuando el sistema no puede abrir un documento en su sitio deja una copia en un buzón de entrada de la aplicación (`Documents/Inbox` o `tmp/<identificador>-Inbox`). La copia se borra al leerla (también si la lectura falla), al rechazarla por venir con otras y, si el proceso murió antes de leerla, en el arranque siguiente: al conectar la escena se vacían los buzones, salvo lo que se acaba de entregar. Un documento abierto en su sitio no se toca nunca. La aplicación no escribe ningún archivo, así que en sus buzones no puede haber otra cosa.
- **El selector de documentos que falla lo dice** (M2): antes el fallo se descartaba sin aviso.

## Diferencias con Android

- **Captura de pantalla.** iOS no permite impedirla; Android sí (`FLAG_SECURE`). Está en el punto 3.
- **«Abrir con» para un archivo sin la extensión `.slines`.** Android se ofrece para cualquier `application/octet-stream`. iOS no: la aplicación solo declara el tipo `org.sealedlines.slines`, que el sistema asigna por la extensión. Un adjunto que llega sin ella (renombrado, o enviado por un servicio que le quita el nombre) es para iOS un `public.data` sin más, y la aplicación no aparece en «Abrir con» ni en «Compartir». No se declara `public.data` porque en iOS es la raíz de todos los archivos: la aplicación se ofrecería para cada foto, cada PDF y cada documento del teléfono, que es lo contrario de lo que hace el filtro de Android, que solo cubre los binarios sin tipo. **Qué puede hacer la persona:** guardar el adjunto en Archivos y abrirlo desde la aplicación con «Abrir un archivo», cuyo selector admite cualquier archivo, se llame como se llame; o renombrarlo a `.slines` en Archivos.
- **Varios documentos a la vez**: no se comprueba ninguno (arriba).

## Accesibilidad

- **Voz del idioma elegido** (M3). Con un idioma elegido en la aplicación que no es el del sistema, la aplicación se lo dice al lector de pantalla (`accessibilityLanguage` de la aplicación) y los anuncios llevan ese idioma. El valenciano usa la voz del catalán. Para el aranés no hay voz: se deja la del sistema. Sin comprobar con VoiceOver en un iPhone.
- **Cotejar otra vez la misma referencia se vuelve a anunciar** (M4): cada cotejo es una respuesta nueva del estado, aunque el resultado sea el mismo.
- **«Cotejar» sin nada escrito está apagado** (M4): no hay qué cotejar, y un botón apagado lo dice a la vista y al lector de pantalla. Un aviso con texto necesitaría una clave nueva en Android.

## Duodécima auditoría

`planning/AUDITORIA-12-IOS.md`: 10 en arquitectura, 9,5 en código, cinco menores. Ninguno era un defecto del producto; cerrar la lista habría dejado sitio a la decimotercera. Se cierra la lista y, además, se cambia el criterio: la aplicación entera se mide por mutación ([decisión 0046](0046-la-aplicacion-de-ios-se-cierra-por-mutacion.md)), que es donde están el método, la tabla y cada superviviente con su motivo.

- **Soltar la cámara la suelta (1).** `DeviceCamera` recibe también su sesión de captura. La prueba le da una que dice estar capturando sin cámara (una subclase de `AVCaptureSession` que solo cambia `isRunning` y `stopRunning`), le añade una salida de vídeo y una entrada de metadatos, que no necesita dispositivo, y exige que al soltarla deje de capturar y se quede sin entradas ni salidas. Con una sesión del sistema encendida no se puede: en el simulador, pararla con una salida y sin entrada tarda quince segundos. Quitar `feed.stop()`, o vaciar `CaptureFeed.stop()`, o cualquiera de sus tres líneas, hace fallar la prueba. De paso se va lo que no decidía nada: preguntar si estaba encendida antes de pararla y agrupar en una configuración la retirada de entradas y salidas.
- **El botón (2).** La prueba que pedía el informe encontró un defecto: con el tamaño de letra de accesibilidad mayor, un título de varias líneas se salía de su botón. Está en la 0046, con las capturas. La prueba monta el botón con un título largo y exige el ancho de la página, el mínimo de 52 puntos, la letra de cada tamaño, que el título quepa entero y que sus líneas vayan centradas. La letra se pide ahora para el tamaño de la vista (`compatibleWith:`), y el botón lee el tamaño elegido del entorno de SwiftUI para repintarse cuando cambia con la pantalla abierta.
- **Dos piezas del cableado (3).** La pantalla de la aplicación de verdad (`AppServices.newShell()`) borra al arrancar una copia sintética dejada en `tmp/<identificador>-Inbox`, y borra las copias que rechaza. Una escena que se conecta con la captura ya activa sigue tapada al pasar a estar delante: la línea de `SceneDelegate.connect` que el informe no sabía si sobraba no sobra, y quitarla hace fallar la prueba.
- **La medida (4).** Arriba, «la lista de lo permitido».
- **Dos restos (5).** `TextKey.plurals` es de las pruebas. De `deviceWithoutACameraSaysSoOnce` queda lo que no estaba en las otras, sin esperas ni contadores: que la cámara por omisión de una lectura es la del dispositivo.

## Undécima auditoría

Cerrados los siete menores de `planning/AUDITORIA-11-IOS.md`. La medida (menor 6) está arriba. Lo demás:

- **Cámara (1).** Lo que la sesión hace con cada imagen está en `CaptureFeed.deliver(_:)`, separado de la llamada del sistema, y se prueba con imágenes escritas a mano en el formato que se le pide a la cámara: la que cabe en el núcleo llega como luminancia; la que no cabe termina la lectura con su aviso, una vez, y no se entrega. Los dos avisos del sistema sobre la sesión (error e interrupción) son `Subscription`, que ahora admite un filtro por lo que trae el aviso, con el centro de avisos inyectado. `DeviceCamera` recibe también el dispositivo: sin cámara, que es lo que hay en el simulador, su sesión existe igual y los avisos se le envían a mano. La cámara es de una sola lectura y escucha desde que existe hasta que se suelta; antes se suscribía al encender, detrás de la comprobación de que hay cámara, y por eso no se podía probar sin una.
- **Cerrar suelta la cámara siempre (2).** `Shell.close()` deja de estar delante antes de pintar, así que la cámara se suelta aunque otra pantalla haya pedido algo después y el estado de la que se cierra siga en la lectura. No se alcanza con una sola escena; se prueba con dos estados sobre la misma sesión del núcleo.
- **La tapa (3).** Tapaba a la vista y nada más: tenía la interacción desactivada, así que un toque llegaba a los controles de debajo, y solo ella estaba oculta para el lector de pantalla. Durante una grabación o una duplicación la aplicación sigue activa: se podía pulsar «Comprobar otra» sin verlo, y VoiceOver podía leer el veredicto, con su voz dentro de la grabación. Ahora:
  - la tapa recibe los toques (es la ventana visible de más arriba y ya no los deja pasar);
  - mientras tapa, la ventana del contenido lleva `accessibilityElementsHidden`, que oculta al lector de pantalla todo lo que contiene. No se usa `accessibilityViewIsModal`: solo aparta a las vistas hermanas dentro de una misma ventana, y la tapa es otra ventana;
  - la tapa sí es accesible y dice solo el nombre de la aplicación. **Consecuencia aceptada:** quien usa VoiceOver no puede usar la aplicación mientras graba o duplica la pantalla, igual que quien ve tampoco: la tapa es la misma para todos, y el audio del lector iría en la grabación;
  - al empezar una captura se deja de escribir en el campo de la referencia: el teclado del sistema queda por encima de la tapa y seguiría escribiendo en un campo que no se ve. Al pasar a segundo plano no se toca: el sistema ya retira el teclado y lo devuelve al volver.

  Se prueba sobre las ventanas reales de la escena, en el simulador: el toque en el centro de un botón pintado llega al botón sin tapa (el control) y a la tapa con ella, resolviéndolo como UIKit, por la ventana visible de más arriba que lo acepta. Sin comprobar en un iPhone con VoiceOver ni con una grabación de verdad.

- **Las acciones de las pantallas se ejecutan (4).** Ninguna prueba pulsaba «Leer códigos», «Cancelar», «Comprobar otra» ni «Cotejar». Alternativas:

  | Vía                                                                | Resultado                                                                                                                                                                                                                                                                                                                                                                                     |
  | ------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
  | a) Un objetivo XCUITest                                            | Descartada. Pulsa de verdad, pero contra la aplicación real, sin piezas de pega: en el simulador no hay cámara, así que «Leer códigos» vuelve al inicio con su aviso y «Cancelar» no llega a pintarse; y para llegar al veredicto habría que manejar la aplicación Archivos. Además necesita su propio objetivo, una aplicación lanzadora y que la integración continua lo ejecute sin firmar |
  | b) Sacar las acciones a un tipo que comparten la vista y la prueba | Descartada: la prueba ejecutaría la acción, no el botón. Dejar vacío el cierre del botón, o darle la acción de otro, seguiría en verde                                                                                                                                                                                                                                                        |
  | c) Activar los botones de SwiftUI por su elemento de accesibilidad | Descartada: probado en el simulador, SwiftUI no construye el árbol de accesibilidad de una vista alojada si no hay una tecnología de asistencia en marcha, y encenderlo desde una prueba exige una función privada del sistema                                                                                                                                                                |
  | **d) El botón es de UIKit**                                        | **Elegida.** `ActionButton` envuelve un `UIButton`, como el campo de la referencia envuelve un `UITextField` y el texto revelado un `UITextView`. Con la pantalla montada en una ventana, la prueba lo busca por su título, exige que esté encendido y le envía su acción principal, que es lo que UIKit hace tras el toque. Lo que se ejecuta es el cierre que la vista le dio               |

  Las cuatro acciones se pulsan así; «Cotejar» se comprueba además apagado sin nada escrito, y la prueba de la lectura pulsa «Cancelar» en vez de llamar a `Shell.home()`. «Abrir un archivo» se pulsa en la ventana de la escena: aparece el selector de documentos del sistema (`UIDocumentPickerViewController`), y la prueba le dice a su delegado, que es el de SwiftUI, que se ha elegido un documento; llega a `Shell.chosen(_:)`, que recibe la respuesta entera del selector y sustituye a los dos métodos que antes repartía la vista. El «Abrir con» con la aplicación abierta es `SceneDelegate.opened(_:)`, con su prueba: el sistema no deja crear un `UIOpenURLContext`, así que lo único sin ejecutar es sacar la dirección de cada contexto. El apagado del botón lo sigue poniendo SwiftUI (`disabled`), que es quien manda sobre el `isEnabled` de un control alojado. El aspecto es el mismo: relleno de marca en la acción principal y tintado en las demás, texto que sigue el tamaño elegido en el sistema y título en varias líneas.

- **El hilo principal va en el tipo (5).** `MainExecutor` recibe cierres aislados en el hilo principal (`@MainActor`): pasarle la cola de archivos o la del núcleo no compila (comprobado), y desaparecen las cuatro `MainActor.assumeIsolated` de `Presenter` y `Shell`. Queda una, en `Subscription`, que no es de este caso: el centro de avisos entrega en la cola principal y su cierre no lo dice en el tipo.
- **Restos de Android (7).** Un `Presenter` tiene una sola pantalla, que se le da una vez y parte del estado que ya hay: desaparecen `detach()` y el repintado al volver a enganchar, que en iOS no ocurría nunca. `back()` no devuelve nada: en el inicio no cambia nada, y no hay un «atrás» del sistema al que dejárselo.

Cada prueba nueva o tocada se verificó cambiando el producto a mano y viéndola fallar; la lista está en el informe de la tarea.

## Décima auditoría

Cerrados el hallazgo que bloqueaba y los diez menores de `planning/AUDITORIA-10-IOS.md`, y los hallazgos G1 y G2 de `planning/AUDITORIA-10-JS.md` sobre la medida. La medida y el portapapeles están arriba. Lo demás:

- **Cada aviso se anunciaba dos veces.** Lo encontró la prueba nueva que cuenta los anuncios hasta la vista. `StatusText` ponía `onChange(initial: true)` sobre un `Group` con el texto dentro de un `if`; al aparecer el texto, SwiftUI ejecutaba la acción dos veces. Ahora el aviso está en el propio `Text`: se anuncia al aparecer y cuando cambia el texto o el número de cotejo, una vez cada vez. Quien anuncia llega por el entorno de SwiftUI (`announce`; por omisión, `Voice.announce`), y la prueba pone el suyo.
- **Pruebas que no podían fallar o que no existían.** Cada una se comprobó cambiando el producto a mano y viendo fallar la prueba: la pantalla de lectura montada, de pie y apaisada, con una imagen de cámara de pega; la tapa, con el veredicto ya pintado en la ventana como control; la baja de `Subscription`, con un cierre que cuenta; qué interrupción de la cámara termina la lectura y cómo se lee el permiso del sistema (`CameraSignals`, `CameraPermission(system:)`), con sus tablas; que nada se escribe en los ajustes de la aplicación; «Hecho» en el teclado; el rótulo de SwiftUI con sus códigos resaltados.
- `Shell.presenter` es privado y `ReferenceField` tiene su archivo.

## Novena auditoría

Cerrados los seis hallazgos que bloqueaban y los trece menores de `planning/AUDITORIA-9-IOS.md`. Lo que no es evidente por lo anterior:

- **B3.** La prueba del motivo del permiso de cámara pedía el texto con un valor por omisión vacío, y Foundation devuelve entonces la clave: no podía fallar. Ahora pide un centinela, exige que no vuelva ni el centinela ni la clave y que el texto sea la composición del punto «Adaptaciones». Las pruebas por idioma recorren los siete idiomas, no «los que haya»: con una lista vacía pasaban sin ejecutar nada.
- **M6.** La prueba de las direcciones que no son de archivo exige el error de la propia comprobación (`fileReadUnsupportedScheme`), no un fallo cualquiera.
- **M7.** El menú de selección se prueba llamando a `editMenu(for:suggestedActions:)` con los grupos que propone el sistema. Que UIKit llame a ese método es su contrato documentado y no se puede provocar sin una pulsación larga de verdad: queda en la verificación manual.
- **M11.** `ViewState`, `TextKey`, `Texts`, `Format` y `Language` pasan a `Presentation`; los códigos de la frontera dejan de ser de `Report` (`BoundaryCode`).
- **M12.** `scripts/ios.sh` ejecuta `swift format lint --strict` (viene con Xcode) con `mobile/ios/.swift-format`, que solo fija la sangría de cuatro espacios y las líneas de 120.
- **M13.** Todas las lecturas comparten una cola de cámara: la anterior se ha soltado antes de que se encienda la siguiente.

Discrepancias con el informe: ninguna de fondo. Dos matices. El informe proponía mover `Camera.swift` a `Presentation` tal cual; el puerto llevaba `UIView`, así que se le quitó la vista previa para que la presentación no importe UIKit. Y proponía borrar «las copias no atendidas» de una entrega múltiple abriendo una de ellas; se decidió no abrir ninguna, por lo dicho arriba.

## Idiomas

### Formato

Un catálogo de Xcode (`.xcstrings`) por tabla, en lugar de una carpeta `.lproj` por idioma con `.strings` y `.stringsdict`:

- Es un solo archivo JSON con los siete idiomas y sus plurales. El control lo lee con `JSON.parse`; con `.lproj` habría que leer dos formatos más (`.strings` y la lista de propiedades de `.stringsdict`) en catorce archivos.
- Xcode lo compila a `.lproj/Localizable.strings`, `.stringsdict` e `InfoPlist.strings`, así que en el teléfono es lo mismo. Comprobado: un proyecto con carpetas sincronizadas y solo estos dos catálogos produce las siete carpetas.
- Todas las claves llevan `extractionState: manual`: las claves se piden por nombre (`reject_proto_draft`), no hay texto que extraer del código, y así Xcode no las marca como obsoletas ni reescribe el archivo. `xcstringstool sync` deja intacto un catálogo así, y una compilación tampoco lo cambia.
- El archivo se escribe con el formato exacto de Xcode (claves ordenadas, `:` entre clave y valor, sin salto de línea final), obtenido haciendo que `xcstringstool` reescribiera un catálogo de prueba.

### Claves, plurales y marcadores

- Las claves son los nombres de `strings.xml`, las 75, incluidas las que Android no traduce (`app_name` y los nombres de los idiomas). Estas llevan el mismo valor en los siete idiomas y `shouldTranslate: false`.
- Los plurales conservan las formas de cada idioma en Android: `one` y `other` en todos, y además `many` en catalán y valenciano («1.000.000 de missatges a la vista»).
- `%1$s` pasa a `%1$@` y `%1$d` a `%1$lld`, que es lo que espera `String(format:)` con un `String` y un `Int`. Un marcador sin equivalente decidido, o un `%` suelto, detiene la derivación.
- `\'` de Android pasa a `'`. Un `strings.xml` con marcado, comillas sin barra u otra secuencia detiene la derivación en lugar de convertirse a medias.

### Adaptaciones

Ningún texto de Android nombraba algo propio de Android («Atrás», «Abrir con», el nombre de un ajuste), así que **no se ha cambiado ninguno**: los 75 son idénticos, salvo los marcadores.

Lo único que iOS necesita y Android no tiene es el motivo del permiso de cámara (`NSCameraUsageDescription`), que el sistema enseña al pedirlo. No se ha traducido una frase nueva a siete idiomas sin revisar: se compone con dos textos que ya existen, `scan_codes` y la segunda frase de `scan_hint`. En castellano queda «Leer códigos con la cámara. Las imágenes se analizan aquí y no se guardan.» El control comprueba esa composición en cada idioma. El nombre visible (`CFBundleDisplayName`) es `app_name`.

### Identificadores de idioma

Elegidos probando en un simulador (iPhone 17, iOS 27.0, Xcode 27.3) con un proyecto mínimo de usar y tirar: una aplicación que imprime qué catálogo le da el sistema, lanzada con `xcrun simctl launch --console-pty … -AppleLanguages "(…)"` para cada lista de idiomas del sistema.

| Carpetas de catalán y valenciano  | `ca` | `ca-ES`        | `ca-AD`, `ca-FR` | `ca-ES-valencia` | `ca-valencia` |
| --------------------------------- | ---- | -------------- | ---------------- | ---------------- | ------------- |
| `ca` + `ca-ES-valencia`           | ca   | **valenciano** | ca               | valenciano       | ca            |
| `ca` + `ca-valencia`              | ca   | ca             | ca               | **ca**           | valenciano    |
| `ca` + `ca-Latn-valencia`         | ca   | ca             | ca               | **ca**           | valenciano    |
| `ca` + `ca-ES` + `ca-ES-valencia` | ca   | ca             | ca               | valenciano       | ca            |
| **`ca-ES` + `ca-ES-valencia`**    | ca   | ca             | ca               | valenciano       | ca            |

- La primera fila es la que sugiere la intuición y está mal: iOS prefiere la carpeta que coincide en región, y el catalán de España, que es el de casi todos los iPhone en catalán, vería valenciano. Es el mismo problema que Android tuvo con `values-b+ca+ES+valencia`.
- `ca-valencia` y `ca-Latn-valencia` (el calificador que funciona en Android) no reciben `ca-ES-valencia`, que es el identificador que usa Apple.
- La cuarta funciona, pero duplica el catálogo en catalán.
- **Elegida la quinta:** el catalán va en `ca-ES` y el valenciano en `ca-ES-valencia`. Todo catalán, con región o sin ella, recibe catalán; solo `ca-ES-valencia` recibe valenciano. `ca-valencia`, sin región, recibe catalán: se acepta, porque no es el identificador de Apple y el recurso es el idioma más próximo.

| Carpeta de aranés | `oc` | `oc-ES` | `oc-FR` | `oc-ES-aranes` | `oc-aranes` |
| ----------------- | ---- | ------- | ------- | -------------- | ----------- |
| **`oc`**          | sí   | sí      | sí      | sí             | sí          |
| `oc-aranes`       | sí   | sí      | sí      | sí             | sí          |
| `oc-ES`           | sí   | sí      | sí      | sí             | sí          |

Las tres reciben cualquier occitano. **Elegida `oc`**, la misma que en Android y el criterio del escritorio.

Los siete identificadores son, pues: `es`, `en`, `ca-ES`, `ca-ES-valencia`, `eu`, `gl` y `oc`. Con ellos, el resto de las 33 listas probadas:

| Idiomas del sistema                                               | Catálogo                                                  |
| ----------------------------------------------------------------- | --------------------------------------------------------- |
| `es`, `es-ES`, `es-MX`                                            | castellano                                                |
| `en`, `en-GB`                                                     | inglés                                                    |
| `eu`, `eu-ES`                                                     | euskera                                                   |
| `gl`, `gl-ES`                                                     | gallego                                                   |
| `fr`, `fr-FR`, `pt-PT`, `zh-Hans`, «`de`, `it`», «`ast`, `es-ES`» | castellano                                                |
| «`fr`, `en`»                                                      | inglés: el segundo idioma preferido gana al de referencia |
| «`fr`, `ca`»                                                      | catalán                                                   |
| «`fr`, `oc-ES`, `en`»                                             | aranés                                                    |
| «`es`, `en`», «`es-ES`, `en-GB`»                                  | castellano                                                |

### Cómo cae al castellano

Un idioma sin traducción recibe el del **idioma de desarrollo** del proyecto, y solo si ninguno de los idiomas preferidos tiene catálogo. Depende de dos cosas, comprobadas las dos:

- `developmentRegion = es` en el proyecto, que Xcode escribe como `CFBundleDevelopmentRegion` en `Info.plist`. Con `en`, el mismo proyecto dio inglés a un iPhone en francés.
- `sourceLanguage: es` en los catálogos, que es lo que genera `es.lproj`. Con esa carpeta, «castellano, inglés» da castellano sin la copia `values-es` que Android necesitó generar.

`knownRegions` no influye en lo que se compila: con solo `en` en la lista, Xcode generó las siete carpetas a partir del catálogo.

### El plural del aranés

iOS 27 no trae reglas de plural para el occitano: con el aranés activo, `String.localizedStringWithFormat` da la forma `other` también para el uno («1 messatges ara vista»). Es la misma carencia que el escritorio encontró en `Intl` ([decisión 0024](0024-interfaz-en-siete-idiomas.md)). El catálogo es correcto; lo que falta es la regla. Dar el formato con un idioma que sí la tiene lo resuelve, y la regla del castellano coincide con la que usa el escritorio para el aranés (singular solo para el uno):

```swift
String(format: texto, locale: Locale(identifier: "es"), cantidad) // «1 messatge ara vista»
```

Comprobado en el simulador con los catálogos reales, también leyendo el texto de la carpeta `oc.lproj` abierta como `Bundle`. La aplicación debe formatear así los plurales cuando el catálogo activo sea `oc`; hacerlo con `Locale(identifier: "oc")` da «1 messatges» incluso con el sistema en castellano. De paso, con ese idioma los millares salen con punto («1.000.000») y no con el espacio que pondría el sistema.

## Consecuencias y límites

- **Nadie puede instalarla sin compilarla.** No hay IPA en la release ni en la integración continua. `BUILD.md` da los pasos para compilarla con un equipo de desarrollo propio; con una cuenta gratuita la aplicación deja de abrirse a los siete días y hay que volver a instalarla.
- El trabajo `ios` depende de una imagen (`xcode-27`) que actionlint 1.7.12, la última versión, no conoce: `.github/actionlint.yaml` declara la etiqueta. No es una exclusión de un control; es el único modo que ofrece actionlint de nombrar un ejecutor que su lista no trae. Al subir actionlint hay que quitarla si ya la conoce.
- Los simuladores del ejecutor son los que trae la imagen (el más reciente, iOS 27.2); no están fijados por huella, igual que el emulador de Android.
- El catalán se identifica como `ca-ES`. Quien busque la carpeta por nombre debe buscar esa, no `ca`. En los ajustes de iOS, el idioma de la aplicación aparece como catalán de España.
- Un idioma nuevo, o un texto nuevo en Android, no llega a iOS solo: el control falla hasta ejecutar `node scripts/ios-strings.mjs --write`.
- **Las traducciones siguen sin revisar por hablantes nativos**, como en Android y en el escritorio.
- El nombre «SealedLines Verify» tiene 18 caracteres: la pantalla de inicio del iPhone lo corta. No se ha abreviado para no llamar de dos maneras a la misma aplicación.

## Pruebas

- `node --test scripts/ios-strings.test.mjs` (entra en `npm run test:scripts`): 10 pruebas. Lectura de `strings.xml` y lo que rechaza, conversión de marcadores, forma de los catálogos, composición del motivo de la cámara, cada clase de diferencia con su mensaje, la orden completa sobre una carpeta temporal (escribe, da por bueno, falla con un marcador cambiado, con un catálogo ilegible y con un idioma nuevo en Android) y los catálogos del repositorio.
- `node scripts/ios-strings.mjs`: «7 idiomas y 75 claves, iguales que en Android».
- Simulador, con el proyecto de usar y tirar: cinco combinaciones de carpetas para catalán y valenciano y tres para aranés, cada una con 33 listas de idiomas del sistema; el idioma de desarrollo en `es` y en `en`; y los dos catálogos reales compilados por Xcode, con una clave de cada clase leída en los siete idiomas y en francés (frase, frase con dos números, frase con texto, plural con 1, 2 y 1.000.000, nombre visible y motivo de la cámara).
- `actionlint` y `sh scripts/shellcheck.sh`, sin avisos.
- La compilación del núcleo, del `xcframework` y de la aplicación, y sus pruebas en el simulador, las ejecuta `sh scripts/ios.sh`. Antes de nada comprueba el formato de las fuentes Swift. Arranca el simulador y espera a que termine de arrancar antes de `xcodebuild test`: en la integración continua, el primer arranque de un simulador recién creado (iOS 27.2) terminaba después de que `xcodebuild` instalara la aplicación, y el lanzamiento fallaba con «unknown to FrontBoard». Si las pruebas fallan, escribe el estado del simulador, si el sistema conoce la aplicación y cómo quedó firmado lo compilado.
- Pruebas de la aplicación en el simulador: 334, en 34 grupos. Entre ellas, `SceneDelegate` de verdad con ventanas sobre la escena de la aplicación que aloja las pruebas (la tapa al dejar de estar activa, al volver, durante una captura simulada con `traitOverrides`, a quién llega un toque con la tapa y sin ella, el fin de la lectura al pasar a segundo plano, lo entregado al abrir y con la aplicación abierta, el selector de documentos, el cierre), los botones de cada pantalla pulsados y las pantallas de SwiftUI montadas con un informe comprobado, uno con un carácter señalado y uno rechazado.
- `node --test scripts/architecture/*.test.mjs`: la lectura de fuentes Swift y la medida de capas sobre una aplicación sintética, una infracción cada vez. La lista de lo permitido se prueba además sobre las fuentes de verdad: ninguna guarda un permiso que no se use.
- Mutación de las 42 fuentes de la aplicación: decisión 0046.

## Sin verificar

- **Un iPhone real**: que la tapa se quede con los toques y calle a VoiceOver durante una grabación o una duplicación de verdad (probado en el simulador con el estado de captura puesto a mano), el gesto de «atrás» de la accesibilidad (`accessibilityAction(.escape)`, que ninguna prueba puede provocar), la cámara, que la vista previa salga derecha al abrir la lectura con el teléfono ya apaisado (B4: corregido leyendo el código y probado sin cámara, nunca visto en un teléfono), el relleno real de las filas de luminancia, el menú de selección del texto revelado, la voz de VoiceOver con un idioma elegido en la aplicación, una entrega de varios documentos a la vez, la lectura de códigos de otra pantalla, «Abrir con» y «Compartir» desde Archivos, Mail y WhatsApp, VoiceOver, y el cambio de idioma desde los ajustes. La lista está en [VERIFICACION-MANUAL.md](../VERIFICACION-MANUAL.md).
- **La firma**: nadie ha compilado el proyecto con un equipo de desarrollo ni lo ha instalado en un teléfono. Los pasos de `BUILD.md` son los de Xcode, sin ejecutar.
- **El trabajo `ios` en GitHub**: falló la primera vez al lanzar las pruebas en un simulador de iOS 27.2 (arriba). La espera al arranque no se ha visto pasar allí, y en local no hay ese sistema para reproducir el fallo: con iOS 27.0 pasaba antes y pasa después. La imagen y sus versiones se leyeron en el repositorio de imágenes de GitHub el 2026-12-24 (`xcode-27`: macOS 27.0.1, Xcode 27.0 a 27.3 con el 27.1 por omisión, simuladores de iOS 27.0, 27.1 y 27.2).
- **Si los ajustes de iOS ofrecen valenciano y aranés** como idioma del sistema o de la aplicación. Los identificadores se probaron pasándolos al lanzar la aplicación, no eligiéndolos en Ajustes. Android no los ofrece, y por eso lleva un selector propio.
- iOS anterior al 27.0. Los idiomas se probaron solo en ese simulador.


## Actualización 2026-12-28 — Códigos de fallo en el registro del sistema

La auditoría de observabilidad solicitó que los fallos nativos móviles fueran diagnosticables. Se mantiene la decisión de no registrar contenido: Presentation solo puede enviar un `DiagnosticEvent` cerrado al único adaptador de Platform, y el gate de arquitectura prohíbe `Logger` en cualquier otro archivo. El adaptador publica el nombre fijo del caso, sin causa, ruta, URI, identificador ni texto. El rechazo del permiso de cámara no se registra porque refleja una elección de la persona.

Se descartó mantener el silencio total porque no distinguía fallos de lectura, núcleo o cámara tras perderse el estado visible; se descartó una captura de causas o historial propio por retener datos y por carecer de una política de retención. Consecuencia: el sistema puede conservar los códigos según su propia política, que la app no controla. La prueba de iOS en simulador pasó 379 tests en 42 suites; el gate de arquitectura impide añadir logging en otras capas.
