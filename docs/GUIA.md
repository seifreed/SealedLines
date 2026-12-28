# Guía de SealedLines

La aplicación está en evaluación y aún no ofrece descargas públicas. Usa datos ficticios; los controles pendientes se detallan en [Resultados](RESULTADOS.md). La aplicación no acredita autenticidad de WhatsApp, autoría, fechas reales, veracidad ni valor judicial.

## Preparar una entrega

1. Elige **Preparar una entrega** y crea su almacén. Repite una frase larga y única; no tiene recuperación remota. Este almacén es independiente del visor.
2. Pulsa **Importar conversación** y elige el archivo. Sirve el archivo de texto (`.txt`) que crea WhatsApp con «Exportar chat» o el `result.json` de un chat exportado con Telegram Desktop; la aplicación reconoce cuál es. Los formatos probados están en [IMPORTADOR](IMPORTADOR.md). Si en las fechas del archivo no se puede saber qué número es el día y cuál el mes, la aplicación te lo pregunta con una fecha del propio archivo: no lo adivina. Revisa cabeceras, líneas, participantes y advertencias. Busca localmente si lo necesitas. Puedes marcar un registro como evento o adjunto; una barrera nunca se salta para unir los mensajes a ambos lados.
3. Indica primer y último registro, incluidos. Revisa el tramo continuo (hasta 256 entradas) y confirma sus límites, alias y advertencias. El año se interpreta según el perfil; no acredita la fecha real. Si la interpretación es incorrecta, vuelve o cancela. No hay edición libre del cuerpo.
4. Escribe una etiqueta privada para el destinatario. Usa una etiqueta breve sin nombres reales. Ninguna posición está marcada de antemano. Elige explícitamente qué mensajes compartir y pulsa **Ver como destinatario**.
5. Revisa la salida y el acumulado. Quien recibe no sabrá cuántos mensajes tiene tu tramo ni cuántos hay antes o después de los que compartes: la aplicación añade huecos de relleno hasta un tamaño fijo (16, 32, 64, 128 o 256 posiciones) y coloca tus mensajes en un punto al azar. Por eso la vista del destinatario tiene más huecos que mensajes hay en tu tramo, y tus mensajes llevan desde aquí el número de su posición (por ejemplo 06, 07 y 08) en lugar de 01, 02 y 03. Los nombres, teléfonos y otros datos del cuerpo se mantienen. Si vas a revelar todo el tramo, confirma la advertencia específica. La vista caduca a los dos minutos.
6. Confirma y elige un archivo nuevo. Cancelar antes del compromiso no genera una entrega y te devuelve al borrador, que se conserva: lo mismo si cierras el diálogo de guardar o si la entrega se rechaza. Si otro expediente ya usa la etiqueta, se te dice al pedir la revisión, sobre el propio borrador. Tras guardar, traslada el archivo por un canal privado y comprueba el destino. «Escrita localmente» no significa enviada ni recibida.

### Cómo conseguir el archivo

- **WhatsApp en Android**: abre el chat, toca los tres puntos, **Más** y **Exportar chat**. Elige la opción sin archivos multimedia.
- **WhatsApp en iPhone**: abre el chat, toca el nombre del contacto o del grupo y baja hasta **Exportar chat**. Elige la opción sin archivos multimedia.
- **Telegram Desktop**: abre el chat, pulsa los tres puntos y **Exportar historial del chat**. Desmarca fotos, vídeos y archivos, elige el formato JSON y usa el `result.json` de la carpeta que se crea. Tiene que ser un solo chat, no la exportación de toda la cuenta.

Pasa el archivo a este ordenador por un medio de tu confianza. Si WhatsApp te da un archivo comprimido (`.zip`), ábrelo y elige el `.txt` que hay dentro. Signal no ofrece una exportación de un chat que se pueda importar.

Si la aplicación no reconoce el archivo, te explica qué esperaba y cómo exportarlo. En ese caso no se guarda nada y tu archivo no cambia. Los mensajes de sistema, las fotos y adjuntos omitidos y los mensajes eliminados aparecen como barreras: se ven en la revisión, pero un tramo no puede cruzarlos. Un mensaje editado se puede elegir; conserva la marca de edición que escribió la aplicación de origen.

