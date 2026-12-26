# Importación local de conversaciones

El motor Rust convierte un archivo que la fuente puede exportar (un TXT de WhatsApp o el JSON de un chat de Telegram Desktop) en un tramo ordenado y revisable. La unidad que la persona elige es el **tramo completo**. La selección de los mensajes que se van a mostrar al destinatario ocurre después. Si se eligen los mensajes 11 y 13 para mostrar, el tramo debe contener también el 12.

El adaptador de TXT admite las dos formas de cabecera de «Exportar chat» de WhatsApp (Android, con guion; iOS, con corchetes) en las variantes de fecha y hora de la sección 3. Las dos entradas de referencia de la sección 2 siguen siendo el contrato original y no cambian. Las etiquetas Android e iOS describen la forma de la línea: no identifican el dispositivo ni demuestran que el contenido provenga de WhatsApp. La sección 7 describe el adaptador de Telegram y por qué Signal queda fuera.

## 1. Contrato del importador

| Elemento | Regla |
|---|---|
| Entrada | Un único archivo regular local, UTF-8 estricto, con o sin BOM inicial. La extensión decide la fuente, sin distinguir mayúsculas: `.txt` para WhatsApp y `.json` para un chat de Telegram Desktop. El usuario elige el archivo en el dispositivo. |
| Tamaño | Hasta 10 MiB inclusive, es decir, 10 485 760 bytes, incluidos BOM y saltos de línea. Detener la lectura en el byte adicional. |
| Registros | Hasta 50 000 cabeceras inclusive. Contar también eventos y marcadores. Las continuaciones pertenecen al registro anterior. |
| Tramo | De 1 a 256 entradas de texto consecutivas inclusive. Ningún hueco interno, selección salteada ni cruce de barreras. |
| Cuerpo seleccionado | Hasta 8 192 bytes en UTF-8 tras la conversión de saltos de línea. Contar los saltos internos. El cuerpo debe contener al menos un carácter distinto de espacio en blanco. Además, escrito como cadena JSON, que es como viaja en su revelación, no puede pasar de 16 384 bytes sin contar las comillas: solo puede incumplirlo un cuerpo con caracteres de control distintos del salto de línea y el tabulador, que ocupan ahí seis bytes cada uno. |
| Participantes | Hasta 26 etiquetas distintas en el tramo. Cada una recibe un alias de una sola letra, de A a Z. |
| Resultado lógico | Secuencia de triples en memoria con posición local entera, alias y texto literal. No establece el esquema de intercambio. |

Usar un único descriptor de lectura y una instantánea en memoria. Analizar y confirmar a partir de los mismos bytes. Un cambio posterior del archivo en disco no sustituye la vista revisada. Para incorporar un cambio hay que importar otra vez. Impedir que el proceso de presentación envíe una ruta arbitraria o sustituya el texto al confirmar.

No admitir directorios, archivos comprimidos, dispositivos, URL ni adjuntos. Si la exportación llegó en ZIP, indicar que la persona puede extraer localmente solo el TXT antes de abrirlo. Si la aplicación de origen no ofrece exportación, finalizar el flujo. No abrir WhatsApp, sus bases de datos, enlaces del chat ni archivos mencionados.

## 2. Dos entradas de referencia

Ambos ejemplos son ficticios. El primer registro es un evento anterior al tramo. El salto de línea tras la última frase es opcional.

**Android, perfil con guion**

```text
21/12/26, 9:14 - Aviso del sistema
21/12/26, 9:15 - Iris: La cita es el martes.
21/12/26, 9:16 - Iris: Voy a denunciar el vertido.
21/12/26, 9:16 - Álex: Si haces eso, no vuelvas mañana.
```

**iOS, perfil con corchetes**

```text
[21/12/2026, 09:14:00] Aviso del sistema
[21/12/2026, 09:15:00] Iris: La cita es el martes.
[21/12/2026, 09:16:02] Iris: Voy a denunciar el vertido.
[21/12/2026, 09:16:02] Álex: Si haces eso, no vuelvas mañana.
```

Al confirmar las tres últimas entradas, ambos ejemplos producen exactamente los mismos datos lógicos.

| Posición local | Alias | Cuerpo |
|---:|:---:|---|
| 1 | A | La cita es el martes. |
| 2 | A | Voy a denunciar el vertido. |
| 3 | B | Si haces eso, no vuelvas mañana. |

