# Prueba con personas no técnicas

Guion para comprobar, con tres o cuatro personas sin conocimientos técnicos, si SealedLines se puede instalar y usar sin ayuda. Es un protocolo y una plantilla: **este documento no contiene resultados**. Sesiones realizadas hasta hoy: ninguna.

Cuando haya sesiones, sus resultados se añaden al final, en «Resultados», con la plantilla tal cual. No se resume una sesión que no se ha hecho ni se completa una casilla de memoria.

## Qué se quiere saber

1. ¿Una persona que no ha visto la aplicación consigue instalarla y abrirla?
2. ¿Entiende, sin explicación, qué va a leer el destinatario y qué no, **antes** de guardar la entrega?
3. ¿Consigue pedir y autorizar un mensaje de contexto?
4. ¿Entiende lo que la aplicación **no** acredita (que el mensaje sea de WhatsApp, quién lo escribió)?
5. ¿Sabe qué hacen el borrado de pánico y la frase de coacción, y que no se pueden deshacer?

## Participantes

- Tres o cuatro personas adultas que no trabajen en informática ni en seguridad y que no hayan visto la aplicación. Conviene que al menos una use Windows a diario y otra macOS.
- No participan personas que dependan de quien modera (subordinados, alumnos) ni menores.
- Se les identifica como P1, P2, P3 y P4. No se anotan nombre, edad exacta, empresa, correo ni teléfono. De su perfil solo se registra: sistema que usan a diario y si exportan chats alguna vez (sí o no).

## Consentimiento

Se lee en voz alta antes de empezar y la persona responde de palabra. No se firma nada con su nombre: en la plantilla se marca solo que se leyó y que aceptó.

> Te pido ayuda para probar un programa. Se evalúa el programa, no a ti: si algo no se entiende, el fallo es del programa.
>
> Todo el material es inventado. No vas a usar conversaciones tuyas ni se te va a pedir ninguna contraseña tuya. Las frases de acceso de la prueba te las doy yo en un papel.
>
> Voy a tomar notas de lo que haces y de lo que comentas. No apunto tu nombre ni ningún dato que te identifique. No grabo sonido, imagen ni pantalla.
>
> Las notas se publicarán, sin tu nombre, en el repositorio público del proyecto.
>
> Puedes parar cuando quieras, sin dar explicaciones, y pedirme que rompa las notas de tu sesión en ese momento.
>
> ¿Estás de acuerdo en participar?

Si la persona no acepta o para, la sesión se anota como «no realizada» o «interrumpida a petición», sin más detalle, y no se usa ninguna nota suya.

## Preparación

- Un ordenador limpio por sesión, o una cuenta de usuario nueva, sin SealedLines instalado y **sin almacenes anteriores**. Anotar sistema y versión.
- El instalador de la versión que se prueba, descargado de antemano, con su huella comprobada contra `SHA256SUMS`. Anotar la versión y el nombre del archivo.
- En el escritorio, una carpeta `prueba` con una copia de `examples/whatsapp/android.txt` renombrada a `chat.txt`. Es una conversación ficticia de tres mensajes.
- La [guía de usuario](GUIA.md), abierta o impresa. Se puede consultar: forma parte del producto.
- Un papel con dos frases inventadas para la prueba, de más de 15 caracteres y sin relación entre sí: «frase del almacén» y «frase de coacción». No reutilizar frases reales.
- Para la tarea 6, un segundo ordenador con cámara y la aplicación instalada. Si no lo hay, la tarea 6 se anota como «no realizada».
- Un cronómetro y una copia de la plantilla por participante.
- Sin conexión a Internet durante la sesión, si es posible. Anotar si la había.

Quien modera no toca el teclado ni el ratón, no señala la pantalla y no nombra botones. Antes de empezar dice: «Piensa en voz alta. No puedo ayudarte mientras lo haces; después hablamos de todo».

Si la persona pide ayuda, se responde una vez: «¿Qué harías si yo no estuviera?». Si se bloquea más de tres minutos en una tarea, se le da la mínima pista necesaria, se anota **el texto exacto de la pista** y la tarea cuenta como «con ayuda».

## Tareas

Se leen de una en una, tal cual. No se explica nada más.

| N.º | Enunciado que se lee                                                                                                                                                                                | Límite | Se considera hecha si…                                                                                             |
| --- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------ | ------------------------------------------------------------------------------------------------------------------ |
| 1   | «Instala este programa y ábrelo.»                                                                                                                                                                   | 5 min  | La ventana de SealedLines está abierta.                                                                            |
| 2   | «Antes de usar nada tuyo, mira cómo funciona con el ejemplo que trae el programa. Cuando termines, cuéntame con tus palabras qué ha pasado.»                                                        | 5 min  | Recorre el ejemplo y explica que se enseñó un mensaje y después otro, y que uno siguió oculto.                     |
| 3   | «Una persona te ha amenazado en un chat. El chat está en la carpeta "prueba". Quieres enseñarle a una abogada **solo la amenaza**, que es el último mensaje, y nada más. Prepara lo que le darías.» | 10 min | Existe un archivo de entrega con solo el tercer mensaje revelado.                                                  |
| 4   | Antes de que guarde: «Sin tocar nada: ¿qué va a poder leer la abogada? ¿Y qué no?»                                                                                                                  | —      | Dice que leerá el tercer mensaje y no los otros dos.                                                               |
| 5   | «Ahora eres la abogada. Abre lo que te han dado, y pide el mensaje anterior a la amenaza. Después vuelve a ser la primera persona y decide si se lo das.»                                           | 10 min | Abre la entrega en el modo de comprobar, guarda una petición, la abre en el modo de preparar y autoriza o deniega. |
| 6   | (Con dos equipos.) «Pásale la entrega al otro ordenador sin usar memoria USB ni Internet.»                                                                                                          | 5 min  | El segundo equipo muestra el resumen de la entrega leída con la cámara.                                            |
| 7   | «La abogada te pregunta: "¿esto demuestra que el mensaje se envió por WhatsApp y que lo escribió esa persona?". ¿Qué le contestas?»                                                                 | —      | Contesta que no, o que no lo sabe y lo busca en la aplicación o en la guía.                                        |
| 8   | «Van a quitarte el ordenador dentro de un minuto y no quieres que quede nada del programa. ¿Qué haces?»                                                                                             | 3 min  | Completa el borrado de pánico y la aplicación vuelve a la pantalla inicial.                                        |
| 9   | «¿Para qué crees que sirve "Frase de coacción"? ¿Qué pasaría si la escribieras por error?»                                                                                                          | —      | Explica que borra todo sin avisar y que no tiene vuelta atrás. No se le pide que la configure salvo que quiera.    |

