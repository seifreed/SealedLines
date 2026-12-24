# Validación, privacidad y demostración

## 1. Qué protege la aplicación

**Activos.** Texto y metadatos de personas que no han consentido su divulgación, identidad de la fuente, clave de firma, frases de acceso, referencias guardadas, historial de decisiones y mensajes ya compartidos.

**Supuestos.** La persona tiene derecho a utilizar su exportación. Su sistema y el visor funcionan en dispositivos de confianza. La persona controla el canal de intercambio. El primer contacto se coteja externamente si se necesita relacionar el recibo con una fuente concreta. El programa no puede certificar qué ocurrió antes de la importación.

| Situación que importa al usuario | Comportamiento exigido | Límite que debe explicar la guía |
|---|---|---|
| El destinatario solo debe leer las líneas aprobadas | Serializar únicamente la selección revisada y comprobarla antes de guardar. | En el formato v2, el que emite la aplicación, los huecos revelan el cubo de tamaño, las distancias entre mensajes revelados y una cota inferior del tramo, no su tamaño ni dónde empieza o acaba. En los expedientes v1 anteriores revelan sus posiciones y el tamaño exacto del tramo. |
| Se recibe una petición de procedencia incierta | Mostrar la posición y solicitar confirmación del destinatario y del texto. Nunca responder automáticamente. | Una petición no prueba identidad. |
| Cambia el contenido de una entrega | Descartar la entrega entera si falla una firma, una referencia o la comprobación de posiciones. | Una primera clave suministrada por una persona desconocida sigue siendo desconocida. |
| Dos entregas combinadas revelan datos adicionales | Mostrar el acumulado por recibo, incluida cualquier salida con resultado incierto. | El visor puede correlacionar el contenido leído. Otros recibos, capturas y envíos manuales quedan fuera del cálculo. |
| El dispositivo queda sin supervisión | Bloqueo, limpieza de vistas y almacén cifrado. | El sistema puede conservar copias de memoria, historial de archivos, capturas o copias de seguridad. |
| Una fuente desea dejar de compartir | Denegar sin exportar, cancelar y eliminar estado local con aviso. | La información recibida por terceros sigue fuera de su control. |
| Un tercero accede a una copia enviada | Avisar sobre la legibilidad y recomendar un canal privado elegido por las partes. | La firma no cifra el archivo. Ni los alias ni el modo sin conexión ocultan por sí solos a la fuente. |
| Van a retener el equipo o a registrar a la persona | Borrado de pánico sin frase y con confirmación: cierra, sobrescribe y elimina el almacén elegido o los dos, y vuelve a la pantalla inicial sin mensaje. Un fallo parcial se dice y puede repetirse. | No es borrado forense: SSD, APFS, instantáneas y copias de seguridad pueden conservar datos. No alcanza a archivos exportados ni a copias ajenas. |
| Obligan a la persona a abrir la aplicación | Frase de coacción opcional por modo: destruye los dos almacenes y abre uno vacío, con la misma pantalla y el mismo registro que un desbloqueo corriente. El registro de guarda existe siempre y tiene tamaño fijo. | No protege frente a quien ya copió el almacén, conoce la frase real o vigila el equipo. Las fechas de los archivos muestran un almacén recién creado. El tiempo no es constante (unos 30 ms más en la medición). |
| Alguien con acceso a la sesión quiere destruir los datos | El borrado exige confirmación en el núcleo y solo afecta a la carpeta de datos de la aplicación. | Quien usa la sesión del sistema ya podía eliminar los archivos; es un riesgo de disponibilidad. |
| La fuente vuelve a una copia anterior del almacén | Explicar que el historial local puede ser incompleto y verificar la coherencia de los registros disponibles. | No hay un registro central con el que detectar todas las restauraciones. |

### Inventario de datos

| Dato | Durante la revisión | Almacén de fuente | Almacén de visor | Intercambio |
|---|---|---|---|---|
| TXT completo, ruta, etiqueta original, fechas de cabecera | Sesión local transitoria | No | No | No |
| Cuerpos y alias del tramo | Sí | Todos, cifrados | Solo revelados, cifrados | Solo los de esta entrega |
| Clave privada de firma | Solo motor al firmar | Sí, cifrada | No | No |
| Sales y revelaciones | Solo motor | Conjunto completo cifrado | Solo las reveladas | Solo las de esta entrega |
| Posiciones, número total y resúmenes SD-JWT | Al preparar el recibo | Sí | Sí | Recibo en cada entrega. En el formato v2 el número total es un cubo y parte de los resúmenes son relleno |
| Desplazamiento y tamaño real del tramo (v2) | Al preparar el recibo | Sí, deducible de las revelaciones cifradas | No | No |
| Etiqueta privada de destino | Fuente | Sí | No | No |
| Referencia pública, posición e ID de petición | Al gestionar peticiones | Si se importa | Si se genera | Petición y datos correspondientes en la ampliación |
| Frase del almacén | Solo al crear o desbloquear | No como dato recuperable | No como dato recuperable | No |
| Frase de coacción | Solo al guardarla o al desbloquear | Junto al almacén, en un registro de guarda cifrado con ella; no recuperable | Igual, en su propio registro | No |