La fuente podrá revelar primero 3 y luego 2. El texto y el alias de 1 quedan fuera de esas revelaciones. En la interfaz se puede mostrar `03` para alinear los números. El valor interno es el entero 3.

## 3. Lectura determinista

1. Validar tamaño y codificación. Rechazar NUL, UTF-8 inválido y CR aislado. Quitar un único BOM al inicio. Convertir CRLF a LF. El último LF del archivo, si existe, es un separador final. Conservar cualquier salto adicional como parte del cuerpo correspondiente. Procesar por líneas sin generar un objeto por cada línea vacía.
2. Reconocer una cabecera únicamente al inicio de una línea física. Admitir hasta dos marcas U+200E o U+200F antes de una cabecera válida. Conservarlas cuando formen parte de una continuación. La primera cabecera fija la forma de todo el archivo: perfil (guion o corchetes), separador de fecha, año al principio o al final, coma o no tras la fecha y reloj de 12 o de 24 horas. Rechazar texto anterior a ella, salvo líneas vacías. Si aparece una cabecera válida con otra forma, detener la importación.
3. Aplicar las reglas de la tabla inferior. La hora y la fecha se usan durante la revisión. Conservar siempre el orden físico, incluidos empates y retrocesos de hora. Nunca ordenar, fusionar ni deduplicar por contenido o fecha.
4. Si hay cabecera, abrir registro nuevo. Dividir el resto una sola vez por la primera secuencia exacta `: ` para separar la etiqueta y el cuerpo. No recortar el cuerpo. Una etiqueta vacía o compuesta solo de espacios, o la ausencia del separador, produce una barrera. Si el resto contiene varios separadores, señalarlo para que se confirme dónde empieza el texto. No inferir automáticamente la identidad de nadie. De la etiqueta solo se retiran las marcas de dirección de sus extremos (U+200E, U+200F, U+202A a U+202E y U+2066 a U+2069), que WhatsApp añade alrededor de nombres y teléfonos.
5. Una línea sin cabecera continúa el registro anterior, incluidos los saltos y espacios de las líneas vacías. Una línea que parezca una cabecera con fecha u hora no admitidas requiere atención especial. Si comienza por un corchete opcional y tres campos de 1 a 4 dígitos separados por barras, puntos o guiones, seguidos de coma o espacio y una hora con dos puntos, detener con `IMP_HEADER` si falla la gramática. Así se evita adjuntar una entrada dudosa al mensaje previo.
6. Clasificar los registros y comprobar los límites antes de confirmar. Un evento que abarque varias líneas conserva sus continuaciones dentro de la misma barrera.

| Regla | Forma admitida |
|---|---|
| Fecha | Tres campos de dígitos ASCII con el mismo separador entre ellos: `/`, `.` o `-`. Con el año al final: dos campos de uno o dos dígitos y un año de dos o cuatro (`D/M/AA`, `M/D/AAAA`, `DD.MM.AA`, `DD-MM-AAAA`). Con el año al principio: cuatro dígitos, mes y día (`AAAA-MM-DD`, `AAAA/M/D`). Validar el calendario gregoriano. Para validar `AA`, usar 2000 + AA y mostrar el año original. |
| Orden de día y mes | Con el año al principio el orden es año, mes, día. En otro caso lo decide una prueba del propio archivo (ver «Orden de día y mes»). |
| Entre fecha y hora | Una coma opcional y un único espacio, que puede ser U+0020, U+00A0 o U+202F. |
| Hora | `H:MM` o `H:MM:SS`. Reloj de 24 horas: hora de 0 a 23. Reloj de 12 horas: hora de 1 a 12 seguida, con un espacio opcional (U+0020, U+00A0 o U+202F), de `AM`/`PM`, `am`/`pm`, `a.m.`/`p.m.` o `a. m.`/`p. m.` (el espacio interior puede ser cualquiera de los tres). 12 a. m. es medianoche y 12 p. m. mediodía. Minutos y segundos de 00 a 59. |
| Android | Fecha y hora, separador literal ` - `, resto de la línea. |
| iOS | Corchete de apertura, fecha y hora, corchete de cierre, un espacio y resto de la línea. |
| Cuerpo | Conservar tal cual mayúsculas, signos, acentos, emojis, tabulaciones y espacios. No aplicar normalización Unicode, sustitución de nombres ni correcciones ortográficas. |

### Orden de día y mes

