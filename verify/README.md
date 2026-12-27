# SealedLines Verify

Verificador técnico independiente de SealedLines v1 y v2, sin Rust, Tauri, almacenes ni claves privadas. Lee archivos locales mediante JOSE (`jose`) y SD-JWT de Identity Common TS (`@sd-jwt/core`). Comparte únicamente los contratos JSON Schema públicos de `schemas/`, no el código del verificador Rust. La licencia del código es [MIT](../LICENSE).

## Preparar y usar

Necesita Node 26.15.1. Desde la raíz de este repositorio:

```sh
npm --prefix verify ci --ignore-scripts
node verify/cli.mjs examples/interop/01-inicial.slines
node verify/cli.mjs examples/interop/01-inicial.slines examples/interop/02-pedir-contexto.slines examples/interop/03-ampliacion.slines --show-text
```

La instalación descarga las diez dependencias de este verificador; no instala ni compila la aplicación. Después funciona sin conexión. Conserva juntos `verify/` y `schemas/`; `examples/` solo hace falta para repetir las muestras y pruebas. Si ya preparaste el entorno completo, también puedes usar `npm run verify -- ARCHIVO`.

Por defecto muestra referencia, estado y posiciones, sin cuerpos ni alias. `--show-text` autoriza mostrarlos como JSON. En los valores de texto de la salida, los caracteres que alterarían un terminal o lo que se lee se sustituyen por su nombre `U+XXXX` (punto de código en hexadecimal, mayúsculas, cuatro dígitos como mínimo: `U+202E`, `U+001B`): controles C0 salvo el salto de línea y el tabulador, DEL, controles C1 (U+0080–U+009F), los separadores de línea y de párrafo (U+2028, U+2029), la anotación interlineal (U+FFF9–U+FFFB) y todo punto que Unicode manda no pintar: U+00AD, U+034F, U+061C, U+115F–U+1160, U+17B4–U+17B5, U+180B–U+180F, U+200B–U+200F, U+202A–U+202E, U+2060–U+206F, U+3164, U+FE00–U+FE0D, U+FEFF, U+FFA0, U+FFF0–U+FFF8, U+1BCA0–U+1BCA3, U+1D173–U+1D17A y el bloque de etiquetas U+E0000–U+E0FFF. La regla no mira el contexto: la unión de ancho cero de un emoji compuesto (`U+200D`) y las etiquetas de las banderas de Inglaterra, Escocia y Gales también se nombran. Solo se dejan pasar los selectores de presentación U+FE0E y U+FE0F, que acompañan a casi todo emoji y no pintan nada por sí solos. Es el mismo conjunto y el mismo nombre que usan la página, el escritorio y Android (`contracts/shown-text.json`); cada uno lo distingue a su manera del texto que lo rodea: la página, con un borde; el escritorio, con corchetes y borde; Android, con resaltado. La línea de órdenes escribe solo el nombre: en su salida, un mensaje que lleve escritas las letras `U+202E` no se distingue de uno que contenga ese carácter. El salto de línea y el tabulador van como escapes de JSON (`\n`, `\t`). El JSON sigue siendo válido, pero el valor que se obtiene al analizarlo lleva el nombre del carácter y no el carácter: la salida es para leerla, no para recuperar los bytes del mensaje. **Cambio de salida:** hasta la decisión 0035 esos caracteres se escribían `\u202e`, que al analizar el JSON devolvía el carácter original. `--help` muestra la línea de uso. `--receipt-id IDENTIFICADOR` coteja localmente una referencia recibida por otro canal: su igualdad no acredita una identidad humana. Las claves y los esquemas no se buscan en Internet. No escribe archivos ni incorpora datos a un almacén.

Lee los dos formatos de intercambio. La salida incluye `format` (1 o 2). En el formato 2 el recibo se rellena hasta un tamaño fijo, así que `lines` contiene 16, 32, 64, 128 o 256 posiciones y una posición `private` puede ser un mensaje no entregado o relleno sin mensaje: el verificador no puede distinguirlos y lo recuerda en el campo `relleno`. Ejemplo: `node verify/cli.mjs examples/interop-v2/01-inicial.slines`.

