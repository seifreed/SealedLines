# 0030 · Intercambios en curso, formularios con sujeto y doradas compartidas

2026-12-24. Cuarta auditoría, hallazgos 1 a 10 de la interfaz. Cambia el contrato IPC: dos campos nuevos en la proyección y un campo nuevo en dos acciones. No cambia formatos de archivo, esquemas ni ejemplos. Los cambios observables están al final.

## Motivo

- **El rechazo de una acción duraba un segundo.** `status` devuelve la proyección sin fallo, y la interfaz sustituía la proyección entera con cada respuesta: el motivo y la ayuda de una importación fallida desaparecían con el siguiente sondeo. Además solo se aplicaba la última respuesta enviada, así que la respuesta de una acción se tiraba si la ventana recuperaba el foco mientras seguía en curso, y «ocupado» era un booleano que apagaba la primera acción en terminar.
- **Lo escrito pasaba de una cosa a otra.** Los formularios se vaciaban con reglas por pantalla («al cambiar de pantalla», «al bloquear»), y el identificador tecleado para un expediente aparecía en el siguiente, el tramo de un archivo en otro y la etiqueta de un destinatario en el borrador del próximo.
- **Un extremo del tramo no se podía vaciar**: el formulario guardaba un número y `Number("")` es 0.
- **La interfaz deducía**: paginaba con lo tecleado en la búsqueda, no con la búsqueda que produjo la lista, y calculaba qué posiciones están autorizadas filtrando las líneas.
- **Dos redes para lo mismo.** `ui/src/ipc/decided.test.ts` repetía con expresiones regulares sobre las fuentes las reglas de `lint/decided.js`, y una de ellas obligaba a juntar en `lib/figures.ts` cifras que no tenían nada que ver entre sí.
- **El contrato se probaba leyendo Rust.** Las pruebas de la interfaz extraían literales de `crates/desktop/tests/*.rs` y reimplementaban `format!`.
- **Los diálogos nativos nombraban su filtro en castellano**, escrito en Rust, en contra de la [decisión 0026](0026-mensajes-por-clave.md).

## Decisión

1. **Los intercambios en curso tienen modelo propio** (`ui/src/state/exchanges.ts`). Cada intercambio tiene un origen:

   | Origen   | Quién                                                                  | Ocupa la interfaz            | Su respuesta                    |
   | -------- | ---------------------------------------------------------------------- | ---------------------------- | ------------------------------- |
   | `person` | La persona lo pidió                                                    | Sí, hasta la última en curso | Es el resultado de lo que pidió |
   | `stream` | La interfaz lo repite por ella (imágenes de la cámara)                 | No                           | También es un resultado         |
   | `probe`  | La interfaz pregunta por su cuenta (sondeo, actividad, volver a mirar) | No                           | No trae el resultado de nada    |

   Reglas, todas en ese módulo:
   - Lo que no pide la persona no sale mientras haya otro intercambio en curso.
   - Una respuesta de fondo se descarta si la persona pidió algo después de que saliera: puede traer el estado anterior a la acción o callar su fallo. El siguiente sondeo vuelve a preguntar.
   - Las respuestas se atienden en orden de petición: una respuesta, o un fallo, más antigua que la última atendida se descarta. Pedir bloquear, pánico o salir del modo invalida todo lo anterior en cuanto se pide, y retira la vista en el acto; el bloqueo que anuncia el núcleo invalida lo que esté en curso. (Revisión del 2026-12-24: antes dos acciones a la vez se aplicaban en el orden en que respondían, y una respuesta atrasada podía repintar contenido tras bloquear.)
   - El fallo y la ayuda de una acción siguen a la vista hasta el resultado de la siguiente. Una consulta que calla no los borra; si la consulta saca a la persona de donde estaba (otra pantalla, el bloqueo), se retiran, igual que los fallos propios de la interfaz.
   - Descubrir la vista no se adelanta a la acción en curso: espera a que no quede ninguna y entonces pregunta (`refresh`).

   `Act` recibe el origen (`"stream"`, `"probe"`) en lugar de un booleano. El núcleo no cambia: sigue respondiendo a `status` sin fallo.

2. **Cada formulario tiene un sujeto** (`ui/src/state/useForms.ts`). El sujeto es de qué trata lo escrito, y se calcula de la proyección: el expediente abierto (su recibo), la vista de consentimiento (su identificador), el archivo en revisión (mientras se revisa o se confirma su tramo), el borrador (también mientras se revisa su entrega), la lista que produjo la búsqueda vigente, el almacén que se va a abrir. Un formulario se vacía en cuanto su sujeto cambia o desaparece, en el mismo render que trae la proyección nueva. Con el almacén bloqueado solo queda la frase. Una tabla con una entrada por pantalla dice de qué se escribe en cada una: una pantalla nueva no compila hasta decidirlo.

   Los formularios se parten para que cada uno tenga un solo sujeto: `search` y `span` (antes `import`), `recipient` y `draft` (antes `draft`).

3. **El tramo guarda lo tecleado.** `span.start` y `span.end` son el texto del campo, o nulo si la persona no lo ha tocado; entonces se propone el primer registro apto. Un campo vaciado es `""` y se queda vacío. Solo se pide la revisión si los dos nombran un registro.

4. **La proyección trae lo que la interfaz deducía.**
   - `import.query`: la búsqueda que produjo la lista. Pasar de página pide otra página de esa búsqueda; el campo la enseña hasta que se teclea otra.
   - `preview.authorized`: las posiciones del acumulado que quedarían autorizadas.