`3/4/26` puede ser el 3 de abril o el 4 de marzo. El importador no lo adivina:

1. Un campo mayor que 12 no puede ser un mes. Si en alguna cabecera del archivo el primer campo supera 12, todo el archivo es día/mes. Si lo supera el segundo, todo el archivo es mes/día. Es la única prueba que se acepta, porque es la única que no puede equivocarse.
2. Si aparecen las dos pruebas a la vez, el archivo es contradictorio y se rechaza con `IMP_HEADER`.
3. Si en todas las cabeceras el día y el mes coinciden (`5/5`, `6/6`), el orden no cambia nada y no se pregunta.
4. Si no hay prueba, la sesión queda sin orden. Revisar un tramo devuelve `IMP_DATE_ORDER` hasta que la persona elige entre las dos lecturas de una fecha del propio archivo. La interfaz se lo pregunta en la pantalla de revisión, con esa fecha como ejemplo. La elección puede cambiarse; cada cambio invalida la revisión anterior y los registros llevan el aviso «Fecha ambigua».
5. El orden que demuestra el archivo no puede cambiarse a mano.

No se usan indicios como «la fecha no debería retroceder»: un historial puede venir desordenado y ese indicio sí puede equivocarse. El orden solo afecta a la revisión (fecha mostrada, validez del calendario y aviso de retroceso). Las fechas nunca se guardan ni viajan.

### Barreras

Marcar como no seleccionables los registros sin remitente interpretable, los cuerpos vacíos, demasiado largos o cuya revelación no cabría y los marcadores reconocidos de multimedia, adjunto o mensaje eliminado. Para clasificar marcadores únicamente, trabajar sobre una copia de la primera línea del cuerpo, ignorando espacios y U+200E en los extremos y diferencias entre mayúsculas y minúsculas.

Los marcadores se comparan con la primera línea del cuerpo sin espacios ni U+200E/U+200F en los extremos, sin distinguir mayúsculas y sin el punto final. La lista está en `crates/protocol/src/transcript/markers.rs` y cubre castellano, inglés, catalán, alemán, francés, italiano y portugués:

| Clase | Ejemplos en castellano e inglés |
|---|---|
| Multimedia omitido en Android | `<Multimedia omitido>`, `<Archivo omitido>`, `<Media omitted>`, `<Se omitió el mensaje de voz de reproducción única.>`, `<Video note omitted>` |
| Multimedia omitido en iOS, por tipo | `imagen omitida`, `Video omitido`, `audio omitido`, `sticker omitido`, `GIF omitido`, `documento omitido`, `Tarjeta de contacto omitida`, `image omitted`… |
| Adjunto incluido en iOS | Cuerpo que empieza por `<adjunto:`, `<attached:`, `<adjunt:`, `<Anhang:`… |
| Adjunto incluido en Android | Primera línea que termina en `(archivo adjunto)`, `(file attached)`, `(fitxer adjunt)`… El pie de foto va en la línea siguiente y queda dentro de la barrera. |
| Ubicación | `ubicación: https://maps.google.com/…`, `location: https://maps.google.com/…` |
| Mensaje eliminado | `Se eliminó este mensaje.`, `Eliminaste este mensaje.`, `This message was deleted`, `You deleted this message` |

Además, en el perfil iOS todo cuerpo que empieza por U+200E es barrera: iOS antepone esa marca a lo que escribe la aplicación (avisos de cifrado y de grupo, marcadores y adjuntos), que en iOS llevan autor. En Android los avisos de sistema no llevan autor y ya son barrera por eso; allí la marca solo produce el aviso de caracteres invisibles.

Un mensaje editado no es barrera. WhatsApp añade al final del cuerpo una marca (`<Se editó este mensaje.>`, `<This message was edited>` y equivalentes). El cuerpo se conserva literal, con su marca, y el registro lleva el aviso «Mensaje editado». La exportación solo contiene la última versión del texto.

La lista es deliberadamente finita. Quedan sin reconocer, entre otros, los avisos de eliminación por un administrador, los avisos de sistema que contienen `: `, las encuestas y los marcadores de idiomas no listados (en gallego y euskera las exportaciones de Android observadas usan los marcadores en inglés; en iOS no hay datos). Mostrar durante la revisión la opción «Marcar como evento o adjunto» para esos casos.