El archivo original no se modifica. No se guardan en el almacén el archivo completo, sus fechas, nombres de cabecera ni ruta. Al confirmar se conserva el tramo con alias y el material necesario para responder a futuras peticiones. El texto y el alias de una posición no autorizada no viajan en la entrega.

Para compartir el mismo tramo con otra persona, abre el expediente y elige **Compartir con otra persona**. Se exige una nueva etiqueta, selección y consentimiento. Se crea un expediente con otra clave, sales, emisor y recibo.

Los expedientes que creaste con una versión anterior de la aplicación siguen funcionando igual: conservan su numeración desde 01 y sus ampliaciones. En ellos, quien recibe sí conoce el número exacto de mensajes del tramo; si quieres evitarlo, compártelo de nuevo con **Compartir con otra persona**.

## Comprobar una entrega

1. Elige **Comprobar una entrega** y crea o abre su almacén independiente. Abre el archivo inicial. Primero aparece solo un resumen de recibo y posiciones. Los cuerpos se muestran después de verificar y guardar.
2. **Qué se ha comprobado** explica el alcance y muestra el identificador íntegro. La clave inicial viene de quien envió el archivo: hasta cotejar por otro canal solo se ha comprobado coherencia interna. Pega el identificador completo recibido por un medio de confianza y pulsa **Cotejar**. Una discrepancia bloquea nuevas peticiones y ampliaciones; no reemplaza la referencia. Un cotejo correcto permite continuar.
3. Cada hueco contiene únicamente su posición y **Mensaje privado**. Un hueco puede ser un mensaje que no te han entregado o relleno sin ningún mensaje detrás: no se distinguen, y si pides uno de relleno la fuente no puede responder. **Pedir este mensaje** solicita solo ese hueco. **Pedir el anterior** solo procede para la posición contigua anterior si está privada. Revisa la confirmación y elige dónde guardar la petición.
4. Traslada la petición manualmente a la fuente. No contiene cuerpo, alias, motivo, contacto ni ruta. Se conserva localmente para cotejar la respuesta. Repetir su exportación conserva el identificador.
5. Abre la ampliación. Tiene que corresponder al recibo conservado y a una petición local pendiente. Solo tras verificarla se añade su posición. Un duplicado exacto no modifica el estado. Un error conserva los datos válidos anteriores.

**Cancelar petición** suspende su reexportación y la incorporación de una respuesta. **Reactivar petición** conserva el mismo identificador y requiere una acción explícita. Si has perdido el almacén y sus solicitudes sin poder recuperarlo, no importes una petición ajena como propia: hay que preparar otro expediente con consentimiento de la fuente.

## Comprobar un recibo sin instalar nada

Quien recibe un archivo `.slines` no necesita la aplicación para saber si es coherente. Basta `sealedlines-verify.html`, un único archivo que se publica con cada versión junto a su huella en `SHA256SUMS`.

1. **Elige el archivo.** Abre `sealedlines-verify.html` con doble clic (o desde el gestor de archivos del móvil) y elige o arrastra el archivo recibido.
2. **Comprueba.** Pulsa **Comprobar**.
3. **Lee el resultado.** **Válido** significa que las firmas son correctas y que lo mostrado coincide con lo firmado. **No válido** indica el motivo con un código y no muestra contenido. Los mensajes revelados aparecen al pulsar **Mostrar los mensajes revelados**; los huecos se indican por posición, sin contenido.

La página funciona sin conexión y no envía el archivo a ningún sitio: no contiene direcciones a las que conectarse y su política de contenido prohíbe cualquier conexión. Puedes abrirla con el equipo en modo avión. No guarda nada: al cerrarla no queda rastro del archivo en el navegador.

En **Tengo también una ampliación o una referencia para cotejar** puedes añadir la petición y la ampliación (hacen falta las dos) y escribir la referencia del recibo que te hayan dado por otro medio. El archivo trae su propia clave pública: hasta que cotejes esa referencia con quien te lo envió, solo se ha comprobado coherencia interna.