Comprueba la firma exterior, la interior, el perfil completo, las revelaciones exactas, las posiciones y la continuidad literal del recibo. Para una ampliación exige los tres archivos en orden inicial/petición/ampliación, con la misma referencia, identificador y posición solicitada. Es una auditoría de ese conjunto explícito: **no convierte una petición aportada en una petición local pendiente del visor**, no administra cancelaciones y no sustituye su estado persistente. Cada ejecución comprueba una inicial y, opcionalmente, un único par petición/ampliación.

Salida 0: comprobación completada; 1: datos inválidos, lectura fallida o contexto incompatible, sin contenido por stdout; 2: cualquier error de uso (número incorrecto de archivos, opción desconocida, `--receipt-id` repetido, sin valor o seguido de otra opción de la orden), con la línea de uso por stderr. Una clave inicial aportada por quien envía solo permite comprobar coherencia interna hasta cotejar la referencia. No acredita WhatsApp, autoría, fechas reales, chat completo, veracidad ni valor judicial. Los archivos son legibles y reenviables.

## Sin instalar nada: `sealedlines-verify.html`

Para quien recibe un recibo y no tiene Node, el mismo verificador se empaqueta en una sola página: `sealedlines-verify.html`. Se abre con doble clic en un navegador de escritorio o de móvil, se elige o arrastra el archivo y muestra válido o no válido, los mensajes revelados, los huecos y los avisos de alcance. Acepta también el par petición/ampliación y una referencia para cotejar, como `--receipt-id`; en los dos entornos la referencia se coteja sin los blancos que la rodeen al copiarla, y en la página un campo en blanco es no haber indicado ninguna. Está en los siete idiomas de la aplicación. Los mensajes revelados solo se ven tras pedirlo, y al salir de la página vuelven a ocultarse: si el navegador la conserva para «atrás», la devuelve sin ellos a la vista.

```sh
npm ci                        # en la raíz: la construcción usa Vite y Ajv del entorno completo
npm run build:verify-html     # escribe target/verify-html/sealedlines-verify.html e imprime su SHA-256
npm run test:verify-html      # prueba una construcción propia
SEALEDLINES_VERIFY_HTML=target/verify-html/sealedlines-verify.html npm run test:verify-html  # prueba ese archivo
```