Si el intervalo cruza una barrera, indicar su ubicación y pedir otro comienzo o final. No saltar la entrada, sustituirla por texto inventado ni presentar lo que la rodea como mensajes adyacentes. Un registro largo o un marcador situado fuera del tramo no impide seleccionar otra zona válida.

## 4. Revisión humana y fijación

- Mostrar la cabecera original, el orden de fecha en uso y cómo se ha fijado, la fuente detectada, las líneas de origen y los límites propuestos de cada mensaje. Facilitar búsqueda local y una vista paginada. Una línea dentro de un mensaje podría coincidir exactamente con una cabecera válida. El TXT por sí solo no permite resolverlo en todos los casos.
- Señalar continuaciones, fechas cuyo orden eligió la persona, retrocesos de hora, mensajes editados o reenviados, delimitadores múltiples, caracteres bidireccionales o invisibles relevantes y autores que solo difieran por espacios, mayúsculas o normalización Unicode. Renderizar texto inerte con aislamiento bidireccional. Permitir ver los caracteres de control con sus códigos sin modificar el cuerpo. Las URL no son activas. No cargar previsualizaciones.
- Exigir confirmación de los límites, de los participantes y de las advertencias del tramo. Si la separación entre autor y cuerpo es incorrecta, o dos personas comparten una etiqueta indistinguible, detener la confirmación y permitir cambiar el tramo o cancelar. El MVP no incluye edición libre del texto ni resolución automática de homónimos.
- Asignar A a la primera etiqueta exacta del tramo, B a la siguiente nueva y así sucesivamente. Una repetición exacta reutiliza su letra. La igualdad se compara por bytes UTF-8 de la etiqueta interpretada. Mostrar el resultado a la fuente para su aceptación. Las etiquetas del resto del archivo no cuentan.
- Numerar desde 1 dentro del tramo. Cualquier cambio de extremos o barreras invalida las confirmaciones y vistas previas anteriores. Después de fijarlo, una selección distinta requiere otro tramo. Nunca recalcular las posiciones según el subconjunto revelado.
- Antes de fijar, presentar la misma vista de texto y alias que se usará posteriormente. Advertir «Los nombres, teléfonos u otros datos escritos dentro de los mensajes seguirán visibles si compartes esos mensajes». Excluir de la vista del destinatario el nombre del archivo, las etiquetas originales, las fechas de cabecera y los números de línea. La longitud del tramo y las posiciones reservadas sí pueden revelar contexto.
- Transferir al almacenamiento cifrado únicamente los triples del tramo y los datos de funcionamiento que defina la especificación principal. No persistir el TXT de entrada, su ruta, su huella global, la tabla de nombres, los índices originales, las fechas de cabecera ni las decisiones de análisis. El fichero de origen sigue bajo control de la persona en su ubicación original.
- Al confirmar, cancelar, sustituir la importación, bloquear la sesión o producirse un error irrecuperable, liberar los búferes y limpiar las vistas temporales y referencias del proceso de presentación. Evitar volcados, registros de contenido, almacenamiento web, cachés persistentes y rutas recientes gestionadas por la aplicación. La liberación de memoria no garantiza el borrado físico de todas las copias del sistema.

## 5. Errores estables

Son códigos internos (`ImportError::code()`). El núcleo entrega además una frase fija en castellano por código (`ImportError::message()`), que es lo que ve la persona: nunca el código. Los errores carecen de trozos del mensaje, etiquetas o rutas.

Cuando el archivo no se puede leer (`IMP_INPUT`, `IMP_SIZE`, `IMP_ENCODING`, `IMP_HEADER`, `IMP_COUNT`, `IMP_JSON`), la interfaz añade una ayuda para personas no técnicas: qué ha pasado, qué archivo se esperaba, cómo exportar el chat desde WhatsApp sin archivos multimedia y desde Telegram Desktop, y que no se ha guardado nada. El núcleo decide qué fallos la merecen y lo dice en la proyección: `help` vale `{"topic":"import","reason":…}` con el motivo (`input`, `size`, `encoding`, `header`, `count`, `json`), o nulo. La interfaz no interpreta el texto ni el código; `error_code` queda para el diagnóstico ([decisión 0019](decisions/0019-la-proyeccion-decide.md)).