Válido **no es un certificado de autenticidad de WhatsApp**: no acredita quién escribió los mensajes, la identidad de nadie, las fechas, el origen ni que el chat esté completo. En el formato 2 una posición no revelada puede ser relleno sin mensaje.

Da el mismo veredicto que `node verify/cli.mjs` porque ejecuta el mismo código. No sustituye al visor de la aplicación: no guarda recibos, no prepara peticiones y no lee códigos QR con la cámara. Necesita un navegador reciente (Chrome, Edge, Firefox o Safari de los últimos dos años); en uno antiguo lo avisa y no comprueba nada. Antes de fiarte de una copia que no has descargado tú, compara su huella SHA-256 con la publicada.

## Responder a una petición

En el modo fuente, abre la petición. La aplicación busca su recibo y muestra la etiqueta privada prevista, el mensaje pedido, lo nuevo y el acumulado. Si la posición pedida es de relleno, la aplicación te lo dice («Esa posición es de relleno: no hay ningún mensaje que compartir») y no hay nada que decidir ni que enviar. La petición no acredita identidad: comprueba quién te la envió. Puedes **Denegar sin respuesta**, que registra la negativa solo en tu dispositivo, o autorizar exclusivamente esa posición. La última posición privada exige confirmación adicional. No se autoriza por una decisión anterior ni se crea otro recibo para ampliar el primero.

El visor no conoce automáticamente una negativa. No existen estados remotos de entrega, lectura o rechazo. Para recuperar una entrega perdida se reexporta la operación original; no se amplía de nuevo una posición ya autorizada.

## Intercambio sin archivos: códigos y cámara

Si los dos equipos están en la misma sala, puedes pasar la entrega, la petición o la ampliación de una pantalla a la cámara del otro equipo, sin memoria USB ni red. Es opcional: el intercambio por archivo sigue disponible en todos los pasos.

**Para enviar.** En la revisión previa a compartir, pulsa **Mostrar como códigos** en lugar de «Confirmar y elegir dónde guardar». Al pedir un mensaje, el botón **Mostrar como códigos** está en la confirmación. Se aplican las mismas revisiones y confirmaciones que con el archivo. La pantalla muestra uno o varios códigos que se repiten en bucle; déjalos visibles hasta que el otro equipo termine y pulsa **Retirar los códigos**. Si prefieres pasarlos uno a uno, marca **Avance manual, sin animación** y usa **Código anterior** y **Código siguiente**; con la reducción de movimiento activada en el sistema, el avance manual viene marcado.

**Para recibir.** Pulsa **Leer con la cámara** en la lista de expedientes o dentro del expediente. El sistema puede pedirte permiso para usar la cámara la primera vez. Apunta a la pantalla del otro equipo: verás «Tramas recibidas: 3 de 8» hasta completar la lectura. Después aparece el mismo resumen que al abrir un archivo, y nada se guarda hasta que lo confirmes. **Cancelar la lectura** cierra la cámara.

Qué conviene saber:

- La cámara solo se enciende mientras está abierta la pantalla «Leer con la cámara». Se cierra al terminar, al cancelar, al cambiar de pantalla, al bloquear y cuando la ventana pierde el foco. Las imágenes se analizan en este dispositivo y no se guardan.
- Quien vea o grabe la pantalla con los códigos obtiene lo mismo que con el archivo: lo que has autorizado y nada más. Comprueba quién tiene delante la pantalla.
- Mostrar los códigos no confirma que se hayan leído. La salida queda en **Salidas de este dispositivo** como «Pendiente de reintento» porque no se ha escrito ningún archivo; desde ahí puedes volver a mostrarla o guardarla.
- Caben salidas de hasta 48 KiB (256 códigos). Si una entrega es mayor, la aplicación lo indica antes de comprometer nada y hay que guardarla como archivo.
- Si no hay cámara, está ocupada o se deniega el permiso, la aplicación lo explica y ofrece abrir un archivo. En macOS el permiso se cambia en Ajustes del Sistema → Privacidad y seguridad → Cámara. En Linux la captura depende de los componentes multimedia de WebKitGTK instalados en el sistema.
- Si un código no es de SealedLines o pertenece a otro envío, se ignora con un aviso y la lectura continúa. Para empezar otro envío, cancela y vuelve a abrir el lector.

