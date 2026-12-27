# Verificación manual de uso real

Lista de comprobación para una persona delante de un equipo con Windows, GNU/Linux o macOS, en la sección 10, de un iPhone, y en la 11, de un teléfono Android. Cubre lo que la integración continua no puede ver: la CI compila, prueba y empaqueta, pero no abre la ventana, no usa una cámara y no instala el paquete en un escritorio.

**Este documento no contiene resultados.** Ejecuciones registradas hasta hoy: ninguna. Cada ejecución se añade al final copiando la hoja de registro. Una casilla solo se marca si se ha visto en pantalla en esa ejecución; lo que no se pudo probar se anota como «no probado», con el motivo.

Usa solo material ficticio: la conversación de `examples/whatsapp/android.txt` (tres mensajes y un aviso del sistema) y frases inventadas para la prueba. Para el intercambio hacen falta dos equipos, o dos cuentas de usuario; para el intercambio por códigos, dos equipos y una cámara.

## Hoja de registro

Una por equipo y ejecución.

```text
Fecha:
Quién lo ejecuta (iniciales o alias):
Sistema, versión y arquitectura (p. ej. Windows 11 24H2 x64):
Equipo (marca y modelo) y cámara (integrada o externa, modelo):
Entorno de escritorio y servidor gráfico (solo Linux; p. ej. GNOME 48, Wayland):
Versión de SealedLines:
Origen del paquete (release y nombre del archivo, o compilado desde el código):
SHA-256 del paquete y si coincide con SHA256SUMS (sí/no/no aplica):
Equipo recién instalado o cuenta nueva, sin almacenes anteriores (sí/no):
Conexión de red durante la prueba (desconectada/conectada):
```

En cada casilla: `[x]` visto, `[ ]` no probado, `[!]` falla. En «Resultado» va lo observado cuando difiere de lo esperado, y el motivo de lo no probado.

## 1. Instalación

Común:

- [ ] La huella SHA-256 del paquete descargado coincide con la de `SHA256SUMS`. Resultado:
- [ ] El paquete se instala sin privilegios o herramientas distintos de los que pide el propio instalador. Resultado:
- [ ] La instalación termina **sin conexión de red** (cable y wifi desconectados). Resultado:
- [ ] La aplicación aparece en el menú o lanzador del sistema con su nombre e icono. Resultado:

Windows (instalador NSIS):

- [ ] Aviso de SmartScreen anotado tal cual aparece (el instalador no lleva firma de distribución). Resultado:
- [ ] WebView2 se instala desde el propio instalador, sin descarga. Resultado:
- [ ] La desinstalación desde «Aplicaciones instaladas» funciona. Anotar si quedan los almacenes en la carpeta de datos. Resultado:

GNU/Linux (paquete deb):

- [ ] `sudo apt install ./SealedLines_*.deb` resuelve las dependencias, incluidos `xdg-desktop-portal` y `xdg-desktop-portal-gtk`. Resultado:
- [ ] `apt remove` desinstala. Anotar si quedan los almacenes en la carpeta de datos. Resultado:

macOS (DMG):

- [ ] Aviso de Gatekeeper anotado tal cual aparece (la aplicación no está notarizada) y pasos exactos que hicieron falta para abrirla. Resultado:
- [ ] `codesign --verify --deep --strict` sobre la aplicación instalada no informa de errores. Resultado:

## 2. Primer arranque

- [ ] La ventana se abre y muestra la pantalla inicial en castellano, con las opciones de preparar una entrega, comprobar una entrega y probar con una conversación ficticia. Resultado:
- [ ] **Probar con una conversación ficticia** se recorre entero: pedir el 02, denegar, pedir otra vez, autorizar, comprobar una copia modificada, intentar continuar con otro recibo, ver qué conoce el destinatario y salir. Resultado:
- [ ] Con la red desconectada todo lo anterior funciona igual. Resultado:
- [ ] Con la red conectada y un monitor de conexiones del sistema abierto, la aplicación no abre ninguna conexión durante el recorrido. Herramienta usada y resultado:
- [ ] «Ampliar al 200 %» y «Volver al 100 %» cambian el tamaño y la ventana sigue siendo utilizable. Resultado:
- [ ] El recorrido del ejemplo se completa solo con teclado (Tab, Mayús+Tab, espacio, Intro, Escape) y el foco se ve siempre. Resultado:
- [ ] Con el lector de pantalla del sistema (Narrador, Orca o VoiceOver) se anuncian los botones y los estados «Mensaje privado», autorizado y nuevo. Lector usado y resultado:

## 3. Crear el almacén e importar