| Código | Resultado y recuperación |
|---|---|
| `IMP_INPUT` | Extensión no admitida, archivo inexistente, ilegible o que no es un archivo regular. Elegir un TXT o un JSON local. |
| `IMP_SIZE` | Límite de bytes superado. No procesar una copia truncada. |
| `IMP_ENCODING` | Codificación o salto de línea no admitido. Pedir una exportación UTF-8 compatible. |
| `IMP_HEADER` | Sin cabeceras, preámbulo desconocido, mezcla de formas, cabecera inválida o pruebas contradictorias del orden de día y mes. |
| `IMP_COUNT` | Exceso de registros. Detener en la cabecera 50 001. |
| `IMP_RANGE` | Intervalo vacío, discontinuo, fuera de límites o de más de 256 entradas. Corregir la selección. |
| `IMP_BARRIER` | Evento, contenido no textual, vacío o demasiado largo. Mostrar el motivo y proponer otros extremos. |
| `IMP_PARTICIPANTS` | Más de 26 etiquetas en el intervalo. Elegir un tramo menor. |
| `IMP_REVIEW` | Revisión pendiente o desactualizada, o tramo aceptado sin alguna de las tres confirmaciones (límites, participantes, advertencias). Volver a la previsualización y confirmarlas; la conversación y la revisión siguen en memoria. |
| `IMP_DATE_ORDER` | El archivo no demuestra el orden de día y mes y la persona aún no lo ha indicado, o se intenta cambiar un orden que el archivo sí demuestra. |
| `IMP_JSON` | El JSON no es válido, supera la profundidad admitida, no es un chat de Telegram o es la exportación de una cuenta completa. |

## 6. Matriz de aceptación

Implementar pruebas automatizadas a partir de los dos textos de referencia. Los límites de tamaño se generan en memoria con mensajes sintéticos. Para medir solo un límite, mantener válidos los demás o comprobar el error en la etapa indicada. Las pruebas de extremo a extremo verifican también el contenido visible real y la ausencia de datos en cada salida, no solo el estado del botón.

| ID | Entrada o acción | Resultado comprobable |
|---|---|---|
| IMP-01 | Ambos ejemplos, LF y CRLF, con y sin BOM o salto final | Tres triples idénticos a la tabla, con posiciones 1, 2, 3 y alias A, A, B. |
| IMP-02 | Seleccionar solo la última entrada | Posición 1, alias A. Fuera del tramo no se conserva ninguna etiqueta. |
| IMP-03 | Añadir al cuerpo `Parte: uno`, dos LF y `  fin ` | Se preservan los dos LF, los espacios y el segundo delimitador. Se requiere revisión. |
| IMP-04 | Dos mensajes idénticos a igual hora y un tercero con hora anterior | Tres entradas en orden físico. La última muestra aviso. |
| IMP-05 | Fecha `3/4/26` y luego `29/2/25` en casos separados | La primera no demuestra el orden: `IMP_DATE_ORDER` hasta que la persona elige; después se revisa con aviso. La segunda produce `IMP_HEADER`. |
| IMP-06 | Bytes inválidos, NUL o CR aislado en tres casos independientes | `IMP_ENCODING`. Ningún tramo persistido. |
| IMP-07 | Exactamente 10 485 760 bytes y luego un byte más | El primer caso pasa el control de tamaño. El segundo produce `IMP_SIZE`. |
| IMP-08 | 50 000 y 50 001 cabeceras válidas | El primero carga. El segundo produce `IMP_COUNT` sin aceptación parcial. |
| IMP-09 | 0, 1, 256 y 257 entradas seleccionadas. También una selección salteada | Solo pasan 1 y 256. El resto produce `IMP_RANGE`. |
| IMP-10 | Cuerpo con `é` precompuesta 4 096 veces y luego un byte ASCII más | 8 192 bytes se admiten. 8 193 producen `IMP_BARRIER` al seleccionar la entrada. Un cuerpo de 2 730 caracteres U+0001 y cuatro letras se admite; con una letra más produce `IMP_BARRIER`. |
| IMP-11 | Intercalar `<Multimedia omitido>` o un evento sin remitente | Prohibido cruzarlo. Los dos lados por separado pueden seleccionarse. |
| IMP-12 | 26 y 27 etiquetas distintas | A a Z en el primero. `IMP_PARTICIPANTS` en el segundo. |
| IMP-13 | Mezclar los dos perfiles o introducir una fecha de formato dudoso al inicio de línea | `IMP_HEADER`. No se concatena la línea sospechosa al cuerpo anterior. |
| IMP-14 | Modificar los extremos después de revisar o sustituir el TXT en disco | El cambio de extremos exige nueva revisión. El cambio en disco no altera la instantánea. |
| IMP-15 | Incluir centinelas distintos en ruta, etiqueta, cabecera, cuerpo previo y cuerpo privado de posición 1 | Ninguno figura en la entrega inicial de 3 ni en la ampliación de 2. Solo el cuerpo privado del tramo puede permanecer en el depósito cifrado. |
| IMP-16 | Nombre o teléfono escrito dentro del cuerpo, HTML literal y enlace | Se ve exactamente el texto seleccionado. Hay advertencia de privacidad, sin ejecución ni peticiones de red. |
| IMP-17 | Cancelar en revisión, bloquear y volver a abrir | Se descarta el estado transitorio. La aplicación no genera copias en claro ni modifica el original. |
| IMP-18 | Confirmar los ejemplos, mostrar 3 y más tarde 2 | Las posiciones y los alias de las entradas reveladas son estables. El texto y el autor de 1 siguen sin aparecer. |

