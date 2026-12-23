# Importación local de conversaciones

El motor Rust convierte un TXT que la fuente puede exportar en un tramo ordenado y revisable. La unidad que la persona elige es el **tramo completo**. La selección de los mensajes que se van a mostrar al destinatario ocurre después. Si se eligen los mensajes 11 y 13 para mostrar, el tramo debe contener también el 12.

Este adaptador admite dos perfiles sintácticos acotados. Son convenciones del MVP para texto en español con día antes del mes y reloj de 24 horas. Las etiquetas Android e iOS sirven de orientación. El formato de una línea no identifica el dispositivo ni demuestra que el contenido provenga de WhatsApp.

## 1. Contrato del importador

| Elemento | Regla |
|---|---|
| Entrada | Un único archivo regular local con extensión `.txt` sin distinguir mayúsculas, UTF-8 estricto, con o sin BOM inicial. El usuario elige el archivo en el dispositivo. |
| Tamaño | Hasta 10 MiB inclusive, es decir, 10 485 760 bytes, incluidos BOM y saltos de línea. Detener la lectura en el byte adicional. |
| Registros | Hasta 50 000 cabeceras inclusive. Contar también eventos y marcadores. Las continuaciones pertenecen al registro anterior. |
| Tramo | De 1 a 256 entradas de texto consecutivas inclusive. Ningún hueco interno, selección salteada ni cruce de barreras. |
| Cuerpo seleccionado | Hasta 8 192 bytes en UTF-8 tras la conversión de saltos de línea. Contar los saltos internos. El cuerpo debe contener al menos un carácter distinto de espacio en blanco. |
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
2. Reconocer una cabecera únicamente al inicio de una línea física. Admitir un U+200E opcional antes de una cabecera válida. Conservarlo cuando forme parte de una continuación. La primera cabecera fija el perfil. Rechazar texto anterior a ella, salvo líneas vacías. Si aparece una cabecera válida del otro perfil, detener la importación.
3. Aplicar las reglas de la tabla inferior. La hora y la fecha se usan durante la revisión. Conservar siempre el orden físico, incluidos empates y retrocesos de hora. Nunca ordenar, fusionar ni deduplicar por contenido o fecha.
4. Si hay cabecera, abrir registro nuevo. Dividir el resto una sola vez por la primera secuencia exacta `: ` para separar la etiqueta y el cuerpo. No recortar el cuerpo. Una etiqueta vacía o compuesta solo de espacios, o la ausencia del separador, produce una barrera. Si el resto contiene varios separadores, señalarlo para que se confirme dónde empieza el texto. No inferir automáticamente la identidad de nadie.
5. Una línea sin cabecera continúa el registro anterior, incluidos los saltos y espacios de las líneas vacías. Una línea que parezca una cabecera con fecha u hora no admitidas requiere atención especial. Si comienza por un corchete opcional y tres campos de 1 a 4 dígitos separados por barras, puntos o guiones, seguidos de coma o espacio y una hora con dos puntos, detener con `IMP_HEADER` si falla la gramática. Así se evita adjuntar una entrada dudosa al mensaje previo.
6. Clasificar los registros y comprobar los límites antes de confirmar. Un evento que abarque varias líneas conserva sus continuaciones dentro de la misma barrera.

| Regla | Forma admitida |
|---|---|
| Fecha | `D/M/AA` o `D/M/AAAA`. Día y mes con uno o dos dígitos ASCII. Validar el calendario gregoriano. Para validar `AA`, usar 2000 + AA y mostrar el año original. |
| Hora | `H:MM` o `H:MM:SS`. Hora de 0 a 23 con uno o dos dígitos. Minutos y segundos de 00 a 59. |
| Android | Fecha, coma y un espacio, hora, separador literal ` - `, resto de la línea. |
| iOS | Corchete de apertura, fecha, coma y un espacio, hora, corchete de cierre, un espacio y resto de la línea. |
| Cuerpo | Conservar tal cual mayúsculas, signos, acentos, emojis, tabulaciones y espacios. No aplicar normalización Unicode, sustitución de nombres ni correcciones ortográficas. |

### Barreras

Marcar como no seleccionables los registros sin remitente interpretable, los cuerpos vacíos o demasiado largos y los marcadores reconocidos de multimedia, adjunto o mensaje eliminado. Para clasificar marcadores únicamente, trabajar sobre una copia de la primera línea del cuerpo, ignorando espacios y U+200E en los extremos y diferencias entre mayúsculas y minúsculas.