- [ ] **Preparar una entrega** pide crear el almacén; una frase de menos de 15 caracteres se rechaza con una explicación. Resultado:
- [ ] El almacén se crea con una frase válida repetida. Resultado:
- [ ] **Importar conversación** abre el selector de archivos nativo del sistema. Resultado:
- [ ] `examples/whatsapp/android.txt` se importa: tres mensajes y el aviso del sistema como barrera. Resultado:
- [ ] Un archivo que no es una exportación (por ejemplo `examples/whatsapp/no-reconocido.txt`) se rechaza con una explicación, sin guardar nada. Resultado:
- [ ] `examples/whatsapp/fecha-ambigua.txt` hace que la aplicación pregunte por el orden de día y mes en lugar de adivinarlo. Resultado:
- [ ] El archivo original no ha cambiado (misma huella SHA-256 antes y después). Resultado:

Linux, además:

- [ ] El selector de archivos aparece a través del portal en el escritorio usado. Resultado:
- [ ] En una sesión sin systemd-logind, la aplicación no permite desbloquear y lo explica. Resultado o «no probado»:

## 4. Emitir una entrega

- [ ] Al elegir el tramo de tres mensajes, ninguna posición viene marcada para compartir. Resultado:
- [ ] Con solo el 03 marcado, **Ver como destinatario** muestra el 03 y dos huecos «Mensaje privado». Resultado:
- [ ] El informe de exposición indica cuántos mensajes quedan privados. Resultado:
- [ ] La vista previa caduca a los dos minutos y obliga a revisarla de nuevo. Resultado:
- [ ] El diálogo nativo de guardar escribe `entrega.slines` en la carpeta elegida. Resultado:
- [ ] Guardar sobre un archivo que ya existe no lo sustituye. Resultado:
- [ ] `node verify/cli.mjs entrega.slines` (SealedLines Verify, en cualquier equipo) acepta el archivo y enumera una posición revelada y el resto privadas. Resultado:
- [ ] Formato emitido según Verify (`"format": 1` o `2`) y, si es 2, número de posiciones del recibo. Resultado:

## 5. Intercambio por archivo

Con un segundo equipo, o una segunda cuenta, en **Comprobar una entrega**. Anotar el sistema del segundo equipo: cada pareja emisor → receptor cuenta por separado.

- [ ] El visor crea su propio almacén y abre `entrega.slines`; antes de guardarla muestra solo un resumen sin cuerpos. Resultado:
- [ ] Tras confirmar, muestra el 03 y los huecos, con el cotejo «pendiente». Resultado:
- [ ] Pegar el identificador completo leído en el equipo de la fuente y pulsar **Cotejar** lo marca como coincidente. Resultado:
- [ ] Un identificador con un carácter cambiado se marca como discrepancia y bloquea peticiones y ampliaciones. Resultado:
- [ ] **Pedir el anterior** sobre el 03 guarda `solicitud.slines`. Resultado:
- [ ] La fuente abre la petición y ve el 02 como nuevo, el 03 como ya autorizado y el 01 como privado. Resultado:
- [ ] **Denegar sin respuesta** no genera ningún archivo. Resultado:
- [ ] Autorizar solo el 02 guarda `ampliacion.slines`. Resultado:
- [ ] El visor incorpora la ampliación: resalta el 02, conserva el 03 y el 01 sigue privado. El identificador del recibo no ha cambiado. Resultado:
- [ ] Abrir otra vez la misma ampliación responde «Ya se había comprobado» y no cambia nada. Resultado:
- [ ] Una copia de `entrega.slines` con un carácter cambiado en un editor de texto se rechaza y la lectura anterior se conserva. Resultado:
- [ ] Cerrar y volver a abrir la aplicación en ambos equipos conserva expedientes, petición y lectura. Resultado:

Pareja probada (sistema de la fuente → sistema del visor):

## 6. Intercambio por códigos con cámara real

Dos equipos físicos, uno frente al otro. Anotar distancia aproximada, brillo de pantalla e iluminación de la sala.

- [ ] **Mostrar como códigos** en la revisión previa muestra los códigos en bucle. Número de códigos de la entrega de prueba:
- [ ] **Leer con la cámara** en el otro equipo: el sistema pide permiso de cámara la primera vez. Texto del aviso:
- [ ] El contador «Tramas recibidas: n de m» avanza hasta completarse. Tiempo hasta completar:
- [ ] Aparece el mismo resumen que al abrir el archivo y nada se guarda hasta confirmar. Resultado:
- [ ] La petición (un solo código) y la ampliación también pasan por cámara, en sentido contrario. Resultado:
- [ ] **Avance manual, sin animación** permite pasar los códigos uno a uno y la lectura se completa. Resultado:
- [ ] Un código QR cualquiera que no es de SealedLines se ignora con un aviso y la lectura continúa. Resultado:
- [ ] Al cancelar, cambiar de pantalla, bloquear o quitar el foco a la ventana, el indicador de cámara del equipo se apaga. Resultado:
- [ ] Con el permiso de cámara denegado en el sistema, la aplicación lo explica y ofrece abrir un archivo. Resultado:
- [ ] En el emisor, la salida queda en **Salidas de este dispositivo** como «Pendiente de reintento» y se puede guardar como archivo. Resultado:
- [ ] Al quitar el foco a la ventana del emisor, los códigos dejan de mostrarse. Resultado:

Linux, además:

- [ ] La cámara funciona con los componentes multimedia instalados (anotar si se usa PipeWire o GStreamer y los paquetes que hubo que añadir). Resultado:

Pareja probada (sistema que muestra → sistema que lee):

## 7. Bloqueo

- [ ] **Bloquear** cierra el almacén y pide la frase para volver. Resultado:
- [ ] Una frase incorrecta no abre y no altera el almacén. Resultado:
- [ ] Tras cinco minutos sin tocar la aplicación, se bloquea sola. Resultado:
- [ ] Al bloquear la sesión del sistema y volver, la aplicación está bloqueada. Resultado:
- [ ] Al suspender el equipo (cerrar la tapa) y reanudar, la aplicación está bloqueada. Resultado:
- [ ] Al quitar el foco a la ventana, el contenido de los mensajes deja de verse. Resultado:
- [ ] Con el diálogo de guardar una entrega abierto, bloquear la sesión del sistema: al volver la aplicación está bloqueada aunque el diálogo siga abierto, y elegir entonces un destino no escribe ningún archivo. Resultado:
- [ ] Con el diálogo de elegir una conversación abierto, dejar pasar cinco minutos: la aplicación se bloquea sola y lo elegido después no se importa. Resultado:
- [ ] Con un diálogo abierto, en los sistemas que dejan pulsar en la ventana (Linux y Windows), **Bloquear** responde al momento. Resultado:
- [ ] Repetir la exportación de una petición propone `solicitud.slines` y la de una ampliación `ampliacion.slines`; con la interfaz en inglés, `request.slines` y `extension.slines`. Resultado:

### 7.1 Linux: la sesión que se vigila (GNOME y KDE)

Sin vigilancia de sesión la aplicación no abre ningún almacén (dice que no hay vigilancia de bloqueo del sistema). En Linux la sesión se busca en logind por tres vías (decisión 0036) y hay que comprobar las dos formas de lanzar la aplicación en **cada** escritorio, porque no llegan por la misma vía. Repite este bloque en GNOME (Wayland) y en KDE Plasma; anota distribución, versión de systemd (`systemctl --version`) y escritorio.

Preparación, en una terminal del escritorio:

```sh
mkdir -p "$HOME/sealedlines-registro"
loginctl show-user "$USER" -p Display     # sesión gráfica: anota su número
echo "$XDG_SESSION_ID"                    # sesión de esta terminal
```

**A. Desde el menú de aplicaciones.** El menú no hereda variables de la terminal, así que el registro se activa para la sesión de usuario y se retira al terminar:

```sh
systemctl --user set-environment SEALEDLINES_LOG_DIR="$HOME/sealedlines-registro" SEALEDLINES_LOG_LEVEL=info
# Cierra sesión y vuelve a entrar si el menú no lo recoge; abre SealedLines desde el menú.
grep -h '"session\.' "$HOME"/sealedlines-registro/*.jsonl | tail -5
cat /proc/"$(pgrep -x -i sealedlines | head -1)"/cgroup   # debe estar bajo user@UID.service, no en session-N.scope
systemd-inhibit --list | grep -i sealedlines
```

- [ ] El registro tiene `session.found` con `route` igual a `auto` (o `named` si el escritorio exporta `XDG_SESSION_ID` a las aplicaciones; `display` solo en un logind que no resuelva `auto`) y, después, `session.monitor_ready`. No aparece `session.monitor_failed`. Vía anotada:
- [ ] El proceso está bajo `user@UID.service` (es el caso que fallaba con `GetSessionByPID`). Resultado:
- [ ] `systemd-inhibit --list` enseña una línea de SealedLines con `sleep` y modo `delay`, y no hay `session.sleep_delay_unavailable` en el registro. Resultado:
- [ ] Se puede crear o abrir un almacén. Resultado:
- [ ] Con el almacén abierto, bloquear la pantalla (Super+L en GNOME, Meta+L en KDE) y desbloquear: la aplicación pide la frase y el registro tiene `session.revoked` con `reason` `session_lock`. Resultado:
- [ ] Con el almacén abierto, `systemctl suspend` y reanudar: la aplicación pide la frase; en el registro, `session.revoked` con `reason` `suspend` tiene una hora **anterior** a la suspensión (compárala con `journalctl -b -u systemd-logind | grep -i -E 'suspend|sleep' | tail -3`). Resultado:
- [ ] Con el almacén abierto, cambiar a otra consola (Ctrl+Alt+F3) y volver: la aplicación pide la frase (`reason` `session_inactive`). Resultado:

```sh
systemctl --user unset-environment SEALEDLINES_LOG_DIR SEALEDLINES_LOG_LEVEL
```

**B. Desde una terminal del escritorio** (GNOME Terminal o Konsole). El ejecutable es el que instala el paquete (`dpkg -L sealedlines | grep bin/`):

```sh
SEALEDLINES_LOG_DIR="$HOME/sealedlines-registro" SEALEDLINES_LOG_LEVEL=info sealedlines
```

- [ ] `session.found` con `route` `named` si la terminal tiene `XDG_SESSION_ID`, o `auto` si no. Vía anotada:
- [ ] Bloquear la pantalla revoca igual que en A. Resultado:

**C. Entorno heredado de otra sesión.** Desde una consola de texto (Ctrl+Alt+F3, misma persona) con la sesión gráfica abierta, `XDG_SESSION_ID` nombra la consola, no el escritorio; y con un valor que no existe debe seguirse por la siguiente vía:

```sh
XDG_SESSION_ID=99999 SEALEDLINES_LOG_DIR="$HOME/sealedlines-registro" sealedlines   # desde la terminal del escritorio
```

- [ ] Arranca, `session.found` dice `auto` o `display` y bloquear la pantalla revoca. Resultado:

Si algún paso falla, guarda las líneas `session.*` del registro (no contienen identificadores ni rutas de sesión) y la salida de `loginctl session-status`.

## 8. Borrado de pánico y frase de coacción

Hacer esta sección al final: destruye los almacenes de la prueba.

Frase de coacción:

- [ ] En **Tus expedientes**, **Frase de coacción** pide la frase actual, la nueva y su repetición; se rechaza una igual a la real o de menos de 15 caracteres. Resultado:
- [ ] Guardada la frase, bloquear y desbloquear con la frase **real** abre el almacén con sus expedientes. Resultado:
- [ ] Bloquear y escribir la frase de **coacción**: se abre un almacén vacío, con la misma pantalla que una instalación nueva y sin ningún aviso. Resultado:
- [ ] Después, la frase real ya no abre nada y el otro modo aparece como nunca creado. Resultado:
- [ ] La aplicación no muestra en ningún sitio si hay una frase de coacción guardada. Resultado:

Borrado de pánico (crear antes un almacén nuevo con un expediente):

- [ ] El botón **Borrado de pánico** está en la pantalla inicial, en la de desbloqueo y con el almacén abierto. Resultado:
- [ ] Sin marcar **Entiendo que se borrará para siempre** no se puede borrar; **Volver sin borrar** y Escape cancelan. Resultado:
- [ ] **Borrar solo** este modo deja intacto el almacén del otro modo. Resultado:
- [ ] **Borrar los dos almacenes** vuelve a la pantalla inicial sin ningún mensaje. Resultado:
- [ ] En la carpeta de datos de la aplicación no quedan los archivos del almacén. Ruta inspeccionada y contenido:
- [ ] Los archivos `.slines` exportados y el `.txt` original siguen en su sitio (el borrado no los toca). Resultado:
- [ ] Con el almacén abierto en una segunda ventana o sesión, el borrado avisa de que no pudo completarse en lugar de fingir que terminó. Resultado o «no probado»:
- [ ] Tras ese fallo, el aviso **Hay un borrado de pánico sin completar** sigue a la vista al volver al inicio, elegir modo o bloquear, y se retira al repetir el borrado con la segunda sesión cerrada. Resultado o «no probado»:

## 9. Cierre

- [ ] Se han eliminado los almacenes de prueba, los archivos `.slines` generados y la copia del chat ficticio. Resultado:
- [ ] Incidencias no cubiertas por las casillas (cuelgues, textos cortados, ventanas en blanco, mensajes en otro idioma):

## 10. SealedLines Verify en un iPhone

Lo que el simulador no puede enseñar: la cámara, lo que entregan otras aplicaciones, VoiceOver y los ajustes del sistema. Hace falta un iPhone con la aplicación compilada e instalada desde Xcode con un equipo de desarrollo propio ([BUILD.md](../BUILD.md)), un equipo con SealedLines de escritorio que muestre los códigos y los archivos ficticios de `examples/interop/` y `examples/interop-v2/`. Anota en la hoja de registro el modelo de iPhone, la versión de iOS, la versión de Xcode y si la cuenta de desarrollo es gratuita o de pago.