| IMP-19 | Una muestra por formato de `examples/whatsapp/` contra `esperado-formatos.json` | Perfil, orden de fecha, barreras, avisos de edición y los tres triples de referencia. Seis muestras negativas producen `IMP_HEADER`. |
| IMP-20 | Veinte variantes de cabecera y trece formas no admitidas | Las primeras dan la misma etiqueta y cuerpo. Las segundas producen `IMP_HEADER` sin adjuntarse al mensaje previo. 12 a. m. y 12 p. m. ordenan bien. |
| IMP-21 | Archivos con y sin prueba del orden de día y mes | El archivo decide cuando puede y no admite cambio manual. Sin prueba se pregunta; cambiar la respuesta invalida la revisión. |
| IMP-22 | Marcadores por idioma, texto parecido a un marcador, editados y avisos de iOS | Los marcadores son barrera; el texto corriente no. El editado conserva el cuerpo literal con aviso. |
| IMP-23 | `examples/telegram/` contra su `esperado.json` | Mismos triples de referencia. Servicio, foto, sticker y autor nulo son barrera. El texto con formato se concatena literal. |
| IMP-24 | Límites y casos negativos del JSON de Telegram | Tamaño, profundidad, recuento, claves repetidas, JSON truncado, caracteres de control y homónimos con identificador distinto. |
| IMP-25 | Los once códigos | Código estable y frase en castellano que no contiene el código. |

## 7. Formatos probados y fuentes

### WhatsApp

Cada fila es una muestra sintética de `examples/whatsapp/` con su prueba. Las columnas de región indican dónde se ha documentado esa forma; no son una promesa de compatibilidad con esa región.

| Muestra | Forma de cabecera | Documentada en | Prueba |
|---|---|---|---|
| `android.txt` | `21/12/26, 9:15 - ` | Android, es-ES | IMP-01 |
| `ios.txt` | `[21/12/2026, 09:15:00] ` con BOM y CRLF | iOS, regiones con día/mes y coma | IMP-01 |
| `android-es-12h.txt` | `21/12/2026, 9:15␣a.␣m. - ` con U+202F | Android, es-US, ca-ES | IMP-19 |
| `android-en-us.txt` | `12/21/26, 9:15␣AM - ` con U+202F, mes primero | Android, en-US | IMP-19 |
| `android-de.txt` | `21.12.26, 09:15 - ` | Android, de-DE | IMP-19 |
| `android-pt-br.txt` | `21/12/2026 09:15 - ` sin coma | Android, pt-BR | IMP-19 |
| `android-guiones.txt` | `21-12-26 09:15 - ` con BOM y CRLF | Analizadores abiertos | IMP-19 |
| `android-es-marcas.txt` | Aviso sin autor, multimedia, adjunto con pie, eliminados, editado, ubicación, teléfono con U+202A/U+202C | Android, castellano | IMP-19 |
| `ios-en-us.txt` | `[12/21/26, 9:15:00␣AM] ` con U+202F y aviso con autor y U+200E | iOS, en-US | IMP-19 |
| `ios-ca.txt` | `[21/12/26 9:15:00] ` sin coma | iOS, ca-ES, fr-FR | IMP-19 |
| `ios-de.txt` | `[21.12.26, 09:15:00] ` con CRLF | iOS, región con puntos | IMP-19 |
| `ios-iso.txt` | `[2026-12-21, 09:15:00] ` año primero | iOS, región con año primero | IMP-19 |
| `ios-es-marcas.txt` | Reloj de 12 horas con `p.` U+00A0 `m.`, U+200E inicial, multimedia por tipo, adjunto, eliminado, editado | iOS, castellano | IMP-19 |
| `fecha-ambigua.txt` | `3/4/26, 9:15 - ` sin prueba del orden | — | IMP-19, IMP-21 |
| `multilinea.txt`, `barrera.txt` | Continuaciones y barrera | — | IMP-03, IMP-11 |
| `mezcla.txt`, `reloj-mezclado.txt`, `separadores-mezclados.txt`, `fecha-contradictoria.txt`, `hora-12h-invalida.txt`, `periodo-del-dia.txt`, `no-reconocido.txt` | Negativos | — | IMP-13, IMP-19 |

