# Demostración con datos ficticios

Recorrido de 90 segundos para mostrar cómo se comparte un mensaje, se pide contexto y se rechaza una copia alterada. Los GIF del README son ilustraciones con datos ficticios, no grabaciones ni pruebas con participantes. La demo integrada usa el verificador real en memoria y el formato v2; sus tres mensajes ocupan posiciones contiguas dentro de un recibo de dieciséis. El punto inicial cambia en cada sesión, por lo que también cambian los números visibles. No hace falta importar archivos ni abrir almacenes.

| Tiempo objetivo | Acción                                                         | Qué debe quedar claro                                                                                                          |
| --------------- | -------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------ |
| 00–10 s         | Inicio → Probar con una conversación ficticia                  | Un mensaje visible entre dieciséis posiciones; los otros dos mensajes y el relleno son huecos iguales                          |
| 10–20 s         | Leer la amenaza y preguntar a qué se refiere «eso»             | Solo se conoce el tramo preparado, no el chat completo                                                                         |
| 20–35 s         | Pedir el anterior                                              | Acumulado de la fuente, solo sus tres mensajes: el entregado, el propuesto y uno privado; porcentaje de mensajes, no anonimato |
| 35–45 s         | Denegar sin respuesta                                          | Decisión local: no se crea una respuesta ni se notifica al visor                                                               |
| 45–60 s         | Pedir otra vez y compartir solo el mensaje pedido              | Dos mensajes contiguos visibles con el mismo identificador; el primero del tramo sigue privado y no se distingue del relleno   |
| 60–75 s         | Comprobar copia modificada; intentar continuar con otro recibo | El verificador rechaza, conserva referencia/lectura y permite regresar con foco                                                |
| 75–90 s         | Examinar información del destinatario y salir                  | Solo archivos autorizados y petición; sin identidad humana acreditada ni revocación                                            |

Para grabar un vídeo de la aplicación: compila desde el commit candidato, verifica el sello local y captura solo la ventana del ejemplo. Oculta notificaciones. No muestres el escritorio, selectores, rutas, frases ni otras aplicaciones; no desactives protecciones del sistema ni añadas texto que presente una verificación simulada como real.

Capturas previstas: entrega inicial y ampliación, con título de ejemplo visible. Si se capturan errores o consentimiento, conserva privado el primer mensaje y evita códigos/identificadores de casos reales. Anota revisión, plataforma, estado y alcance junto a cada captura. No se presentan capturas como estudio de usabilidad.

## Repetir con archivos y dos instalaciones

Sigue la [guía](GUIA.md): importar el TXT sintético Android, seleccionar el tramo de tres mensajes, revisar y compartir solo el tercero. Llevar inicial al visor, guardar con «Pedir el anterior» una petición del segundo y trasladarla a la fuente. Autorizar solo ese y llevar la ampliación al visor que conserva su recibo y petición local. Reiniciar antes de incorporarla. Resultado: el segundo nuevo, el tercero conservado, el primero privado entre los huecos de relleno; duplicado sin cambio.

El traslado es consciente y manual por un canal privado. En dos equipos, desconecta la red durante el recorrido después de instalar dependencias y aplicaciones. Registra por separado qué sistema se ejecutó y qué pareja se verificó. No uses los archivos fijos como una petición local propia del visor. Para auditar solo su correspondencia, puedes utilizar [Verify](../verify/README.md), cuyo alcance no incluye el estado persistente del visor.