5. **Una sola red contra descuidos.** Se retiran `decided.test.ts` y la regla `FIXED_FIGURE`. Las reglas de `lint/decided.js` siguen, dichas como lo que son; la comprobación de que el tipo impide leer `error_code` pasa a `ui/src/ipc/types.test.ts`. Cada cifra vive junto al código que la usa (`CAPTURE_MS` en el lector, `FRAME_MS` en los códigos, `CAPTURE_SIDE` y `CHUNK` en `luma.ts`), y `lib/figures.ts` desaparece.

6. **Doradas compartidas.** `crates/desktop/tests/golden/` tiene cuatro JSON: `actions.json` (cada acción por su nombre), `views.json` (las dos envolturas y cada pantalla), `sets.json` (cada conjunto cerrado) y `text.json` (avisos, motivos, advertencias y rechazos).
   - Las pruebas `crates/desktop/tests/ipc_golden*.rs` afirman que el núcleo lee o escribe exactamente cada entrada y que el archivo no trae ninguna más. Conservan además el JSON literal, que fija el orden de los campos.
   - Las pruebas `ui/src/ipc/contract*.test.ts` declaran las mismas muestras con los tipos de `types.ts` y `text.ts` (lo comprueba el compilador, sin que falte ni sobre una acción, una pantalla o un valor) y afirman que son, valor a valor, las del archivo.
   - Cambiar un lado sin el otro deja en rojo a uno de los dos. Ninguna prueba de la interfaz lee código Rust.

7. **El nombre del filtro lo envía la interfaz.** `import` y `choose_exchange` llevan `filter`, el nombre que el diálogo nativo da a su filtro, tomado del catálogo del idioma activo (`dialogs.transcript`, `dialogs.exchange`). El núcleo lo recibe como `payload::DialogLabel` (una línea con algo escrito y de 64 caracteres como mucho; otra cosa no es una acción), no lo lee, no lo guarda y no lo registra, y lo entrega a `Dialogs::open`. El adaptador solo conserva las extensiones.

8. **Carpetas.** `coreText.ts`, `Notices.tsx` e `ImportHelp.tsx` no son pantallas y pasan a `ui/src/components/`; las fronteras de `lint/borders.js` no cambian. `PhraseField` es un componente que comparten el desbloqueo y la frase de coacción.

9. **Accesibilidad.** La posición de una línea se lee como texto solo para el lector de pantalla (un `span` sin rol no admite `aria-label`); copiar el identificador lo anuncia una región de estado; al descubrir la vista el foco va al título de la pantalla, porque la cubierta la retiró del documento.

## Alternativas

- **Que el núcleo recuerde el último fallo y lo repita en `status`.** La interfaz no tendría que conservar nada, pero `View.error` dejaría de ser «el fallo de esta acción», y seguiría haciendo falta descartar las consultas cruzadas con una acción. Se descarta por cambiar el significado de un campo del contrato para arreglar algo que es del orden de las respuestas.
- **Indexar cada formulario por pantalla.** Es lo que había: una pantalla no dice de qué expediente o de qué archivo se escribe.
- **Que el núcleo reciba el idioma y nombre el filtro.** Obliga a Rust a tener textos en siete idiomas, justo lo que la 0026 retiró.
- **Un comando aparte para los nombres de los filtros.** Añade un tercer comando y estado en el adaptador que hay que mantener al día con el idioma; con la acción, el nombre viaja con quien lo necesita.
- **Generar los JSON desde Rust.** Un paso más de compilación para archivos que las dos pruebas ya atan; se descarta mientras baste afirmarlos.
- **Quitar el JSON literal de las pruebas Rust.** La medida de arquitectura (C10) lo busca en esos archivos y, además, es lo único que fija el orden de los campos.

## Cambios observables

- **Contrato.** `View`: `screen.query` en `import` y `preview.authorized`. `Action`: `import` y `choose_exchange` exigen `filter`. `Dialogs::open` recibe el nombre del filtro.
- El motivo de un fallo y su ayuda ya no desaparecen al segundo: duran hasta la siguiente acción de la persona, otra pantalla o el bloqueo.
- La interfaz sigue ocupada mientras quede alguna acción de la persona en curso.
- Lo escrito no sobrevive a su sujeto: el identificador por cotejar se vacía al abrir otro expediente; el tramo, al salir de la revisión de ese archivo y al bloquear; la etiqueta, al salir del borrador y de la revisión de su entrega. Antes la etiqueta y el tramo duraban hasta el bloqueo.
- El campo de búsqueda enseña la búsqueda vigente y la paginación la respeta.
- Un extremo del tramo se puede dejar vacío mientras se escribe; el navegador pide rellenarlo antes de enviar.
- La ayuda de la importación dice «MiB», como el rechazo que se lee a su lado y como mide el núcleo.
- Los diálogos de elegir archivo nombran su filtro en el idioma de la interfaz.
- Copiar el identificador se anuncia («Identificador copiado.»).

## Pruebas

- Interfaz: `state/exchanges.test.tsx` (sondeo, foco durante una acción, consulta cruzada, dos acciones, bloqueo), `state/formSubjects.test.tsx` y `state/useForms.test.ts` (sujetos), `ImportScreen.test.tsx` (búsqueda vigente), `PreviewScreen.test.tsx` (lo autorizado), `contract*.test.ts` (doradas), `LanguageSelect.test.tsx` (filtro en el idioma activo), `useScreenFocus.test.tsx`, `components.test.tsx` y `SourceCase.test.tsx` (accesibilidad).
- `desktop`: `import_query_…`, `preview_authorized_…`, `diag_dialog_filter_…`, `ipc_golden_shared_…`, `ipc_golden_…dialog_label…`.

Sin comprobar: los diálogos nativos y el foco en la aplicación real, en ningún sistema; un lector de pantalla real; las traducciones nuevas por hablantes («Identificador copiado.» y los dos nombres de filtro).