Instalación y firma:

- [ ] El proyecto compila en Xcode con tu equipo y un identificador propio, sin otros cambios. Avisos o errores de firma:
- [ ] La aplicación se instala y se abre en el iPhone tras confiar en el certificado en Ajustes. Resultado:
- [ ] Al instalarla, iOS no pide ningún permiso; en Ajustes > SealedLines Verify solo aparecen la cámara (tras el primer uso) y el idioma. Lo que aparece:
- [ ] Con el iPhone en modo Avión, todo lo de esta sección funciona igual. Resultado:
- [ ] El nombre bajo el icono en la pantalla de inicio. Texto que se ve (se espera cortado: «SealedLines Verify» no cabe):
- [ ] Cuenta gratuita: pasados siete días la aplicación deja de abrirse y vuelve a funcionar al instalarla de nuevo desde Xcode. Resultado o «no probado»:

Abrir un archivo:

- [ ] **Abrir un archivo** muestra el selector de documentos y un `.slines` de `examples/interop/` da **Entrega comprobada**. Archivo usado:
- [ ] Un archivo manipulado da **Entrega no válida** con su motivo y su código. Archivo y código:
- [ ] Una ampliación y una petición se identifican como tales y no enseñan ningún mensaje. Resultado:
- [ ] Un archivo que no es de SealedLines (una foto, un PDF) se rechaza con un mensaje y la aplicación sigue funcionando. Resultado:
- [ ] Desde **Abrir un archivo**, un `.slines` que sirve otro proveedor (iCloud Drive u otra aplicación de archivos) se abre, y abrirlo otra vez a continuación también: el permiso temporal del sistema se pide y se devuelve en cada lectura. En el simulador ese permiso no existe. Proveedor y resultado:

«Abrir con» y «Compartir» desde otra aplicación (anotar en cada una cómo aparece SealedLines Verify: al tocar el archivo, en la hoja de compartir o no aparece):

- [ ] Archivos: al tocar un `.slines` guardado en el iPhone o en iCloud Drive. Resultado:
- [ ] Archivos: mantener pulsado, **Compartir** y elegir SealedLines Verify. Resultado:
- [ ] Mail: un `.slines` recibido como adjunto. Resultado:
- [ ] WhatsApp: un `.slines` recibido como documento. Resultado:
- [ ] Otra mensajería que use quien prueba (Telegram, Signal, Mensajes). Aplicación y resultado:
- [ ] Con SealedLines Verify ya abierta y un veredicto a la vista, abrir otro archivo desde otra aplicación sustituye el veredicto. Resultado:
- [ ] El archivo abierto así no queda copiado en la aplicación: en Archivos > En mi iPhone no aparece una carpeta de SealedLines Verify con él. Resultado:
- [ ] Durante una grabación o duplicación de pantalla, la tapa no deja pulsar lo que hay debajo, VoiceOver solo lee el nombre de la aplicación y el teclado se retira. Resultado:
- [ ] Al compartir varios `.slines` a la vez con la aplicación, no abre ninguno, dice que no pudo leer el archivo y no deja copias. Resultado:
- [ ] Con VoiceOver y un idioma elegido en la aplicación distinto del del sistema, los anuncios suenan en el idioma elegido. Resultado:

Cámara:

- [ ] **Leer códigos con la cámara** pide el permiso la primera vez. Texto del aviso, e idioma en que aparece:
- [ ] El contador «Tramas recibidas: n de m» avanza hasta completarse con los códigos de la otra pantalla. Tiempo, distancia y brillo:
- [ ] El veredicto es el mismo que al abrir el archivo de esa entrega. Resultado:
- [ ] El punto verde de la cámara se apaga al cancelar, al terminar la lectura y al pasar a otra aplicación. Resultado:
- [ ] Al girar el iPhone a mitad de lectura la imagen queda derecha y las tramas recibidas se conservan. Resultado:
- [ ] Al abrir la lectura con el iPhone ya en apaisado, la imagen sale derecha desde el primer momento. Resultado:
- [ ] Los códigos de una pantalla a un palmo o dos (20 a 40 cm) se ven enfocados en la imagen y se leen; el enfoque se pide continuo y de cerca. Distancia y resultado:
- [ ] Tras cancelar una lectura y empezar otra, la cámara se abre de nuevo y la imagen vuelve a verse. Resultado:
- [ ] Un código QR que no es de SealedLines se ignora con un aviso y la lectura continúa. Resultado:
- [ ] Con el permiso denegado, la aplicación lo explica y ofrece abrir un archivo; tras concederlo en Ajustes, la lectura funciona. Resultado:

Cotejo y privacidad:

- [ ] La referencia dictada por la fuente da «Coincide con la referencia de este recibo», y una distinta, el aviso de que no coincide. Resultado:
- [ ] El teclado no sugiere ni recuerda la referencia escrita. Resultado:
- [ ] Al pasar a otra aplicación y en el selector de aplicaciones, la miniatura no enseña el veredicto ni los mensajes. Lo que se ve:
- [ ] Al grabar la pantalla o duplicarla (AirPlay, cable), el contenido queda tapado. Resultado:
- [ ] Tras cerrar la aplicación desde el selector y abrirla de nuevo, empieza en el inicio. Resultado:
- [ ] **Comprobar otra entrega** vuelve al inicio y no queda nada del resultado anterior. Resultado:
- [ ] El texto copiado de un mensaje no aparece en otro dispositivo con la misma cuenta de iCloud (portapapeles universal). Resultado o «no probado»:

VoiceOver (Ajustes > Accesibilidad > VoiceOver):

- [ ] El inicio se recorre entero deslizando: título, explicación, los dos botones, el aviso de lo que no demuestra y el idioma. Elemento que falta o se repite:
- [ ] Durante la lectura con la cámara se anuncia el avance de las tramas sin tener que buscarlo. Resultado:
- [ ] El veredicto se anuncia al aparecer, y cada posición se lee con su número y su texto o «Mensaje privado». Resultado:
- [ ] Un carácter señalado se lee como «carácter invisible» con su código. Resultado:
- [ ] El resultado del cotejo se anuncia al pulsar **Cotejar**. Resultado:
- [ ] Al pasar del inicio a la lectura o al veredicto, y al volver, VoiceOver lleva el foco a la pantalla nueva. Resultado:
- [ ] En la lectura y en el veredicto, el gesto de «atrás» de VoiceOver (dos dedos en zeta) vuelve al inicio. Resultado:
- [ ] Con el texto al tamaño máximo (Ajustes > Accesibilidad > Pantalla y tamaño del texto), nada se corta ni se solapa. Pantalla y texto afectados:
- [ ] Con el texto al tamaño máximo, el selector **Idioma** del inicio queda debajo de su rótulo y el nombre del idioma elegido se lee entero, en una línea. Resultado:
- [ ] Con el texto al tamaño máximo, en la lectura con la cámara de pie la imagen queda arriba, fija, y las instrucciones, el contador y **Cancelar** se desplazan debajo de ella; apaisada, la imagen queda a un lado. Si así cuesta apuntar a los códigos o leer el contador, anótalo:
- [ ] El campo de la referencia responde al toque en toda su altura (44 puntos). El selector **Idioma** es el control del sistema, de unos 34 puntos de alto en una fila de 44: si cuesta acertar al tocarlo, anótalo:
- [ ] Con la aplicación abierta, al cambiar el tamaño del texto (Centro de control o Ajustes) los botones crecen sin relanzarla; al tamaño máximo, **Leer códigos con la cámara** se ve entero, en varias líneas centradas dentro del botón, y **Cotejar** se ve apagado mientras no hay nada escrito, en claro y en oscuro. Resultado:

Idiomas:

- [ ] Con el iPhone en castellano, inglés, catalán, euskera y gallego, la aplicación sigue ese idioma. Idiomas probados:
- [ ] Con el iPhone en un idioma que la aplicación no tiene (francés, por ejemplo) y sin otro preferido que sí tenga, aparece en castellano. Resultado:
- [ ] Si Ajustes > General > Idioma y región ofrece valenciano («català (Espanya, valencià)») u occitano, la aplicación los sigue. Si no los ofrece, anótalo:
- [ ] En Ajustes > SealedLines Verify > Idioma, los idiomas que iOS ofrece para la aplicación. Lista que aparece:
- [ ] El selector **Idioma** del inicio ofrece los siete, cada uno con su nombre, y el cambio es inmediato. Resultado:
- [ ] En aranés, una entrega con un solo mensaje a la vista dice «1 messatge ara vista», no «1 messatges». Texto que aparece:
- [ ] En catalán, el aviso del permiso de cámara y el resto de la aplicación están en catalán y no en valenciano («aquí», no «ací»). Resultado:

## 11. SealedLines Verify en un teléfono Android

