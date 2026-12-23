# A quién protege SealedLines y de qué

Este documento sigue un caso de principio a fin. Las personas, la empresa y los mensajes son ficticios. La conversación es la misma de tres mensajes que usa **Probar con una conversación ficticia** dentro de la aplicación y los archivos de [examples/interop/](../examples/interop/), de modo que cada paso se puede repetir.

## El problema

Para demostrar que alguien te ha amenazado por mensajería, hoy tienes dos opciones:

- **Una captura de pantalla.** Se recorta y se edita con cualquier programa. Quien la recibe no puede comprobar nada, y si después pide el mensaje anterior, no hay forma de saber que la segunda captura sale de la misma conversación.
- **La exportación completa del chat.** Quien la recibe puede leer todo: tu salud, tu familia, lo que dijeron terceras personas que no han consentido nada. Además queda una copia entera en un despacho, en un correo o en un expediente.

SealedLines cubre el hueco entre ambas: entregas solo las líneas que eliges, quien las recibe puede comprobar que pertenecen a un tramo que quedó fijado en la primera entrega, y cualquier ampliación posterior depende de que tú la autorices.

## A quién protege

| Persona                                                                                                       | Qué gana                                                                                                                                                                                      |
| ------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Quien aporta la prueba** (una trabajadora, una víctima de acoso, una fuente periodística, un denunciante)   | No entrega su conversación entera. Decide línea a línea, ve el acumulado de lo que ya ha revelado a cada destinatario y puede negarse sin que la negativa salga de su equipo.                 |
| **Las terceras personas del chat** (familiares, compañeros, cualquiera citado en los mensajes no compartidos) | Sus mensajes y sus nombres de cabecera no salen del equipo de quien aporta la prueba.                                                                                                         |
| **Quien recibe la prueba** (una abogada, RR. HH., un comité de empresa, una periodista)                       | No custodia datos que no necesita. Puede comprobar que el contexto que le llega después ocupaba esa posición en el tramo fijado el primer día, y detecta un archivo modificado tras la firma. |
| **Quien puede perder el equipo** (un registro, una retención, alguien que obliga a abrir la aplicación)       | El almacén está cifrado; hay un borrado de pánico que no pide la frase y una frase de coacción que destruye los almacenes y abre uno vacío. Con los límites que se explican más abajo.        |

## El caso

Iris trabaja en el laboratorio de una empresa de tratamiento de aguas. En un chat de WhatsApp con su encargado, Álex, hay cientos de mensajes: turnos, bajas, una cita médica, comentarios sobre compañeros. Tres mensajes consecutivos importan:

| Posición | Quién | Mensaje                          |
| -------- | ----- | -------------------------------- |
| 01       | A     | La cita es el martes.            |
| 02       | A     | Voy a denunciar el vertido.      |
| 03       | B     | Si haces eso, no vuelvas mañana. |

Iris quiere que Marta, abogada laboralista, vea la amenaza. No quiere entregarle el chat, y menos aún la cita médica.

### 1. Preparar la entrega

Iris exporta el chat desde el teléfono (sin archivos multimedia), lo pasa a su ordenador y abre SealedLines en **Preparar una entrega**. Crea un almacén con una frase larga. Importa el archivo, revisa cómo lo ha interpretado la aplicación y elige el tramo 01–03. Ninguna posición viene marcada: marca solo la 03, pulsa **Ver como destinatario** y revisa lo que Marta leerá. Guarda `entrega.slines`.

- El archivo exportado no se modifica y no se guarda en el almacén. Tampoco su ruta, sus fechas ni los nombres de cabecera: en la entrega, Iris y Álex son «A» y «B».
- El resto del chat, fuera del tramo, no entra en ningún archivo ni en el almacén.
- La aplicación no abre conexiones de red. No hay cuenta, servidor ni telemetría.

### 2. Lo que recibe la abogada

Iris lleva el archivo a Marta por un canal que ambas consideran privado. Marta lo abre en **Comprobar una entrega**, en su propio almacén cifrado.