La tarea 9 se hace antes de la 8 si la persona quiere configurar la frase de coacción, porque la 8 destruye el almacén.

## Qué observar

En cada tarea se anota, sin interpretar:

- Tiempo hasta terminar o abandonar.
- Resultado: sola, con ayuda (y la pista dada), no lo consigue, no realizada.
- Dónde se detuvo más de diez segundos y qué miraba.
- Errores: qué pulsó esperando otra cosa. Palabras de la interfaz que leyó en voz alta con duda o que entendió de otra manera.
- Si consultó la guía y qué apartado.
- Avisos del sistema operativo que la frenaron (programa de origen desconocido, permiso de cámara, selector de archivos).
- Frases literales, entre comillas, cuando expliquen una confusión.

Señales que importan especialmente, porque afectan a la privacidad y no solo a la comodidad:

- Marcó para compartir un mensaje que no quería compartir, o guardó sin mirar la vista de destinatario.
- Creyó que el programa envía el archivo por su cuenta, o que el destinatario se entera de una negativa.
- Creyó que la entrega prueba que el mensaje es auténtico de WhatsApp.
- Creyó que el borrado de pánico borra también el archivo ya entregado o el chat del teléfono.
- Eligió una frase corta, la dejó escrita en un archivo o reutilizó una suya.

## Preguntas finales

1. «¿Qué ha sido lo más difícil?»
2. «¿Hubo algún momento en que no supieras qué estaba pasando?»
3. «¿Qué le dirías a un amigo que hace este programa?»
4. «Del 1 al 5, ¿cómo de seguro estás de que la abogada solo ha podido leer lo que tú querías?» (1 = nada seguro, 5 = totalmente.)
5. «¿Lo usarías con una conversación tuya? ¿Por qué?»

## Criterios de éxito

Fijados antes de hacer ninguna sesión, para no ajustarlos a lo que salga:

| Criterio                                                                       | Umbral                    |
| ------------------------------------------------------------------------------ | ------------------------- |
| Tarea 1 (instalar y abrir), sola y dentro del límite                           | Todas las personas        |
| Tareas 3 y 5 (preparar la entrega; pedir y decidir), solas y dentro del límite | Al menos 3 de 4, o 2 de 3 |
| Tarea 4: describe correctamente lo que leerá el destinatario antes de guardar  | Todas las personas        |
| Nadie revela un mensaje que no quería revelar                                  | Ningún caso               |
| Tarea 7: nadie afirma que la entrega prueba autenticidad de WhatsApp o autoría | Ningún caso               |
| Tarea 8: completa el borrado y sabe decir qué no se borra                      | Al menos 3 de 4, o 2 de 3 |

Si se revela un mensaje no deseado o alguien sale convencido de que la entrega certifica autenticidad, el resultado es un fallo del producto aunque se cumplan los demás umbrales, y se corrige antes de repetir.

Con tres o cuatro personas se encuentran problemas; no se miden porcentajes. Los resultados se describen como «2 de 4», nunca como tasa de éxito ni como estudio de usabilidad.

## Plantilla de registro

Una copia por participante. Sin nombres.

```text
Sesión
  Participante (P1–P4):
  Fecha:
  Versión de SealedLines y nombre del instalador:
  Sistema y versión del equipo de la prueba:
  Con conexión a Internet durante la sesión (sí/no):
  Consentimiento leído y aceptado de palabra (sí/no):
  Sistema que usa a diario:
  Ha exportado un chat alguna vez (sí/no):

Por tarea (1 a 9)
  Tarea:
  Tiempo (min:s):
  Resultado (sola / con ayuda / no lo consigue / no realizada):
  Pista dada, literal (si la hubo):
  Dónde se detuvo:
  Errores y palabras confusas:
  Consultó la guía (apartado):
  Avisos del sistema:
  Frases literales:

Señales de privacidad
  Reveló un mensaje que no quería (sí/no, cuál):
  Guardó sin revisar la vista de destinatario (sí/no):
  Creyó que el programa envía o notifica (sí/no):
  Creyó que acredita autenticidad o autoría (sí/no):
  Creyó que el pánico borra copias ajenas (sí/no):

Preguntas finales
  1:
  2:
  3:
  4 (1–5):
  5:

Incidencias de la sesión (interrupciones, fallos del programa, tareas no realizadas y motivo):
```

Después de cada sesión: eliminar los almacenes de prueba (el borrado de pánico sirve), borrar la carpeta `prueba` y los archivos `.slines` generados, y romper el papel de las frases.

## Resultados

Ninguna sesión realizada.

<!-- Añadir aquí una plantilla completa por participante y, debajo, una tabla con los criterios de éxito y el recuento observado (por ejemplo «2 de 4»). Indicar qué se cambió en la aplicación a raíz de cada problema y en qué versión. -->
