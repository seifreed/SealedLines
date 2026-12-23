# 0013 · Intercambio sin archivos mediante códigos QR animados

2026-12-23. Se añade, junto al intercambio por archivo, la posibilidad de pasar la primera entrega, la petición y la ampliación de una pantalla a la cámara de otro equipo. El formato de trama está en [INTERCAMBIO §7](../INTERCAMBIO.md).

## Motivo

El intercambio por archivo obliga a buscar un canal (memoria USB, mensajería) que deja copias y metadatos fuera del control de las personas. Cuando fuente y receptor están en la misma sala, la pantalla y la cámara bastan, sin red ni soporte intermedio, y se mantiene la regla de que las aplicaciones solo intercambian datos mediante una acción consciente.

## Decisiones

- **Mismos bytes, otro transporte.** Las tramas llevan los bytes exactos del archivo `.slines` ya autorizado. No hay tipos de archivo, firmas ni estados nuevos, y no cambia el formato v1 ni sus ejemplos. Lo recompuesto entra por la misma función del controlador que un archivo elegido en el diálogo (`open_exchange`): mismo verificador, mismo resumen previo sin contenido, misma confirmación y misma transacción.
- **Ciclo simple con índice, sin código fuente (fountain).** Cada trama lleva versión, total, índice, longitud y la huella SHA-256 del conjunto; el emisor repite en bucle y el lector acepta tramas repetidas, desordenadas o perdidas. Se valoró `raptorq` 2.0.2: evita esperar una vuelta completa por una trama perdida, pero añade una dependencia y un formato más difícil de especificar y auditar. Con los tamaños reales (una petición ocupa 1 trama; la entrega de ejemplo, 8; el máximo, 256) una segunda vuelta cuesta segundos. Si el uso real mostrara lecturas lentas en envíos largos, se añadiría como versión 2 de trama.
- **Huella completa en cada trama.** Cualquier trama identifica su envío, de modo que la lectura puede empezar en cualquier punto del ciclo y nunca mezcla dos envíos. Cuesta 32 bytes por trama. La huella usa el SHA-256 de la biblioteca SD-JWT ya presente; detecta errores de transporte y no se presenta como autenticación.
- **Límites estrictos.** 192 bytes por trozo, 256 tramas y 48 KiB por envío. El tamaño de trama se eligió para un código de versión 11 con corrección M (61 módulos), legible con una cámara de portátil a baja resolución. Una salida mayor se rechaza antes de reservarla (`QR_TOO_LARGE`) y sigue disponible por archivo.
- **Generación en Rust con `qrcode` 0.15.0.** El núcleo entrega a la interfaz la matriz de cada trama (bits en base64) y React la dibuja como un único trazado SVG. Se prefirió la matriz al SVG generado en Rust para no inyectar marcado y mantener la interfaz sin HTML procedente del núcleo. Se compila sin las funciones de imagen de la biblioteca.
- **Lectura en Rust con `rqrr` 0.11.0.** La interfaz captura la cámara con `getUserMedia`, reduce cada imagen a un máximo de 800 píxeles de lado y a un byte de luminancia por píxel, y la envía al núcleo, que localiza y decodifica los códigos. Alternativas descartadas: `jsQR` (sin versiones desde 2021), `zxing-wasm` (exige permitir WebAssembly en la política de contenido), `BarcodeDetector` (ausente en WKWebView y WebKitGTK) y `rxing` (port completo de ZXing, mucho mayor de lo necesario). Decodificar en el núcleo mantiene una sola implementación probada sin ventana y ninguna biblioteca nueva en la vista web. `rqrr` se usa sin su integración con `image`; un fallo interno del decodificador con una imagen hostil se contiene y se trata como «sin código».
- **Imágenes por la acción existente.** Las imágenes viajan en `dispatch` como `scan_frame` con la luminancia en base64, en lugar de un comando Tauri nuevo con cuerpo binario. Es menos eficiente (unos cientos de KiB por imagen) pero conserva una única puerta de entrada, con su autorización de ventana, su candado y su revocación, y no amplía las capacidades. Estas imágenes no cuentan como actividad de la persona: no aplazan el bloqueo por inactividad.
- **Salida reservada, no escrita.** Mostrar como códigos compromete la decisión igual que guardar un archivo: la salida se reserva en el almacén y cuenta en el acumulado. No se marca como escrita porque no hay archivo. Repetirla, por códigos o por archivo, usa los mismos bytes sin volver a firmar.
- **Cámara solo con el lector abierto.** El adaptador instala un gestor de permisos de la vista web que concede la cámara únicamente mientras la pantalla que decide el núcleo es el lector y el almacén está abierto, y deniega todo lo demás (micrófono, captura de pantalla, ubicación, notificaciones). Antes no había gestor y en macOS la vista concedía captura por omisión. La interfaz detiene la cámara al completar, cancelar, cambiar de pantalla, bloquear y cubrir la vista por pérdida de foco; el núcleo descarta el lector en esos mismos casos, de modo que una imagen tardía se rechaza.
- **Por plataforma.** macOS: `NSCameraUsageDescription` en `src-tauri/Info.plist` y el derecho `com.apple.security.device.camera` en `Entitlements.plist`; el sistema pregunta la primera vez. Windows: WebView2 consulta al gestor, sin diálogo web adicional; rigen los ajustes de privacidad de cámara de Windows. Linux: WebKitGTK trae desactivada la captura de medios y el adaptador la activa al arrancar (`enable-media-stream`), por lo que `webkit2gtk` pasa a ser dependencia directa en Linux con la versión que ya usa Tauri; la captura real depende de los complementos GStreamer o PipeWire instalados. No se añaden dependencias de paquete nuevas: sin cámara, la aplicación lo explica y ofrece el archivo.
- **Movimiento.** Cada código permanece 300 ms. Con `prefers-reduced-motion`, o a petición, el avance es manual con botones accesibles por teclado.