- **Mismo código.** La página y la línea de órdenes usan el mismo núcleo, `createVerifier` de `chain.mjs`, que no importa nada de Node ni toca el DOM: solo `Uint8Array`, WebCrypto y las mismas bibliotecas (`jose`, `@sd-jwt/core`, `jsonc-parser`). Los contratos se le inyectan: en Node, `schemas.mjs` compila `schemas/` con Ajv al arrancar; la página le pasa los validadores que Ajv genera al construirla a partir de esos mismos archivos, porque la política de contenido prohíbe compilar código en el navegador. No se sustituye ningún módulo al empaquetar. Los límites son los de `limits.mjs`; los archivos se leen con una sola regla, `readChainFiles` de `files.mjs` (en orden, con el mismo tope de tamaño y cada fallo atribuido a su posición), a la que cada entorno solo aporta cómo se lee un archivo; y el diagnóstico de un fallo (código y archivo) es una sola función, `diagnosis` de `errors.mjs`.
- **Un veredicto solo vale para lo que se comprobó.** Elegir o soltar otro archivo, cambiar la petición, la ampliación o la referencia, o pulsar «Empezar de nuevo», borra el resultado y descarta la comprobación que estuviera en curso: su veredicto ya no se pinta (`web/session.mjs`). Mientras comprueba, el botón no admite otra comprobación de la misma entrada.
- **Soltar archivos.** Un archivo soltado en la zona del primer paso se elige como entrega inicial. Las casillas de petición y ampliación reciben el archivo que se les suelta, como cualquier casilla, y la de referencia admite texto arrastrado. En cualquier otro sitio la página lo impide: el navegador abriría el archivo en lugar de la página.
- **Sin JavaScript solo se ve el aviso.** La plantilla oculta la cabecera y los pasos, cuyos rótulos escribe el guion, y este los muestra al arrancar. Sin guion no quedan controles sin nombre: solo el aviso, en los siete idiomas.
- **Si el navegador no puede ejecutar el guion, lo dice.** Con JavaScript activado pero un guion que no arranca (sintaxis posterior a la que entiende el navegador, o sin `TextDecoder`, que las bibliotecas usan al cargarse), `noscript` no sale y la página quedaba en blanco. La plantilla lleva escrito otro aviso, `#cannot-run`, en los siete idiomas: pide un navegador reciente o la línea de órdenes. Una regla de la hoja lo oculta cuando el guion marca la página como lista (`html[data-ready]`) y otra cuando lo que se ve es `noscript` (`noscript:has(p)`). Va detrás del guion en el documento: en una carga normal no existe hasta que la página ya está lista, así que no parpadea ni lo lee un lector de pantalla, y no es una región viva. Un navegador sin `:has` y con JavaScript desactivado enseña los dos avisos.
- **Lo que se ve sale del estado.** El idioma, los archivos, la referencia escrita, el resultado y si los mensajes revelados están a la vista viven en el estado de la página (`web/app.mjs` y `web/session.mjs`); las vistas (`web/view.mjs`) pintan lo que reciben y no guardan nada en el DOM. Por eso cambiar de idioma traduce lo que hay en pantalla sin volver a ocultar los mensajes que se pidió ver; un veredicto nuevo sí empieza con ellos ocultos.
- **«No válido» es un veredicto.** Solo se pinta para los códigos que dicen algo de lo aportado. Si la comprobación no llegó a hacerse (`E_USAGE`, `E_READ`, `E_SCHEMAS_UNAVAILABLE`, `E_DEPENDENCIES`, `E_INTERNAL`) la página dice «No se pudo comprobar». La clasificación es `isVerdict` de `errors.mjs` y tiene una entrada obligatoria por código: uno nuevo sin clasificar no supera `typecheck`.
- **Sin red.** Estilo y guion van en línea. La política de contenido (`default-src 'none'`, `connect-src 'none'`, y un único guion y un único estilo admitidos por su resumen SHA-256) impide cargar o enviar nada. No usa `fetch`, `XMLHttpRequest`, `WebSocket`, almacenamiento web ni `eval`. Las únicas direcciones que quedan en el archivo son cuatro constantes de `zod` (dependencia de la biblioteca SD-JWT) que nada solicita; la prueba fija esa lista.
- **Solo texto.** El contenido de un archivo se pinta con `textContent`, nunca como HTML, y los caracteres de control, invisibles y bidireccionales se muestran por su nombre `U+XXXX`, con la misma lista que la línea de órdenes (`segments` de `display.mjs`). Cada nombre va en un elemento propio, con borde y aislado de la dirección del texto, para que no se confunda con un mensaje que lleve escritas esas mismas letras; al leerlo o copiarlo da lo mismo que la línea de órdenes. El alias y el mensaje se leen en la dirección de su propio texto (`unicode-bidi: plaintext`). Alias y texto no se pintan hasta pedirlo.
- **Reproducible.** Con las mismas fuentes y el mismo `package-lock.json` salen los mismos bytes; la prueba construye dos veces y compara. La release publica el archivo y su huella en `SHA256SUMS`.
- **Siete idiomas.** Castellano, inglés, catalán, valenciano, euskera, gallego y aranés, los de la aplicación y con su terminología (`ui/src/i18n/`). Hay un catálogo por idioma en `web/texts/` con las mismas claves. La página se abre en el primero que prefiera el navegador (`navigator.languages`; castellano si no hay ninguno), lo declara en `<html lang>` y se cambia con el selector de la cabecera, que también traduce el veredicto que haya en pantalla y deja a la vista los mensajes que ya se hubieran pedido ver. No guarda la elección: no usa almacenamiento. El aviso para quien no tiene JavaScript va en los siete. Las traducciones no las ha revisado un hablante nativo; euskera y aranés son las que más lo necesitan.

Las pruebas de la página (`web/test/html.test.mjs` y los temas que importa) son de dos clases. `session.mjs`, `shown.mjs`, `texts.mjs`, `view.mjs` y `view-rules.mjs` prueban el estado, los catálogos y las vistas sin página: el marcado de un resultado y de un rechazo se compara entero. `browser.mjs`, `direction.mjs`, `drops.mjs`, `language.mjs`, `leaving.mjs` y `state.mjs` abren la página construida en jsdom, con el WebCrypto de Node; una comprobación descartada se da por terminada cuando la página queda sin operaciones de WebCrypto ni lecturas en curso, no tras un tiempo fijo. Exigen, para los ejemplos de `examples/interop/` e `interop-v2/` y para variantes manipuladas o mal combinadas, el mismo resultado que `cli.mjs`: formato, referencia, cotejo y líneas, o el mismo código y archivo. Comprueban también que un cambio de entrada borra el veredicto, que una comprobación descartada no llega a pintarse, que mostrar u ocultar los mensajes sobrevive a un cambio de idioma y conserva el foco, qué códigos se pintan como «No válido», la paridad de claves y marcadores entre idiomas y el idioma inicial.