Lo que las pruebas automáticas no ejecutan. Las de dispositivo (`sh scripts/android.sh --device`) solo se han pasado en un emulador de Android 15 (API 35), con una cámara emulada y con «atrás» enviado como tecla: no han visto un teléfono real ni su cámara, ni Android 10 a 14, ni Android 16 o posterior, donde «atrás» llega a la aplicación por otro camino (`BackNavigation`, [decisión 0047](decisions/0047-android-verify-se-cierra-por-mutacion.md), «Lo que solo cubre el dispositivo»). Hace falta un teléfono con la depuración por USB activada, la APK compilada con `sh scripts/android.sh` e instalada con `adb install target/android/app/outputs/apk/debug/app-debug.apk` ([BUILD.md](../BUILD.md)), un equipo con SealedLines de escritorio que muestre los códigos y los archivos ficticios de `examples/interop/` y `examples/interop-v2/`. Anota en la hoja de registro la marca y el modelo del teléfono, la versión de Android y su nivel de API, y si la navegación es por gestos o con tres botones.

Si puedes, repite los apartados «Atrás» y «Cámara» en un teléfono con Android 16 o posterior y en otro con Android 15 o anterior: son dos caminos de código distintos.

Instalación:

- [ ] La APK se instala y la aplicación se abre. Al instalarla y al abrirla, Android no pide ningún permiso. Resultado:
- [ ] En Ajustes > Aplicaciones > SealedLines Verify > Permisos solo aparece la cámara. Lo que aparece:
- [ ] Con el teléfono en modo avión, todo lo de esta sección funciona igual. Resultado:

Abrir un archivo y «Abrir con»:

- [ ] **Abrir un archivo** muestra el selector de documentos del sistema y un `.slines` de `examples/interop/` da **Entrega comprobada**. Archivo usado:
- [ ] Un archivo manipulado da **Entrega no válida** con su motivo y su código. Archivo y código:
- [ ] Una ampliación y una petición se identifican como tales y no enseñan ningún mensaje. Resultado:
- [ ] Un archivo que no es de SealedLines (una foto, un PDF) se rechaza con un mensaje y la aplicación sigue funcionando. Resultado:
- [ ] Desde el gestor de archivos del teléfono, al tocar un `.slines` el sistema ofrece SealedLines Verify y el archivo se comprueba. Gestor de archivos y resultado:
- [ ] Desde un adjunto de correo y desde un documento recibido por mensajería (WhatsApp, Telegram, Signal), lo mismo. Anota en cada una si la aplicación aparece en «Abrir con». Aplicaciones y resultado:
- [ ] Con un veredicto a la vista, abrir otro archivo desde otra aplicación sustituye el veredicto. Resultado:
- [ ] Tras abrir un archivo con «Abrir con», cerrar la aplicación con «atrás» y volver a ella desde la lista de recientes, empieza en el inicio: el archivo no se comprueba otra vez ni aparece ningún aviso. Resultado:

«Atrás» (anota la versión de Android y el tipo de navegación; en Android 16 o posterior este camino no lo ha ejecutado ninguna prueba):

- [ ] Con un veredicto a la vista, «atrás» (gesto desde el borde, o el botón) vuelve al inicio y no queda nada del recibo. Resultado:
- [ ] Durante la lectura con la cámara, «atrás» vuelve al inicio y el indicador de cámara del sistema se apaga. Resultado:
- [ ] En el inicio, «atrás» sale de la aplicación. Con navegación por gestos en Android 16 o posterior, al arrastrar desde el borde se ve la animación del sistema que anticipa la salida; con un veredicto a la vista no se ve, porque ahí «atrás» lo atiende la aplicación. Lo que se ve:
- [ ] Tras volver al inicio con «atrás», abrir otra entrega y pulsar «atrás» otra vez vuelve al inicio de nuevo (el aviso de «atrás» se registra y se retira cada vez). Tres veces seguidas. Resultado:
- [ ] Con un veredicto a la vista, girar el teléfono y pulsar «atrás» vuelve al inicio. Resultado:
- [ ] Tras **Comprobar otra entrega** (que también vuelve al inicio), «atrás» sale de la aplicación a la primera. Resultado:

Cámara:

- [ ] **Leer códigos con la cámara** pide el permiso la primera vez. Texto del aviso, e idioma en que aparece:
- [ ] El contador «Tramas recibidas: n de m» avanza hasta completarse con los códigos de la otra pantalla. Tiempo, distancia y brillo:
- [ ] El veredicto es el mismo que al abrir el archivo de esa entrega. Resultado:
- [ ] El indicador de cámara del sistema (el punto verde, desde Android 12) se apaga al cancelar, al terminar la lectura, al pulsar «atrás» y al pasar a otra aplicación. Resultado:
- [ ] Al girar el teléfono a mitad de lectura la imagen queda derecha, sin deformarse, y las tramas recibidas se conservan. En las cuatro orientaciones. Resultado:
- [ ] Tras cancelar una lectura y empezar otra, la cámara se abre de nuevo y la imagen vuelve a verse. Cinco veces seguidas. Resultado:
- [ ] Mientras se cancela y se repite la lectura, `adb logcat` no muestra avisos ni errores de la cámara (`CameraDevice`, `ImageReader`) atribuidos a la aplicación. Lo que aparece:
- [ ] Un código QR que no es de SealedLines se ignora con un aviso y la lectura continúa. Resultado:
- [ ] Con el permiso denegado, la aplicación lo explica y ofrece abrir un archivo; tras concederlo en Ajustes, la lectura funciona. Resultado:
- [ ] Con otra aplicación usando la cámara (una videollamada en ventana flotante), la lectura termina con «No se pudo usar la cámara. Abre un archivo en su lugar.» o funciona; la aplicación no se cierra. Resultado:
- [ ] **Sin ninguna cámara** (una tableta o un equipo con Android sin cámara, o un emulador arrancado con `-camera-back none -camera-front none`): **Leer códigos con la cámara** vuelve al inicio con «No se pudo usar la cámara. Abre un archivo en su lugar.», la aplicación no se cierra y abrir un archivo sigue funcionando. Ninguna prueba ejecuta este camino. Dispositivo y resultado, o «no probado»:
- [ ] En un dispositivo que solo tiene cámara frontal, la lectura se abre con ella. Dispositivo y resultado, o «no probado»:

Cotejo y privacidad:

- [ ] La referencia dictada por la fuente da «Coincide con la referencia de este recibo.», y una distinta, el aviso de que no coincide. Resultado:
- [ ] «Hecho» en el teclado coteja y cierra el teclado. Teclado usado y resultado:
- [ ] Con una referencia a medio escribir, al girar el teléfono el texto se conserva y el cursor queda al final: lo siguiente que se escribe va detrás. Resultado:
- [ ] El teclado no sugiere ni recuerda la referencia escrita, y el sistema no ofrece autorrellenar el campo ni guardar lo escrito. Teclado y resultado:
- [ ] Una captura de pantalla con la aplicación delante no se hace o sale en negro, también en el inicio. Resultado:
- [ ] En la lista de aplicaciones recientes, la miniatura no enseña el veredicto ni los mensajes. Lo que se ve:
- [ ] Al grabar la pantalla o enviarla a otra pantalla, el contenido no aparece. Resultado:
- [ ] Al copiar un trozo de un mensaje revelado, la vista previa del portapapeles del sistema (Android 13 o posterior) lo tapa en vez de enseñarlo. Resultado:
- [ ] Un mensaje con un carácter invisible lo enseña como su código (`U+202E`) resaltado, y al copiarlo se copia el código, no el carácter. Entrega usada y resultado:
- [ ] Tras cerrar la aplicación desde la lista de recientes y abrirla de nuevo, empieza en el inicio. Resultado:
- [ ] **Comprobar otra entrega** vuelve al inicio y no queda nada del resultado anterior. Resultado:

TalkBack y tamaño del texto:

- [ ] El inicio se recorre entero deslizando: título, explicación, los dos botones, el aviso de lo que no demuestra y el idioma. Elemento que falta o se repite:
- [ ] Durante la lectura con la cámara se anuncia el avance de las tramas sin tener que buscarlo, una vez por trama nueva. Resultado:
- [ ] El veredicto se anuncia al aparecer, y cada posición se lee con su número y su texto o «Mensaje privado». Resultado:
- [ ] Un carácter señalado se lee como «carácter invisible» con su código. Resultado:
- [ ] El resultado del cotejo se anuncia al pulsar **Cotejar**. Resultado:
- [ ] Con el tamaño de letra y de pantalla al máximo, nada se corta ni se solapa, de pie y apaisado. Pantalla y texto afectados:

Idiomas:

- [ ] Con el teléfono en castellano, inglés, catalán, euskera y gallego, la aplicación sigue ese idioma. Idiomas probados:
- [ ] Con el teléfono en un idioma que la aplicación no tiene (francés, por ejemplo) y sin otro preferido que sí tenga, aparece en castellano. Resultado:
- [ ] El selector **Idioma** del inicio ofrece «El del sistema» y los siete, cada uno con su nombre, y el cambio es inmediato. En Android 12 o anterior el selector no aparece. Versión y resultado:
- [ ] En Android 13 o posterior, Ajustes > Aplicaciones > SealedLines Verify > Idioma ofrece los idiomas de la aplicación, y el que se elige allí es el que el selector del inicio muestra al volver. Lista que aparece y resultado:
- [ ] En valenciano y en aranés, que los ajustes de Android no ofrecen, la aplicación se pinta entera en ese idioma al elegirlos en el selector, también el veredicto y los avisos. Resultado:

## Ejecuciones registradas

Ninguna.

<!-- Añadir aquí, por cada ejecución, la hoja de registro completa y las secciones 1 a 11 con sus casillas y resultados. No resumir. -->