El conjunto mínimo de comparación incluye `<Multimedia omitido>`, `<Media omitted>`, `imagen omitida`, `vídeo omitido`, `audio omitido`, `sticker omitido`, `documento omitido`, `Se eliminó este mensaje.` y `Eliminaste este mensaje.`. También tratar como barrera las líneas que empiecen por `<adjunto:` o `<attached:`. La lista es deliberadamente finita. Mostrar durante la revisión la opción «Marcar como evento o adjunto» para casos que falten.

Si el intervalo cruza una barrera, indicar su ubicación y pedir otro comienzo o final. No saltar la entrada, sustituirla por texto inventado ni presentar lo que la rodea como mensajes adyacentes. Un registro largo o un marcador situado fuera del tramo no impide seleccionar otra zona válida.

## 4. Revisión humana y fijación

- Mostrar la fecha en orden día/mes, el perfil, las líneas de origen y los límites propuestos de cada mensaje. Facilitar búsqueda local y una vista paginada. Una línea dentro de un mensaje podría coincidir exactamente con una cabecera válida. El TXT por sí solo no permite resolverlo en todos los casos.
- Señalar continuaciones, fechas ambiguas, retrocesos de hora, delimitadores múltiples, caracteres bidireccionales o invisibles relevantes y autores que solo difieran por espacios, mayúsculas o normalización Unicode. Renderizar texto inerte con aislamiento bidireccional. Permitir ver los caracteres de control con sus códigos sin modificar el cuerpo. Las URL no son activas. No cargar previsualizaciones.
- Exigir confirmación de los límites, de los participantes y de las advertencias del tramo. Si la separación entre autor y cuerpo es incorrecta, o dos personas comparten una etiqueta indistinguible, detener la confirmación y permitir cambiar el tramo o cancelar. El MVP no incluye edición libre del texto ni resolución automática de homónimos.
- Asignar A a la primera etiqueta exacta del tramo, B a la siguiente nueva y así sucesivamente. Una repetición exacta reutiliza su letra. La igualdad se compara por bytes UTF-8 de la etiqueta interpretada. Mostrar el resultado a la fuente para su aceptación. Las etiquetas del resto del archivo no cuentan.
- Numerar desde 1 dentro del tramo. Cualquier cambio de extremos o barreras invalida las confirmaciones y vistas previas anteriores. Después de fijarlo, una selección distinta requiere otro tramo. Nunca recalcular las posiciones según el subconjunto revelado.
- Antes de fijar, presentar la misma vista de texto y alias que se usará posteriormente. Advertir «Los nombres, teléfonos u otros datos escritos dentro de los mensajes seguirán visibles si compartes esos mensajes». Excluir de la vista del destinatario el nombre del archivo, las etiquetas originales, las fechas de cabecera y los números de línea. La longitud del tramo y las posiciones reservadas sí pueden revelar contexto.
- Transferir al almacenamiento cifrado únicamente los triples del tramo y los datos de funcionamiento que defina la especificación principal. No persistir el TXT de entrada, su ruta, su huella global, la tabla de nombres, los índices originales, las fechas de cabecera ni las decisiones de análisis. El fichero de origen sigue bajo control de la persona en su ubicación original.
- Al confirmar, cancelar, sustituir la importación, bloquear la sesión o producirse un error irrecuperable, liberar los búferes y limpiar las vistas temporales y referencias del proceso de presentación. Evitar volcados, registros de contenido, almacenamiento web, cachés persistentes y rutas recientes gestionadas por la aplicación. La liberación de memoria no garantiza el borrado físico de todas las copias del sistema.

## 5. Errores estables

Son códigos internos. La interfaz los traduce a castellano sencillo. Las líneas o cantidades necesarias para corregir un problema solo se muestran en la sesión local. Los errores carecen de trozos del mensaje, etiquetas o rutas.

| Código | Resultado y recuperación |
|---|---|
| `IMP_INPUT` | Archivo incompatible o ilegible. Elegir un TXT local. |
| `IMP_SIZE` | Límite de bytes superado. No procesar una copia truncada. |
| `IMP_ENCODING` | Codificación o salto de línea no admitido. Pedir una exportación UTF-8 compatible. |
| `IMP_HEADER` | Sin cabeceras, preámbulo desconocido, mezcla de formatos o cabecera inválida. Indicar la línea y los perfiles admitidos. |
| `IMP_COUNT` | Exceso de registros. Detener en la cabecera 50 001. |
| `IMP_RANGE` | Intervalo vacío, discontinuo, fuera de límites o de más de 256 entradas. Corregir la selección. |
| `IMP_BARRIER` | Evento, contenido no textual, vacío o demasiado largo. Mostrar el motivo y proponer otros extremos. |
| `IMP_PARTICIPANTS` | Más de 26 etiquetas en el intervalo. Elegir un tramo menor. |
| `IMP_REVIEW` | Revisión pendiente o desactualizada. Volver a la previsualización. |