jsdom no aplica la política de contenido. Eso se ha comprobado el 2026-12-23 en macOS con la página construida abierta desde `file://`, sin interfaz y dirigida por el protocolo de depuración, en Chrome 159 y Firefox 162: la política bloquea un guion inyectado y una conexión, una entrega v2 real de `examples/interop-v2/` da «Válido», la cadena v2 completa con referencia coincide, una ampliación que no responde a la petición se rechaza con `E_REQUEST_MISMATCH` en el archivo 3, elegir otro archivo borra el veredicto, «Empezar de nuevo» durante una comprobación no deja llegar el suyo y el selector cambia de idioma. No se ha probado en Safari, en Windows o Linux, en un móvil real ni con un lector de pantalla. La lectura de códigos QR con la cámara queda fuera: `BarcodeDetector` entrega el contenido como texto y las tramas son binarias ([decisión 0022](../docs/decisions/0022-verificador-en-una-pagina.md)).

## Códigos de error

Con salida 1, stderr contiene una sola línea de texto fijo con un código estable y, si procede, el archivo responsable según su orden en la línea de órdenes (1 inicial, 2 petición, 3 ampliación):

```text
No se pudo verificar (E_OUTER_SIGNATURE, archivo 2). No se muestra contenido.
```

La línea nunca incluye contenido de los archivos, argumentos, rutas ni mensajes de las bibliotecas. Se informa del primer fallo encontrado.

| Código | Significado |
| --- | --- |
| `E_READ` | El archivo no existe, no es un archivo regular (directorio, enlace simbólico, dispositivo) o no se pudo leer. Un enlace simbólico no se sigue en ninguna plataforma, apunte a lo que apunte. |
| `E_SIZE` | Archivo vacío o mayor de 12 MiB, petición mayor de 4096 bytes, o presentación o recibo por encima de su límite. |
| `E_ENCODING` | Marca BOM inicial o bytes que no son UTF-8 válido. |
| `E_JSON` | No es JSON estricto: sintaxis, comentarios, claves duplicadas, números no enteros, Unicode mal formado o más de 12 listas y objetos anidados (el mismo límite que el núcleo Rust, comprobado antes de analizar). |
| `E_SCHEMA` | El sobre no cumple el esquema de su versión (campo ausente, sobrante o con formato o versión no admitidos), es una petición que no es v1, o es un sobre v2 cuya entrega declara otra versión. Esa versión se lee, antes de verificar la firma, con las reglas de cualquier documento; una entrega que no las cumple no declara nada y la rechaza el paso de la firma con su código. |
| `E_KIND` | Tipo de sobre inesperado para su posición (inicial, petición, ampliación) o distinto del tipo firmado. |
| `E_KEY` | La clave pública del sobre inicial no es un punto P-256 válido en codificación canónica. |
| `E_OUTER_SIGNATURE` | Firma exterior (entrega): JWS malformada, cabecera o tipo no admitidos, o firma que la clave no verifica. |
| `E_RECEIPT_SIGNATURE` | Firma interior (recibo): JWS malformada, cabecera o tipo no admitidos, o firma que la clave no verifica. |
| `E_PROFILE` | Contenido con firma válida (entrega o recibo) que no cumple el perfil de la versión del sobre: campos, versión distinta o, en el formato 2, un tamaño de recibo que no es 16, 32, 64, 128 o 256. |
| `E_RECEIPT_ID` | La referencia declarada en la entrega no es el resumen del recibo que contiene. |
| `E_SD_JWT` | Presentación SD-JWT malformada o rechazada por la biblioteca, por ejemplo una revelación que no corresponde a ningún resumen firmado. |
| `E_DISCLOSURE` | Revelación malformada, repetida, de más de 32 KiB una vez codificada, con sal no admitida (base64url canónico de 16 a 64 bytes) o texto no admitido (más de 8 KiB en bytes, sin nada visible, o con retorno de carro o carácter nulo), o distinta de lo que reconstruye la biblioteca en su posición. |
| `E_POSITION` | Posiciones declaradas desordenadas, fuera de rango o distintas de las reveladas (incluida una posición de relleno); o petición sobre una posición que ya estaba revelada. |
| `E_CHAIN` | La petición o la ampliación pertenecen a otro recibo que el del archivo inicial. |
| `E_REQUEST_MISMATCH` | La ampliación no responde a esa petición: identificador distinto o posición distinta de la solicitada. |
| `E_RECEIPT_MISMATCH` | La referencia del recibo no coincide con la indicada en `--receipt-id`. |
| `E_SCHEMAS_UNAVAILABLE` | No se pudieron cargar los esquemas de `schemas/`: conserva esa carpeta junto a `verify/`. |
| `E_DEPENDENCIES` | Faltan las dependencias: ejecuta `npm --prefix verify ci --ignore-scripts`. |
| `E_INTERNAL` | Fallo inesperado del verificador o de una biblioteca; no es un resultado de verificación. |