Formas reales que **no** se admiten y se rechazan con `IMP_HEADER` en lugar de interpretarse:

- Periodo del día en palabras en lugar de a. m./p. m. (alemán ` nachm.`, francés ` après-midi`, portugués ` da tarde`, euskera con sufijos en inglés).
- Hora con puntos (`21.25.15`) o con una palabra entre fecha y hora (finés `klo`).
- Fechas con espacios tras cada punto (`13. 6. 2018.`) y escrituras no latinas de dígitos o indicadores.

Una forma real que el importador **lee mal**: el año de dos dígitos al principio (`26/12/21`, documentado en Android con región eu-ES) es indistinguible de día/mes/año y se lee como tal. Las fechas solo se muestran en la revisión y no se guardan, pero la persona debe saberlo: la cabecera original se muestra siempre.

Ninguna de estas muestras procede de un teléfono real. Antes de anunciar compatibilidad con una versión concreta, probar una exportación de un chat ficticio creado en esa versión y registrar únicamente el sistema operativo, idioma, versión, perfil y resultado de la prueba.

### Telegram Desktop

Se importa el `result.json` de **un chat** exportado con «Exportar historial del chat» en formato JSON. Muestra: `examples/telegram/result.json`. Pruebas: IMP-23 e IMP-24.

| Elemento | Regla |
|---|---|
| Tamaño y codificación | Los mismos que el TXT: 10 MiB, UTF-8 estricto, BOM opcional, sin NUL. |
| Profundidad | Hasta 12 niveles de objetos y listas, comprobados sobre los bytes antes de analizar. Las llaves y corchetes dentro de una cadena no cuentan. |
| Forma | El objeto raíz debe tener `messages`. Si tiene `chats` es la exportación de una cuenta completa y se rechaza: hay que exportar un solo chat. Una clave repetida en un mensaje invalida el archivo. |
| Recuento | Hasta 50 000 mensajes. Uno más rechaza el archivo entero. |
| Registro | Cada elemento de `messages`, en el orden del archivo. La cabecera mostrada es `date` si tiene la forma `AAAA-MM-DDTHH:MM:SS`. |
| Etiqueta | `from`. Si es nula, vacía, de más de 256 bytes o con caracteres de control, el registro es barrera. Dos personas con el mismo nombre y distinto `from_id` reciben alias distintos y el aviso de etiquetas parecidas. |
| Cuerpo | `text`. Si es una lista, se concatena el texto literal de cada fragmento (`{type, text}`) sin formato ni enlaces activos. `\r\n` se convierte en `\n`; un `\r` aislado o un NUL rechazan el archivo con `IMP_ENCODING`. |
| Barreras | `type` distinto de `message` (servicio, no soportado), autor no interpretable, cuerpo vacío y cualquier mensaje con una clave que no sea propia de un mensaje de solo texto: foto, archivo, sticker, encuesta, contacto, ubicación o una clave desconocida. Una foto con pie es barrera aunque el pie se muestre en la revisión. |
| Avisos | Editado (`edited`), reenviado (`forwarded_from`: el alias es de quien reenvía, no del autor original), retroceso de hora y caracteres invisibles. |

Las claves compatibles con un mensaje de solo texto son `id`, `type`, `date`, `date_unixtime`, `from`, `from_id`, `text`, `text_entities`, `edited`, `edited_unixtime`, `reply_to_message_id`, `reply_to_peer_id`, `forwarded_from`, `forwarded_from_id`, `saved_from`, `author`, `via_bot` y `reactions`. La lista es cerrada para fallar hacia la barrera: una versión futura de Telegram que añada una clave convertirá esos mensajes en barreras visibles, no en texto mal interpretado. No se ha probado con una exportación de una aplicación real.