## Comprobar una entrega desde un teléfono Android

**SealedLines Verify** para Android comprueba una entrega inicial sin la aplicación de escritorio. Usa el mismo verificador. Solo lee: no crea expedientes, no guarda nada y no tiene permiso de red. De momento se instala desde la APK de depuración que se compila con `sh scripts/android.sh` (ver [BUILD.md](../BUILD.md)); no está en ninguna tienda.

1. Pulsa **Abrir un archivo** y elige el `.slines` que te han enviado, ábrelo desde la aplicación en la que lo recibiste con «Abrir con» y **SealedLines Verify**, o pulsa **Leer códigos con la cámara** y apunta a los códigos de la otra pantalla. El sistema pide permiso para la cámara la primera vez. Verás «Tramas recibidas: 3 de 8» hasta completar la lectura. **Cancelar la lectura** cierra la cámara.
2. Si las dos firmas son válidas aparece **Entrega comprobada**, con la referencia del recibo, los mensajes a la vista y las posiciones que siguen privadas. Si no, **Entrega no válida** con el motivo y su código.
3. Pide a la fuente que te dicte su referencia por otro canal, escríbela en «Referencia que te ha dado la fuente» y pulsa **Cotejar**. Si no coincide, no te fíes de esa entrega.
4. **Comprobar otra entrega** olvida el resultado y vuelve al inicio. El botón o el gesto «atrás» del sistema hace lo mismo desde el resultado y desde la lectura; en el inicio sale de la aplicación.

Qué conviene saber:

- No es un certificado de autenticidad de WhatsApp ni una prueba de autoría, fechas reales, veracidad o validez judicial. La aplicación lo recuerda en el inicio y junto a cada resultado.
- Solo comprueba entregas iniciales. Si abres una ampliación o una petición, lo dice y no muestra ningún mensaje: pedir contexto e incorporar ampliaciones se hace en el visor de escritorio, que conserva el expediente.
- Android ofrece SealedLines Verify en «Abrir con» para los archivos cuyo nombre acaba en `.slines` y, cuando la otra aplicación no da el nombre, para cualquier archivo de tipo desconocido. Si lo que abres no es una entrega, lo dice y no pasa nada más.
- El resultado desaparece al cerrar la aplicación o al volver al inicio: ni los mensajes, ni la referencia del recibo, ni la que hayas escrito para cotejar quedan en la pantalla que deja de verse. Se conserva al girar la pantalla y, solo en memoria, mientras consultas otra aplicación (por ejemplo, para leer la referencia que te envía la fuente). La pantalla no aparece en capturas ni en la vista de aplicaciones recientes, y la aplicación no la entrega al autorrelleno del sistema. Si cierras la aplicación y vuelves a ella desde la lista de recientes, empieza en el inicio: no vuelve a abrir el archivo de antes.
- La cámara solo está encendida en la pantalla de lectura. Las imágenes se analizan en el teléfono y no se guardan. Si giras el teléfono a mitad de lectura, las tramas ya recibidas se conservan; si sales de la aplicación, la lectura se cancela.
- Está en los mismos siete idiomas que el escritorio: castellano, inglés, catalán, valenciano, euskera, gallego y aranés. Sigue el idioma del teléfono y, si no es ninguno de ellos, usa el castellano. Los ajustes de Android no ofrecen valenciano ni aranés, así que desde Android 13 puedes elegir cualquiera de los siete en **Idioma**, al final de la pantalla de inicio. Las traducciones no las ha revisado todavía ningún hablante nativo.
- Necesita Android 10 o posterior. Se ha probado en emuladores de Android 13, 15 y 17, no en teléfonos reales ni con lectores de pantalla.

## Comprobar una entrega desde un iPhone