## 6. Matriz de aceptación

Implementar pruebas automatizadas a partir de los dos textos de referencia. Los límites de tamaño se generan en memoria con mensajes sintéticos. Para medir solo un límite, mantener válidos los demás o comprobar el error en la etapa indicada. Las pruebas de extremo a extremo verifican también el contenido visible real y la ausencia de datos en cada salida, no solo el estado del botón.

| ID | Entrada o acción | Resultado comprobable |
|---|---|---|
| IMP-01 | Ambos ejemplos, LF y CRLF, con y sin BOM o salto final | Tres triples idénticos a la tabla, con posiciones 1, 2, 3 y alias A, A, B. |
| IMP-02 | Seleccionar solo la última entrada | Posición 1, alias A. Fuera del tramo no se conserva ninguna etiqueta. |
| IMP-03 | Añadir al cuerpo `Parte: uno`, dos LF y `  fin ` | Se preservan los dos LF, los espacios y el segundo delimitador. Se requiere revisión. |
| IMP-04 | Dos mensajes idénticos a igual hora y un tercero con hora anterior | Tres entradas en orden físico. La última muestra aviso. |
| IMP-05 | Fecha `3/4/26` y luego `29/2/25` en casos separados | La primera se interpreta como 3 de abril y se revisa. La segunda produce `IMP_HEADER`. |
| IMP-06 | Bytes inválidos, NUL o CR aislado en tres casos independientes | `IMP_ENCODING`. Ningún tramo persistido. |
| IMP-07 | Exactamente 10 485 760 bytes y luego un byte más | El primer caso pasa el control de tamaño. El segundo produce `IMP_SIZE`. |
| IMP-08 | 50 000 y 50 001 cabeceras válidas | El primero carga. El segundo produce `IMP_COUNT` sin aceptación parcial. |
| IMP-09 | 0, 1, 256 y 257 entradas seleccionadas. También una selección salteada | Solo pasan 1 y 256. El resto produce `IMP_RANGE`. |
| IMP-10 | Cuerpo con `é` precompuesta 4 096 veces y luego un byte ASCII más | 8 192 bytes se admiten. 8 193 producen `IMP_BARRIER` al seleccionar la entrada. |
| IMP-11 | Intercalar `<Multimedia omitido>` o un evento sin remitente | Prohibido cruzarlo. Los dos lados por separado pueden seleccionarse. |
| IMP-12 | 26 y 27 etiquetas distintas | A a Z en el primero. `IMP_PARTICIPANTS` en el segundo. |
| IMP-13 | Mezclar los dos perfiles o introducir una fecha de formato dudoso al inicio de línea | `IMP_HEADER`. No se concatena la línea sospechosa al cuerpo anterior. |
| IMP-14 | Modificar los extremos después de revisar o sustituir el TXT en disco | El cambio de extremos exige nueva revisión. El cambio en disco no altera la instantánea. |
| IMP-15 | Incluir centinelas distintos en ruta, etiqueta, cabecera, cuerpo previo y cuerpo privado de posición 1 | Ninguno figura en la entrega inicial de 3 ni en la ampliación de 2. Solo el cuerpo privado del tramo puede permanecer en el depósito cifrado. |
| IMP-16 | Nombre o teléfono escrito dentro del cuerpo, HTML literal y enlace | Se ve exactamente el texto seleccionado. Hay advertencia de privacidad, sin ejecución ni peticiones de red. |
| IMP-17 | Cancelar en revisión, bloquear y volver a abrir | Se descarta el estado transitorio. La aplicación no genera copias en claro ni modifica el original. |
| IMP-18 | Confirmar los ejemplos, mostrar 3 y más tarde 2 | Las posiciones y los alias de las entradas reveladas son estables. El texto y el autor de 1 siguen sin aparecer. |

## Referencias de compatibilidad

[Ayuda de WhatsApp sobre exportación](https://faq.whatsapp.com/1180414079177245/) y [guía de lectura de un TXT exportado](https://chat-recap.com/es/guias/abrir-chat-exportado-whatsapp). Los ejemplos y los límites de este documento definen la compatibilidad ofrecida por el MVP. Antes de anunciar compatibilidad con una versión concreta, probar una exportación de un chat ficticio creado en esa versión y registrar únicamente el sistema operativo, idioma, versión, perfil y resultado de la prueba.