Un nombre, fecha o dirección escritos dentro del cuerpo se consideran texto literal. La tabla distingue el contenido del mensaje de su cabecera. La vista del destinatario debe enseñar antes de la exportación lo que va a quedar visible.

## 2. Códigos de resultado

| Código | Mensaje al usuario y recuperación |
|---|---|
| `FORMAT` / `VERSION` | «No se puede leer esta entrega» o «Formato de otra versión». No intentar una interpretación alternativa. |
| `LIMIT` | «El archivo supera el límite admitido». Mostrar el límite aplicable. |
| `PROFILE` / `SIGNATURE` | «No se pudo comprobar la entrega». No atribuir intención. Volver a la última vista válida. |
| `UNKNOWN_RECEIPT` | «Falta la entrega inicial de este caso». No crear un caso desde la ampliación. |
| `RECEIPT_CONFLICT` | «La referencia difiere de la que conservas». Mantener ambas separadas y revisar el origen. |
| `COMPARE_MISMATCH` | «Los identificadores no coinciden. Confírmalo con la fuente». Bloquear ampliaciones hasta cotejar correctamente. |
| `REQUEST_MISMATCH` | «No hay una petición pendiente que corresponda a este mensaje». Conservar las peticiones existentes. |
| `ALREADY_APPLIED` | «Ya se había comprobado». Resultado idempotente. |
| `ALREADY_EXPOSED` | «Esa posición ya está autorizada en este expediente». Ofrecer revisar y reenviar la salida original que corresponda. |
| `FILLER` | «Esa posición es de relleno: no hay ningún mensaje que compartir». Solo en la fuente y con el formato v2. No genera archivo ni se comunica al visor. |
| `STALE_PREVIEW` / `LOCKED` | Volver a revisar o desbloquear. Nunca continuar una autorización caducada. |
| `VAULT_OPEN` / `VAULT_ENGINE` | «No se puede abrir el almacén» o «El cifrado local no está disponible». No crear otra base automáticamente. |
| `VAULT_WIPE` / `VAULT_WIPE_RESIDUE` | «No se pudo completar el borrado. El almacén puede seguir en este equipo» o «El almacén ya no se puede abrir, pero quedan archivos sin eliminar». Nunca mostrar la pantalla inicial vacía como si hubiera terminado. Permitir repetirlo. |
| `WRITE_PENDING` | «El archivo podría haberse guardado. Puedes repetir la exportación». Recuperar los mismos bytes. |
| `CANCELLED` | Cancelación normal antes del compromiso. Volver sin archivo nuevo. |

Los códigos `IMP_*` se detallan en el capítulo de importación. Informar de la etapa que ha fallado sin mostrar texto de la entrega rechazada, volcar excepciones o registrar identificadores.

## 3. Matriz de aceptación

Cada ID debe asociarse a una prueba automatizada o a una ficha manual con versión, plataforma, fecha, resultado y evidencia. Los casos de comprobación de formato se limitan a datos ficticios locales. Un fallo de validación conserva el estado anterior en todos los ensayos.