**SealedLines Verify** para iPhone hace lo mismo que en Android, con el mismo verificador: comprueba una entrega inicial, solo lee, no guarda ninguna entrega y no usa la red. **No está en el App Store ni hay un archivo que instalar.** Apple solo deja instalar aplicaciones firmadas y el proyecto no tiene certificados, así que hoy solo la usa quien la compila con Xcode y su propia cuenta de Apple ([BUILD.md](../BUILD.md) da los pasos). Con una cuenta gratuita, la aplicación deja de abrirse a los siete días y hay que instalarla otra vez.

1. Pulsa **Abrir un archivo** y elige el `.slines` que te han enviado, o pulsa **Leer códigos con la cámara** y apunta a los códigos de la otra pantalla. El sistema pide permiso para la cámara la primera vez. Verás «Tramas recibidas: 3 de 8» hasta completar la lectura. **Cancelar la lectura** cierra la cámara.
2. También puedes abrirlo desde la aplicación en la que lo recibiste: toca el archivo o usa **Compartir** y elige **SealedLines Verify**. En Archivos basta con tocar un archivo cuyo nombre acabe en `.slines`.
3. Si las dos firmas son válidas aparece **Entrega comprobada**, con la referencia del recibo, los mensajes a la vista y las posiciones que siguen privadas. Si no, **Entrega no válida** con el motivo y su código.
4. Pide a la fuente que te dicte su referencia por otro canal, escríbela en «Referencia que te ha dado la fuente» y pulsa **Cotejar**. Si no coincide, no te fíes de esa entrega.
5. **Comprobar otra entrega** olvida el resultado y vuelve al inicio.

Qué conviene saber:

- No es un certificado de autenticidad de WhatsApp ni una prueba de autoría, fechas reales, veracidad o validez judicial. La aplicación lo recuerda en el inicio y junto a cada resultado.
- Solo comprueba entregas iniciales. Si abres una ampliación o una petición, lo dice y no muestra ningún mensaje.
- El resultado desaparece al cerrar la aplicación o al volver al inicio. Se conserva, solo en memoria, mientras consultas otra aplicación, por ejemplo para leer la referencia que te envía la fuente. Mientras la aplicación no está delante, en el selector de aplicaciones y al grabar o duplicar la pantalla, el contenido queda tapado. iOS no deja a una aplicación impedir las capturas: una que hagas tú con el resultado a la vista sí lo recoge, a diferencia de Android.
- La cámara solo está encendida en la pantalla de lectura. Las imágenes se analizan en el teléfono y no se guardan. Si sales de la aplicación, la lectura se cancela.
- Está en los mismos siete idiomas, con los mismos textos que en Android. Sigue el idioma del iPhone y, si no es ninguno de ellos ni lo es otro de tus idiomas preferidos, usa el castellano. En **Idioma**, en la pantalla de inicio, puedes elegir cualquiera de los siete; cada uno aparece con su nombre y el menú se abre al tocar el botón del idioma actual. Esa elección es lo único que la aplicación recuerda. Las traducciones no las ha revisado todavía ningún hablante nativo.
- Se ha probado en un simulador, no en un iPhone: la cámara, lo que entregan Mail o WhatsApp al compartir y VoiceOver están sin comprobar. La lista de lo pendiente está en [VERIFICACION-MANUAL.md](VERIFICACION-MANUAL.md).

## Recuperación, bloqueo y eliminación

- **Salidas de este dispositivo** permite revisar y repetir los mismos bytes autorizados. Si la escritura fue incierta, se considera exposición potencial. Se vuelve a elegir destino; no se guardan rutas ni se sustituyen archivos existentes.
- **Bloquear**, **Salir del modo**, el cambio de modo, cinco minutos sin interacción o las señales del sistema de que dejas el equipo (bloqueo de pantalla o de sesión, cambio de usuario, cierre de sesión, suspensión y, en Windows, pantallas apagadas) cierran el almacén y descartan borradores y vistas pendientes. Enchufar o desenchufar el cargador y el ahorro de energía no lo cierran. Al perder foco se retira el contenido de la vista. Al volver se consulta el estado de Rust antes de descubrirla.
- En Linux hace falta systemd-logind y acceso a sus notificaciones locales por D-Bus. Si no está disponible el monitor de sesión, no se permite desbloquear. No se sustituye el cifrado ni el control de bloqueo por una opción insegura.
- **Eliminar expediente local** requiere confirmación. No elimina las copias de otras personas. Eliminar el expediente de fuente impide ampliarlo; el visor que conserva su copia puede seguir comprobándola.
- Si olvidas la frase, no se sobrescribe el almacén ni hay recuperación remota. Puedes eliminarlo con el **Borrado de pánico**, que no pide la frase, y crear otro.