### Signal: fuera de alcance

A diciembre de 2026 Signal no ofrece una exportación de un chat a un formato de texto documentado:

- Signal Desktop («Export chat history») y Signal iOS («Export Chats») exportan **toda la cuenta** a una carpeta con un `main.jsonl` que vuelca los marcos internos del formato de copia de seguridad. No hay especificación pública de ese JSONL ni artículo de ayuda que lo describa, y los mensajes temporales no se incluyen.
- En Signal Android la exportación por conversación existe solo como opción interna de laboratorio, no disponible para usuarios.
- Las copias de seguridad de Signal están cifradas y sirven para restaurar, no para leer.

Inventar un formato o depender de un volcado interno sin especificación contradice las reglas del proyecto. Además, ese archivo contiene todos los chats de la persona, lo contrario de elegir un tramo. Signal queda fuera hasta que exista una exportación por chat documentada y estable.

## Referencias de compatibilidad

Fuentes consultadas el 23 de diciembre de 2026 para las formas de cabecera, las marcas invisibles y los marcadores:

- [whatsapp-chat-parser](https://github.com/Pustur/whatsapp-chat-parser) de Pustur: gramática de cabeceras y casos de prueba ([parser.ts](https://github.com/Pustur/whatsapp-chat-parser/blob/master/src/parser.ts), [parser.test.ts](https://github.com/Pustur/whatsapp-chat-parser/blob/master/tests/parser.test.ts)), incluido el espacio U+202F antes de `PM`.
- [WhatsR](https://github.com/gesiscss/WhatsR) de GESIS: tablas de formatos de fecha por región y de marcadores por idioma, que sus autores declaran extraídas de exportaciones nativas de Android e iPhone ([TimestampFormats.csv](https://github.com/gesiscss/WhatsR/blob/HEAD/inst/extdata/parser/TimestampFormats.csv), [Languages.csv](https://github.com/gesiscss/WhatsR/blob/HEAD/inst/extdata/parser/Languages.csv)).
- [whatstk](https://github.com/lucasrodes/whatstk): combinaciones de cabecera admitidas y límites conocidos, como las líneas de continuación con forma de cabecera y la inferencia silenciosa del orden de fecha ([hformat.rst](https://github.com/lucasrodes/whatstk/blob/main/docs/source/getting_started/hformat.rst), [limitations.rst](https://github.com/lucasrodes/whatstk/blob/main/docs/source/getting_started/limitations.rst)).
- [chat-analytics](https://github.com/mlomb/chat-analytics): marcadores de multimedia por idioma y analizador de Telegram ([WhatsApp.ts](https://github.com/mlomb/chat-analytics/blob/main/pipeline/parse/parsers/WhatsApp.ts), [Telegram.d.ts](https://github.com/mlomb/chat-analytics/blob/main/pipeline/parse/parsers/Telegram.d.ts)).
- [Telegram Desktop](https://github.com/telegramdesktop/tdesktop/blob/dev/Telegram/SourceFiles/export/output/export_output_json.cpp): código que escribe `result.json`.
- Signal: cadenas de interfaz de [Signal Desktop](https://github.com/signalapp/Signal-Desktop/blob/main/_locales/en/messages.json) y [Signal iOS](https://github.com/signalapp/Signal-iOS/blob/main/Signal/translations/en.lproj/Localizable.strings), y la ayuda [Backup and Restore Messages](https://support.signal.org/hc/en-us/articles/360007059752-Backup-and-Restore-Messages), que solo describe copias cifradas.

Lo que no se ha podido verificar en una fuente primaria: la marca de mensaje editado en Android en idiomas distintos del inglés (se reconoce la misma cadena que en iOS) y los marcadores de iOS en gallego y euskera. El cuerpo de la ayuda oficial de WhatsApp no pudo leerse de forma automática.

[Ayuda de WhatsApp sobre exportación](https://faq.whatsapp.com/1180414079177245/) y [guía de lectura de un TXT exportado](https://chat-recap.com/es/guias/abrir-chat-exportado-whatsapp). Los ejemplos y los límites de este documento definen la compatibilidad ofrecida por el MVP. Antes de anunciar compatibilidad con una versión concreta, probar una exportación de un chat ficticio creado en esa versión y registrar únicamente el sistema operativo, idioma, versión, perfil y resultado de la prueba.