Como módulo, `verifyChain` (de `verify.mjs` en Node, o de `createVerifier(validadores)` en cualquier entorno) rechaza con `VerifyError`, cuyas propiedades `code` y `file` llevan esos mismos valores; `E_USAGE` indica que se aportó solo uno de los dos archivos del par petición/ampliación (en la línea de órdenes, los errores de uso salen con 2). El error original de una biblioteca queda en `cause` y no debe mostrarse: puede contener valores de los archivos. `isVerdict(code)` distingue los códigos que son un veredicto sobre lo aportado de los que indican que la comprobación no llegó a hacerse (`E_USAGE`, `E_READ`, `E_SCHEMAS_UNAVAILABLE`, `E_DEPENDENCIES` y `E_INTERNAL`).

`input.mjs` consulta la ruta con `lstat`, sin seguirla, y solo abre un archivo regular. Donde el sistema ofrece `O_NOFOLLOW` (Linux y macOS) la apertura tampoco sigue un enlace que sustituya al archivo entre la consulta y la apertura; Windows no tiene ese indicador y ahí queda esa ventana, que exige a un atacante poder escribir en la carpeta mientras se ejecuta la orden. La prueba del enlace simbólico se ejecuta en las tres plataformas (en Windows se omite si el sistema no deja crear enlaces); no se ha ejecutado en Windows en este cambio.

## Estructura

Cada módulo tiene un solo propósito. El núcleo no depende del entorno: ningún módulo suyo importa `node:*` ni usa globales de Node o del DOM, y una prueba (`test/boundary.mjs`) lo exige. Los adaptadores de Node son cuatro: `verify.mjs` (entrada como biblioteca), `cli.mjs` (línea de órdenes), `input.mjs` (archivos) y `schemas.mjs` (contratos). El adaptador de navegador es `web/`.

