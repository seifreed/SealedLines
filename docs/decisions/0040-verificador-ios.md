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
3. **Privacidad, como en Android.** Único permiso, la cámara. Sin red: ni excepciones de transporte ni esquemas de URL. No se guarda ninguna entrega, ningún veredicto ni la referencia escrita, y el sistema no recibe con qué restaurar la pantalla. El contenido se tapa cuando la aplicación no está delante, en el selector de aplicaciones y mientras la pantalla se graba o se duplica. iOS no permite impedir la captura que hace la propia persona con el resultado a la vista; Android sí (`FLAG_SECURE`), y es una diferencia entre las dos.
4. **Los textos son los de Android, derivados y comprobados.** `scripts/ios-strings.mjs --write` lee los siete `strings.xml` de `mobile/android` y escribe `Localizable.xcstrings` e `InfoPlist.xcstrings` en `mobile/ios/SealedLinesVerify/Resources/Localization/`. Sin `--write` compara, y `scripts/functional.sh` lo ejecuta en cada control: falla si falta o sobra una clave, si a un plural le falta una forma, si cambia un marcador o un texto, o si Android publica un idioma que iOS no lleva. Nadie traduce dos veces y un cambio en Android obliga a llevarlo a iOS.
5. **Integración continua sin artefacto.** `.github/workflows/ios.yml` ejecuta `sh scripts/ios.sh` en la imagen `xcode-27` con Xcode 27.3 elegido de forma explícita, y guarda los informes de las pruebas. Lo llama `check.yml`, así que es bloqueante también para la release. No sube ninguna aplicación y `release.yml` no adjunta nada de iOS: sin certificados no existe un IPA instalable, y una compilación para el simulador no sirve en ningún teléfono.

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
- La compilación del núcleo, del `xcframework` y de la aplicación, y sus pruebas en el simulador, las ejecuta `sh scripts/ios.sh`.

## Sin verificar

- **Un iPhone real**: la cámara, la lectura de códigos de otra pantalla, «Abrir con» y «Compartir» desde Archivos, Mail y WhatsApp, VoiceOver, y el cambio de idioma desde los ajustes. La lista está en [VERIFICACION-MANUAL.md](../VERIFICACION-MANUAL.md).
- **La firma**: nadie ha compilado el proyecto con un equipo de desarrollo ni lo ha instalado en un teléfono. Los pasos de `BUILD.md` son los de Xcode, sin ejecutar.
- **El trabajo `ios` en GitHub**: se añade sin haberlo visto pasar. La imagen y sus versiones se leyeron en el repositorio de imágenes de GitHub el 2026-12-24 (`xcode-27`: macOS 27.0.1, Xcode 27.0 a 27.3 con el 27.1 por omisión, simuladores de iOS 27.0, 27.1 y 27.2).
- **Si los ajustes de iOS ofrecen valenciano y aranés** como idioma del sistema o de la aplicación. Los identificadores se probaron pasándolos al lanzar la aplicación, no eligiéndolos en Ajustes. Android no los ofrece, y por eso lleva un selector propio.
- iOS anterior al 27.0. Los idiomas se probaron solo en ese simulador.