## Borrado de pánico y frase de coacción

Son dos salidas para cuando el cifrado ya no basta: van a quitarte el equipo o alguien te obliga a abrir la aplicación. Las dos destruyen los almacenes y **no se pueden deshacer**. Motivos y límites completos: [decisión 0014](decisions/0014-borrado-de-panico-y-coaccion.md).

**Borrado de pánico.** El botón está siempre en la cabecera: en la pantalla inicial, en la de desbloqueo y con el almacén abierto. No pide la frase.

1. Pulsa **Borrado de pánico**. Lee el aviso y marca **Entiendo que se borrará para siempre**.
2. Elige **Borrar solo** el modo en el que estás o **Borrar los dos almacenes**. **Volver sin borrar** o Escape cancelan.
3. Si el borrado termina, la aplicación vuelve a la pantalla inicial **sin ningún mensaje**, igual que recién instalada. Ese silencio es intencionado.
4. Si algo falla, aparece un aviso que distingue dos casos: el almacén ya no se puede abrir pero quedan archivos sin eliminar, o el borrado no se completó y el almacén puede seguir ahí. En ambos puedes repetirlo. Además, mientras no lo repitas y termine bien, la aplicación mantiene a la vista el aviso **Hay un borrado de pánico sin completar**, también si la sesión se bloqueó mientras borraba o si cambiaste de pantalla antes de leer el motivo. El aviso se retira cuando un borrado posterior termina, o al cerrar la aplicación.

Se pierden los expedientes, las claves de firma, las peticiones y las salidas pendientes. Ya no podrás ampliar las entregas que hiciste. No se borran los archivos que exportaste, el TXT original ni las copias que tienen otras personas.

**Frase de coacción.** Es una segunda frase, opcional, que eliges tú. Si alguien te obliga a abrir un modo y escribes esa frase en lugar de la tuya, se destruyen los almacenes de los dos modos y se abre uno vacío, con la misma pantalla que una instalación nueva. No aparece ningún aviso.

1. Con el almacén abierto, en **Tus expedientes**, pulsa **Frase de coacción**.
2. Escribe tu frase actual de ese almacén, la frase de coacción y repítela. Debe ser distinta de la tuya, tener al menos 15 caracteres y no parecerse a ella.
3. Pulsa **Guardar frase de coacción**. Guardar otra sustituye la anterior. **Quitar la frase de coacción** la elimina.
4. Repítelo en el otro modo si lo usas: la frase solo actúa en el modo donde la guardaste. Puede ser la misma en los dos.

Ten en cuenta:

- Si la escribes por error, lo pierdes todo sin aviso ni marcha atrás.
- La aplicación no dice si hay una guardada, para que tampoco lo sepa quien mire tu pantalla o tu disco. Si dudas, vuelve a guardarla.
- Después de usarla, esa frase pasa a ser la frase corriente del almacén vacío. Tu frase real ya no abre nada.
- No sirve frente a quien ya copió tu almacén, conoce tu frase real o vigila el equipo. Quien examine el disco verá un almacén creado en ese mismo momento.

**Qué no prometen.** Es un borrado razonable, no forense. En discos SSD y en sistemas como APFS, sobrescribir un archivo no garantiza que desaparezcan los datos anteriores del disco. Las copias de seguridad, las instantáneas del sistema (Time Machine, Historial de archivos) y las carpetas sincronizadas conservan versiones antiguas: revísalas por separado. Si activaste el registro en archivo, su carpeta tampoco se toca.

El cifrado protege el almacén cerrado. No garantiza borrado físico, ausencia de capturas, limpieza de todas las copias de memoria del sistema ni revocación de archivos compartidos. Una copia antigua del almacén puede omitir autorizaciones posteriores que la aplicación no puede conocer.