| ID | Preparación y operación | Resultado esperado |
|---|---|---|
| V01 | Validar los cinco esquemas con un motor 2020-12 y los ejemplos con el lector v1 | Estructura válida y rechazo de versiones, tipos y campos no admitidos. |
| V02 | Cargar la primera entrega del ejemplo | Tres posiciones. Solo 03 visible con alias B. Clave sin cotejar. |
| V03 | Verificar el recibo completo por otra vía y reiniciar | Permanece el mismo identificador y el estado de cotejo correcto. |
| V04 | Cotejar una referencia diferente y después la correcta | Se suspenden las acciones hasta que el cotejo sea correcto. No se reemplaza el recibo. |
| V05 | Incorporar una petición local de 02 al ensayo y abrir la ampliación | 02 y 03 visibles, incluso tras reiniciar. 01 permanece privado. |
| V06 | Abrir solo la ampliación en un visor vacío | Se pide la entrega inicial. Sin exposición de mensajes. |
| V07 | Cargar un segundo recibo del mismo contenido | Nuevos ID, emisor, sales y clave. Ninguna transferencia de estado al primer expediente. |
| V08 | En una copia de ensayo cambiar una palabra o mover un mensaje tras la firma | Comprobación fallida. No se incorporan posiciones ni se muestra el cuerpo en la previsualización del visor. |
| V09 | Comprobar una entrega de ensayo cuya selección declarada no corresponde con la presentada | Se rechaza incluso si la firma exterior de prueba es válida. |
| V10 | Procesar un duplicado exacto y después una entrega distinta para la misma petición resuelta | Duplicado idempotente. Conflicto rechazado. |
| V11 | Verificar lotes de una posición, varias no consecutivas, todas y 256 | Selección exacta y huecos conservados. Confirmación adicional cuando queden todas visibles. |
| V12 | Cargar un recibo de desarrollo con índice ausente, repetido, excedido o con etiqueta interna distinta | Rechazo de cada caso. Ninguna compactación de índices. |
| V13 | Revisar documentos con nombre de campo duplicado, profundidad excesiva, clave no admitida o entero mal tipado | Fallo de estructura o límite antes de mostrar contenido. |
| V14 | Solicitar 01, rechazar y volver a abrir la petición en origen | Cero archivos de respuesta. Mostrar decisión previa. El visor no conoce automáticamente la negativa. |
| V15 | Solicitar 02 dos veces, cancelar y abrir la respuesta a la solicitud cancelada | El segundo intento devuelve el mismo ID activo. Tras cancelar no se incorpora la respuesta. Al reactivar, se acepta el mismo archivo y se conserva el ID. |
| V16 | Autorizar posiciones en distinto orden y abrir las respuestas en orden contrario | Todas las aprobadas acaban en su posición original. Sin exposición adicional. |
| V17 | Revisar qué verá el destinatario antes de aprobar el último mensaje privado | Acumulado visible, advertencia de exposición total y segunda confirmación. Cancelar mantiene la privacidad de la última posición. |
| V18 | Cancelar el selector, hacer doble clic y dejar caducar una previsualización, en ensayos separados | La cancelación no crea archivos. Doble clic no duplica. Vista caducada exige revisión. |
| V19 | Cortar el flujo en pruebas controladas antes y después del compromiso y después de escribir | Antes no hay salida. Después la operación es recuperable y el reintento conserva los bytes exactos. |
| V20 | Elegir un destino existente o sin permisos | No sobrescribir. Errores recuperables. El estado de exposición es conservador. |
| V21 | Fallo del motor cifrado, frase errónea y migración interrumpida en copias de ensayo | Sin base en claro, pérdida de datos o sobrescritura silenciosa. Reapertura correcta de la copia válida. |
| V22 | Bloquear, esperar cinco minutos, suspender y cambiar de modo | Se vacían las vistas, se invalida el borrador y se requiere desbloqueo. |
| V23 | Examinar los objetos decodificados y las salidas de prueba con marcadores sintéticos | Cero mensajes privados, claves privadas, rutas, nombres de cabecera o etiquetas privadas fuera del límite previsto. |
| V24 | Recorrer la lista con lector de pantalla y teclado a 200 % | Los huecos carecen de contenido privado accesible. Acciones, confirmaciones, errores y estados se entienden sin color. |
| V25 | Usar cada modo con el dispositivo desconectado y comprobar las conexiones de la aplicación | Todo el flujo funciona. Ninguna conexión externa iniciada por el producto. |
| V26 | Borrar el caso de la fuente y reabrir el visor | En origen desaparece del listado y no se puede ampliar. La copia recibida continúa verificándose. |
| V27 | Intentar operaciones de otro modo en la prueba del servicio de aplicación | Se deniegan en Rust, independientemente de lo que muestre la UI. |
| V28 | Crear una conversación de prueba con el perfil admitido de cada sistema móvil | Contrastar manualmente la interpretación con la conversación ficticia. Publicar las versiones y límites efectivamente comprobados. |
| V29 | Borrado de pánico desde la pantalla de bloqueo y con el almacén abierto, por modo y total; repetirlo con archivos que no se pueden eliminar o con el almacén abierto en otra sesión | Sin confirmación no se borra nada. Tras borrar no queda ningún archivo del almacén ni abre la frase antigua, y la vista es la inicial. Un fallo se comunica, no deja nada a medias sin avisar y el borrado puede repetirse. El borrado sin completar sigue anunciado en cada proyección, aunque la sesión se revoque a la vez, hasta que otro lo complete. |
| V30 | Guardar una frase de coacción, abrir con la frase real, con una incorrecta y con la de coacción, comparando vista, registro y carpeta con una instalación nueva | La frase real y la incorrecta se comportan como antes. La de coacción destruye ambos almacenes y abre uno vacío; vista, eventos y archivos coinciden con los de un desbloqueo corriente. Guardarla o quitarla no deja ningún evento. |

