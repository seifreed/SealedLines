# Demostración con datos ficticios

Guion objetivo de 90 segundos, todavía sin vídeo ni medición con participantes. La demo usa el circuito real en memoria. No hace falta importar archivos ni abrir almacenes para este recorrido.

| Tiempo objetivo | Acción | Qué debe quedar claro |
|---|---|---|
| 00–10 s | Inicio → Probar con una conversación ficticia | 03 visible; 01 y 02 son huecos |
| 10–20 s | Leer la amenaza y preguntar a qué se refiere «eso» | Solo se conoce el tramo preparado, no el chat completo |
| 20–35 s | Pedir el anterior: 02 | Acumulado: 03 previo, 02 propuesto, 01 privado; porcentaje de mensajes, no anonimato |
| 35–45 s | Denegar sin respuesta | Decisión local: no se crea una respuesta ni se notifica al visor |
| 45–60 s | Pedir otra vez y Compartir solo el 02 | 02 y 03 visibles con el mismo identificador; 01 sigue privado |
| 60–75 s | Comprobar copia modificada; intentar continuar con otro recibo | El verificador rechaza, conserva referencia/lectura y permite regresar con foco |
| 75–90 s | Examinar información del destinatario y salir | Solo archivos autorizados y petición; sin identidad humana acreditada ni revocación |

Antes de grabar: compila desde el commit candidato, verifica el sello local y usa únicamente la ventana del ejemplo. Oculta notificaciones y no grabes escritorio, selectores, rutas, frases ni otras aplicaciones. No desactives protecciones del sistema. El montaje no debe sustituir una verificación real por un texto añadido.

Capturas previstas: entrega inicial y ampliación, con título de ejemplo visible. Si se capturan errores o consentimiento, conserva 01 privado y evita códigos/identificadores de casos reales. Anota revisión, plataforma, estado y alcance junto a cada captura. No se presentan capturas como estudio de usabilidad.

## Repetir con archivos y dos instalaciones

Sigue la [guía](GUIA.md): importar el TXT sintético Android, seleccionar el tramo de tres mensajes, revisar y compartir solo 03. Llevar inicial al visor, guardar una petición para 02 y trasladarla a la fuente. Autorizar solo 02 y llevar la ampliación al visor que conserva su recibo y petición local. Reiniciar antes de incorporarla. Resultado: 02 nuevo, 03 conservado, 01 privado; duplicado sin cambio.

El traslado es consciente y manual por un canal privado. En dos equipos, desconecta la red durante el recorrido después de instalar dependencias y aplicaciones. Registra por separado qué sistema se ejecutó y qué pareja se verificó. No uses los archivos fijos como una petición local propia del visor. Para auditar solo su correspondencia, puedes utilizar [Verify](../verify/README.md), cuyo alcance no incluye el estado persistente del visor.