## Idioma de la interfaz

La aplicación está en castellano, inglés, catalán, valenciano, euskera, gallego y aranés. Al abrirla usa el primer idioma de las preferencias de tu sistema que tenga; si no tiene ninguno, el castellano.

Para cambiarlo, usa la lista **Idioma** de la cabecera, a la izquierda de «Ampliar al 200 %». Cada idioma aparece con su propio nombre (Castellano, English, Català, Valencià, Euskara, Galego, Aranés), así que puedes encontrarlo aunque la pantalla esté en una lengua que no lees. Con el teclado: llega a la lista con Tab y elige con las flechas. El cambio es inmediato, no cierra el almacén y no borra lo que estés escribiendo.

La elección no se guarda: dura hasta que cierres la aplicación. La próxima vez empezará otra vez en el idioma de tu sistema. La aplicación no usa almacenamiento web y no escribe preferencias fuera del almacén cifrado.

**Las traducciones no las ha revisado ningún hablante nativo.** Se han escrito con cuidado y con un glosario por idioma, pero puede haber errores, sobre todo en euskera y aranés. El valenciano usa las formas de la Acadèmia Valenciana de la Llengua y el aranés la norma del Conselh Generau d'Aran. Si ves una frase incorrecta o poco natural, se agradece la corrección: abre una incidencia en el repositorio indicando el idioma, el texto que aparece y el que propones. En caso de duda sobre el sentido de una advertencia, vale el texto en castellano.

El diálogo del sistema para elegir archivos usa el idioma activo en el nombre del filtro de apertura. El filtro al guardar, el registro de diagnóstico y esta guía siguen en castellano.

## Accesibilidad y ejemplo

Hay foco visible, controles etiquetados y mensajes de estado. Los estados privados, autorizados y nuevos se expresan con texto. Usa Tab y Mayús+Tab para navegar, espacio para casillas y Escape para cancelar confirmaciones. Los botones de la cabecera controlan el zoom nativo. La disposición pasa a una columna en ventanas pequeñas y respeta reducción de movimiento. La auditoría automática no sustituye las pruebas con lectores de pantalla y participantes.

**Probar con una conversación ficticia** usa claves efímeras y el mismo verificador, exclusivamente en memoria. Revela el tercer mensaje de un tramo de tres, solicita el segundo y permite autorizar o denegar. El primero permanece privado. Verás dieciséis posiciones: el resto son huecos de relleno, y los números cambian cada vez que inicias el ejemplo. No se genera ningún archivo ni almacén. Salir del ejemplo descarta su estado.

En la cabecera, «Ampliar al 200 %» amplía la vista con el motor nativo. «Volver al 100 %» restablece el tamaño. Puedes recorrer estos botones con Tab y activarlos con Intro o espacio. Las columnas pasan a una sola cuando falta anchura y el contenido se puede desplazar.

En Linux, los selectores de archivo requieren xdg-desktop-portal y un proveedor FileChooser (por ejemplo xdg-desktop-portal-gtk), además del bus D-Bus de la sesión. El paquete Debian declara esos requisitos. Una sesión sin logind no permite abrir almacenes.

El resultado del cotejo y su formulario están siempre a la vista. «El identificador coincide con el que has introducido» solo confirma igualdad entre referencias; no acredita identidad humana. Si hay discrepancia, revisa el identificador antes de continuar.

En el ejemplo, denegar muestra una decisión local de la fuente y no crea respuesta. Tras autorizar el mensaje pedido, prueba «Comprobar una copia modificada» e «Intentar continuar con otro recibo»: el verificador conserva la referencia y la lectura válida. «Ver exactamente qué información conoce el destinatario» muestra solo sus archivos autorizados y su petición, no la emisión completa. «Volver a la lectura válida» devuelve el foco a los mensajes. Reiniciar genera otro expediente efímero.

El informe de exposición cuenta mensajes del tramo, compartidos o reservados y privados tras esta propuesta. El porcentaje se refiere a mensajes, no a caracteres ni anonimato. Fechas y nombres de cabecera no se exportan; los datos dentro del cuerpo se mantienen.