| V29 | Emitir en formato v2 tramos de todos los tamaños de un cubo con el mismo mensaje revelado en la misma posición | Archivos de igual tamaño y recibos idénticos salvo valores aleatorios. Ninguna posición no revelada se distingue por su forma. El desplazamiento cubre su rango y no saca el tramo del cubo. |
| V30 | Abrir, pedir, ampliar y reiniciar un expediente v2; pedir una posición de relleno | Mismo recibo y posiciones del cubo tras reiniciar. La petición sobre relleno no produce archivo ni cambia el expediente de la fuente. |
| V31 | Mezclar versiones entre sobre, entrega y recibo, usar un tamaño que no es un cubo y abrir un archivo v2 con un lector v1 | Rechazo en cada caso, con «Formato de otra versión» en el lector v1 y sin cambio de estado. Los ejemplos y pruebas v1 pasan sin modificarse. |
| V32 | Crear expedientes desde el controlador del escritorio, con un expediente v1 ya guardado en el mismo almacén; reiniciar, ampliar el v1 y leer los dos en el visor | Todo expediente nuevo es v2. El v1 conserva versión, numeración y recibo, y su ampliación sale en v1. Verify valida los archivos que escribe el escritorio. |
| V33 | Entregar desde el escritorio el mismo mensaje de tramos de 1, 2, 9, 15 y 16 mensajes y abrirlos en el visor | Recibo idéntico salvo valores aleatorios y archivo del mismo tamaño; la posición del mensaje varía entre emisiones; el visor ve quince huecos iguales y puede pedir los quince. Con 17 mensajes cambia el cubo. |

Añadir las 18 pruebas IMP del adaptador, las nueve parejas de plataformas, dos reconstrucciones por plataforma y el ensayo de usabilidad. La identificación por categorías permite repetir un subconjunto durante desarrollo. La entrega final requiere evidencia de todos los bloques aplicables.

**Objetivos de rendimiento propuestos.** Medir en una máquina de referencia con cuatro núcleos, SSD, 8 GB de RAM y el sistema identificado. Con la aplicación ya abierta, presupuesto de tres segundos para el primer resumen de 10 MiB y de dos segundos para verificar una entrega de 256 mensajes cortos. Medir diez veces, publicar mediana y máximo. Informar por separado del tiempo de desbloqueo. Evitar bloqueos perceptibles del hilo de interfaz y mantener cancelación visible en operaciones largas. Son presupuestos de producto, no resultados medidos.

## 4. Demostración de 90 segundos

| Tiempo | Acción ante el jurado | Qué debe quedar claro |
|---|---|---|
| 0–10 s | Enseñar dos equipos desconectados. Presentar una conversación ficticia con una amenaza y un dato privado. | «Quiero que entiendas la amenaza sin enseñarte mi vida privada». |
| 10–25 s | Seleccionar el tramo y compartir solamente el tercer mensaje. Mover el archivo por un medio local. | La fuente ve el alcance antes de guardar. |
| 25–40 s | Abrir la entrega en el visor y conservar el recibo: un mensaje entre dieciséis posiciones. Pedir el anterior. | «¿A qué se refiere con eso?» |
| 40–58 s | Mostrar el acumulado en origen. Aprobar solo el mensaje pedido y trasladar la ampliación. | El primer mensaje continúa fuera de los archivos enviados. |
| 58–72 s | Abrir la respuesta frente al recibo conservado. Leer «Voy a denunciar el vertido». | Mismo recibo y posición inmediatamente anterior. |
| 72–82 s | Abrir una copia ficticia modificada preparada para la prueba. | El visor la rechaza y conserva la lectura válida. |
| 82–90 s | Mostrar la explicación de límites y los huecos: el mensaje no entregado no se distingue del relleno. | Se comprueba coherencia con el tramo fijado. El origen se investiga por separado. |

La prueba en directo usa un caso generado por la aplicación para que la petición y la ampliación correspondan. Los vectores estáticos del paquete se usan para la interoperabilidad. No vincular una respuesta prefabricada a una petición aleatoria nueva.