| Módulo | Contenido |
| --- | --- |
| `chain.mjs` | Núcleo: `createVerifier(validadores)` devuelve `verifyChain` y `readDocument`; orquesta la cadena inicial/petición/ampliación. |
| `contracts.mjs` | Nombres de los contratos y forma de un validador: lo que el núcleo espera que le inyecten. |
| `delivery.mjs` | Comprobación de una entrega: orden de firma exterior, recibo, perfil, revelaciones y posiciones. |
| `jws.mjs` | Verificación de una JWS compacta con `jose` y lectura de su contenido. |
| `receipt.mjs` | Perfil del recibo: partes de la presentación, nombres de posición, resúmenes y posiciones declaradas. |
| `disclosures.mjs` | Revelaciones, verificación SD-JWT con `@sd-jwt/core` y líneas resultantes. |
| `document.mjs` | Lectura estricta de JSON y validación contra el contrato de su versión (`readDocument`). |
| `encoding.mjs` | Base64url canónico, UTF-8 y resumen SHA-256 con WebCrypto. |
| `display.mjs` | Texto tal como se enseña: los caracteres que alterarían lo que se lee, por su nombre `U+XXXX`. |
| `report.mjs` | Informe JSON que imprime la línea de órdenes. |
| `guards.mjs` | Guarda de tipo de un objeto JSON aún sin validar. |
| `limits.mjs` | Única fuente de límites y tamaños. |
| `errors.mjs` | Códigos y su clasificación (`isVerdict`), `VerifyError`, atribución de un fallo a su archivo y `diagnosis`, lo que se comunica de un fallo. |
| `files.mjs` | Lectura de los archivos de una cadena con la regla común a los dos entornos (`readChainFiles`) y tope de tamaño de un archivo. |
| `types.mjs` | Tipos de datos en JSDoc, derivados de los contratos de `schemas/`; no contiene código. |
| `verify.mjs` | Node: API pública (`verifyChain`, `readDocument`, `VerifyError`, `CODES`, `isVerdict`, `MAX_FILE`) con los contratos de `schemas/`. |
| `schemas.mjs` | Node: carga perezosa y compilación de los contratos de `schemas/`. |
| `input.mjs` | Node: lectura acotada de un archivo regular de la línea de órdenes, sin seguir enlaces. |
| `cli.mjs` | Node: opciones, impresión del informe y línea de error. |
| `web/` | Navegador: `app.mjs` (entrada y pintado), `session.mjs` (estado: qué comprobación está vigente y si se ven los mensajes), `view.mjs` y `dom.mjs` (vistas), `texts.mjs` y `texts/` (idiomas), `page.html` y `style.css`. |

## Comprobar la herramienta

```sh
npm --prefix verify test          # todo: núcleo, línea de órdenes y página
npm --prefix verify run test:core # solo núcleo y línea de órdenes
npm --prefix verify run typecheck
npm --prefix verify audit
npm --prefix verify outdated
```

`typecheck` comprueba los tipos JSDoc de los módulos con `checkJs` y `strict` (`verify/tsconfig.json`) y, con las bibliotecas del DOM, los de la página (`verify/web/tsconfig.json`). Usa el TypeScript del entorno completo, así que necesita `npm ci` en la raíz; el verificador no lo instala ni lo necesita para ejecutarse. Lo mismo vale para `test`, porque las pruebas de la página la construyen con Vite y la abren en jsdom: si falta ese entorno, `test` lo dice y termina sin ejecutar nada. Con solo `npm --prefix verify ci`, la orden es `test:core`, que no necesita nada más. El informe de `node --test` dice cuántas pruebas se han ejecutado: esta guía no repite la cifra.

Las pruebas del núcleo y de la línea de órdenes (`verify.test.mjs`, con un tema por archivo en `test/`) cubren la frontera del núcleo y la inyección de contratos, los cinco contratos originales, los ejemplos y emisiones nuevas del formato 2 (cubo completo, señuelos de la biblioteca, tamaño de archivo independiente del tamaño real, mezcla de versiones), casos nuevos con claves efímeras, firmas interior/exterior, perfil con firmas nuevas válidas, discrepancias de contexto, JSON estricto y la salida del CLI: mensajes exactos de stderr, errores de uso, escapado para terminal, enlaces simbólicos y ausencia de esquemas o dependencias. Cada regla de rechazo tiene un caso con firmas válidas que solo se separa de una entrega correcta por esa regla, y afirma su código y su archivo: `test/disclosures.mjs` (texto y sal de una revelación, revelación sellada en otra posición, base64url canónico de cada parte), `test/limits.mjs` (cada límite de tamaño en su frontera) y `test/defense.mjs`, que inyecta al núcleo un contrato que lo admite todo para probar las reglas que el contrato también expresa. El criterio de cierre no es esa lista sino la mutación de todos los módulos ([decisión 0050](../docs/decisions/0050-verify-se-cierra-por-mutacion.md)): cambiar una línea hace fallar una prueba, o consta por qué ninguna puede fallar. `test/dependencies.mjs` exige que `verify/package-lock.json` y el `package-lock.json` de la raíz, con el que se construye la página, instalen los mismos paquetes (versión e integridad) para las bibliotecas del verificador y todo lo que arrastran. El intercambio de desarrollo también comprueba emisiones Rust nuevas con este módulo. La ejecución sin red se ha contrastado en contenedor Linux ARM64; no es una auditoría externa ni una prueba nativa de Windows.