## Qué ve un observador de la pantalla

Exactamente el contenido del archivo de intercambio y la cabecera de transporte:

- Primera entrega o ampliación: clave pública, recibo firmado (número de posiciones y un resumen por posición), las posiciones autorizadas con su alias y texto, y la firma exterior.
- Petición: referencia del recibo, identificador de la petición y posición pedida.
- Cabecera: tamaño del archivo, número de tramas y la huella SHA-256 del propio archivo.

No ve el texto ni el alias de posiciones privadas, sales, claves privadas, la etiqueta local del destinatario, rutas ni nada del almacén. Quien grabe todo el ciclo obtiene una copia equivalente al archivo y puede verificarla o reenviarla; quien vea algunas tramas obtiene fragmentos de ese archivo. Es el mismo riesgo que interceptar el archivo, trasladado a la línea de visión: la interfaz lo advierte junto a los códigos y la guía pide comprobar quién tiene delante la pantalla. Al perder el foco la ventana, los códigos dejan de mostrarse.

En el lado receptor, la cámara ve el entorno de la persona. Esas imágenes solo existen en memoria durante su análisis, no se guardan, no se registran y no salen del proceso.

## Consecuencias

- Dos dependencias Rust nuevas (`qrcode`, `rqrr`) y sus transitivas (`g2p`, `g2gen`, `g2poly`, `lru`); una dependencia directa en Linux que ya estaba en el árbol (`webkit2gtk`). Ninguna dependencia nueva en la vista web.
- El almacén puede contener salidas que nunca se escribieron en disco; la interfaz las muestra como pendientes y permite repetirlas por cualquiera de los dos medios.
- La política de contenido no cambia. El gestor de permisos es más estricto que el comportamiento anterior.
- Un cambio incompatible de las tramas exige otro número de versión; el lector v1 rechaza versiones desconocidas con un código estable.

## Pruebas

Sin ventana, en `crates/protocol`: ida y vuelta en todos los límites de tamaño y con los ejemplos de `examples/interop/` (solo lectura); duplicados, desorden y pérdidas entre vueltas; mezcla de dos envíos; versión desconocida y catorce formas de trama mal formada; corrupción detectada por la huella; cada trama convertida en código, dibujada como imagen de luminancia a varias escalas y leída de nuevo por el decodificador; imágenes sin códigos, con forma inválida o con un código ajeno. En el controlador: intercambio completo entre los dos modos solo con códigos, sin diálogos ni archivos, con el mismo resumen previo y la misma verificación; una copia alterada que llega completa por la cámara se rechaza sin tocar el expediente; el lector se cierra al cancelar, bloquear, por inactividad y ante cualquier otra acción; una salida demasiado grande no se reserva; el registro no anota imágenes ni identificadores. En la interfaz (jsdom, con cámara simulada): ciclo y avance manual, movimiento reducido, botones de cada flujo, imagen reducida enviada al núcleo, cámara detenida en cada salida, y mensajes cuando no hay cámara o se deniega.

## Pendiente de verificación manual

No se ha podido ejercitar aquí una cámara real. Queda por comprobar en cada plataforma: el aviso de permiso del sistema y su denegación; que `getUserMedia` y el vídeo funcionan con la política de contenido actual en WKWebView, WebView2 y WebKitGTK; la lectura real entre dos equipos con distintas cámaras, brillo, distancia y reflejos, y el tiempo de una entrega de varias decenas de tramas; el indicador de cámara del sistema apagándose en cada salida; y, en Linux, qué paquetes multimedia hacen falta en una instalación limpia.