| Marta aprende                                                                    | Marta no aprende                                                               |
| -------------------------------------------------------------------------------- | ------------------------------------------------------------------------------ |
| El texto de la posición 03 y que lo escribió «B»                                 | El texto ni el autor de las posiciones 01 y 02                                 |
| Que el tramo fijado tiene tres posiciones y que 01 y 02 existen y están privadas | Nada del resto del chat: ni cuántos mensajes tiene ni de qué tratan            |
| Un identificador del recibo, que puede cotejar con Iris por teléfono             | Nombres, números de teléfono o fechas de cabecera                              |
| Que el archivo no se ha modificado desde que Iris lo firmó                       | Si el mensaje se envió de verdad por WhatsApp, quién es «B» ni cuándo se envió |

La segunda fila describe el formato v1. En el formato v2 el recibo se rellena hasta un tamaño fijo (16, 32, 64, 128 o 256 posiciones) con posiciones señuelo y el tramo se coloca en un punto aleatorio, de modo que Marta ya no sabe cuántos mensajes fijó Iris ni cuántos quedan antes o después del revelado. Sigue viendo el tamaño del cubo, las distancias entre mensajes revelados y la longitud de cada texto entregado. El [README](../README.md#qué-protege-y-qué-queda-fuera) indica qué formato emite la aplicación; el detalle está en [INTERCAMBIO §7](INTERCAMBIO.md#7-versión-2-menos-metadatos-en-los-huecos) y en la [decisión 0015](decisions/0015-formato-v2-metadatos.md).

Marta no tiene que fiarse de la aplicación de escritorio: [SealedLines Verify](../verify/README.md) es una segunda implementación, en Node y sin el núcleo Rust, que comprueba los mismos archivos.

```sh
node verify/cli.mjs examples/interop/01-inicial.slines
```

La salida enumera `private` para 01 y 02 y `revealed` para 03, sin cuerpos, y declara su alcance: «Coherencia con el tramo firmado. No acredita autoría, identidad humana, origen ni chat completo».

### 3. «¿A qué se refiere con "eso"?»

La amenaza sola no se entiende. Marta pulsa **Pedir el anterior** sobre la 03 y guarda `solicitud.slines`. La petición contiene la referencia del recibo, un identificador y la posición pedida; no lleva texto, motivo ni datos de contacto.

Iris la abre. La aplicación le enseña el mensaje pedido (02), lo que Marta ya tiene (03) y lo que seguirá privado (01). Puede:

- **Denegar sin respuesta.** La negativa se anota solo en su equipo. No se genera ningún archivo y Marta no recibe ninguna señal.
- **Autorizar solo la 02.** Se guarda `ampliacion.slines`, con el mismo recibo del primer día. No se emite un recibo nuevo.

Marta abre la ampliación. Su visor la acepta porque coincide con el recibo que conservó y con una petición suya pendiente. Ahora lee «Voy a denunciar el vertido» inmediatamente antes de la amenaza, y sabe que esa es la posición contigua anterior del tramo que Iris fijó antes de que nadie le pidiera contexto. La cita médica sigue fuera de todos los archivos.

```sh
node verify/cli.mjs examples/interop/01-inicial.slines \
  examples/interop/02-pedir-contexto.slines \
  examples/interop/03-ampliacion.slines --show-text
```

Si alguien altera un archivo después de la firma, o intenta completar la petición con una ampliación de otro recibo, el visor lo rechaza y conserva la última lectura válida. Los dos casos se pueden probar en el ejemplo de la aplicación (**Comprobar una copia modificada** e **Intentar continuar con otro recibo**).

### 4. Sin red y sin memoria USB

Si Iris y Marta están en el mismo despacho, no hace falta ningún soporte intermedio: Iris pulsa **Mostrar como códigos** y Marta, **Leer con la cámara**. La entrega pasa de una pantalla a la cámara del otro equipo como una secuencia de códigos QR. Son los mismos bytes que el archivo y pasan por la misma verificación. No interviene ninguna red y no queda una copia en un correo ni en una memoria.

Quien vea o grabe la pantalla obtiene lo mismo que con el archivo: lo autorizado y nada más. La cámara solo se enciende con el lector abierto y sus imágenes no se guardan. Detalle en la [decisión 0013](decisions/0013-intercambio-por-codigos.md).

### 5. Si le quitan el equipo

Semanas después, la empresa abre un expediente a Iris y le reclama el portátil.

- **Con el equipo apagado o la aplicación bloqueada**, el almacén es una base SQLCipher cerrada. Sin la frase no se lee. La aplicación se bloquea sola a los cinco minutos sin uso y cuando el sistema notifica el bloqueo o la suspensión de la sesión (la suspensión física de un equipo sigue sin comprobarse; ver [RESULTADOS](RESULTADOS.md)).
- **Si tiene unos segundos**, el **Borrado de pánico** está siempre en la cabecera y no pide la frase: sobrescribe y elimina los almacenes y vuelve a la pantalla inicial sin ningún mensaje.
- **Si la obligan a abrir la aplicación**, escribe su frase de coacción en lugar de la real. Los almacenes de los dos modos se destruyen y se abre uno vacío, con la misma pantalla y el mismo registro que una instalación nueva. No aparece ningún aviso.

Lo que eso no arregla: la entrega que ya tiene Marta sigue existiendo, igual que el archivo exportado del teléfono y las copias de seguridad del sistema. En discos SSD y en sistemas de archivos de copia al escribir, sobrescribir no garantiza que los bloques anteriores desaparezcan. Quien copió el disco antes tiene el almacén real, cifrado, y quien examine las fechas de los archivos verá un almacén creado en ese momento. La [decisión 0014](decisions/0014-borrado-de-panico-y-coaccion.md) recoge los límites completos, incluida la diferencia de tiempo medida.

## Qué no protege

SealedLines no es una herramienta de anonimato ni un certificado. Conviene leer esta lista antes que la anterior.

- **No certifica que el mensaje sea de WhatsApp ni de Telegram.** El archivo exportado es texto y se puede editar antes de importarlo. La firma fija lo que la fuente preparó; no acredita autoría, fechas reales, que el chat esté completo, veracidad ni valor judicial.
- **No identifica a nadie.** La primera clave la aporta quien envía. Cotejar el identificador por otro canal compara referencias; no demuestra quién es la persona.
- **No da anonimato de red.** La aplicación no usa la red, así que tampoco oculta nada en ella. El canal por el que viaja el archivo (correo, mensajería, una memoria) lo elige la persona y deja sus propios rastros.
- **No cifra el archivo de intercambio.** La entrega está firmada, no cifrada: quien la tenga puede leer lo autorizado y reenviarlo.
- **No oculta lo que dicen los textos.** Los alias sustituyen a los nombres de cabecera, pero un nombre, un teléfono o un detalle escritos dentro de un mensaje revelado viajan tal cual y pueden identificar a alguien.
- **No revoca.** Lo entregado, entregado está. Eliminar un expediente local no borra las copias ajenas.
- **No oculta que existe contexto retenido.** En v1 el destinatario ve cuántas posiciones hay y cuáles están privadas. En v2 ve el cubo y las distancias entre lo revelado.
- **No protege un equipo comprometido.** Un sistema con programas espía, capturas de pantalla o registro de teclas queda fuera de lo que la aplicación puede defender.
- **El borrado es razonable, no forense**, y no alcanza a los archivos exportados, a las copias de seguridad ni al registro en archivo si se activó.
- **No hay versión para teléfono.** La conversación se exporta en el teléfono y se trabaja en un ordenador.
- **El importador solo se ha probado con muestras sintéticas.** No se ha verificado con exportaciones de teléfonos reales; el alcance exacto está en [IMPORTADOR](IMPORTADOR.md).

El modelo de amenazas completo, con el inventario de qué dato vive en cada sitio, está en [VALIDACION](VALIDACION.md).

## Cómo repetir el caso

1. En la aplicación: pantalla inicial → **Probar con una conversación ficticia**. Recorre los pasos 2 y 3 en memoria, con el verificador real, sin crear almacenes ni archivos. Guion: [DEMO](DEMO.md).
2. Con archivos: los comandos de Verify de este documento usan los ejemplos públicos del repositorio.
3. De principio a fin con dos almacenes: sigue la [guía de usuario](GUIA.md) con `examples/whatsapp/android.txt` como conversación. Es el mismo chat ficticio de Iris y Álex; su primera línea es un aviso del sistema, que la aplicación trata como barrera, así que el tramo son los tres mensajes siguientes.
