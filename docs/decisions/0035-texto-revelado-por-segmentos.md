# 0035 · El texto revelado cruza por segmentos y todos los verificadores señalan lo mismo

Fecha: 24 de diciembre de 2026

## Contexto

La séptima auditoría (TypeScript, JavaScript, flujos y Android) encontró que el texto y el alias de una línea revelada se pintaban en crudo en el escritorio (`Lines.tsx`) y en Android (`ReportView.java`). Un mensaje con U+202E, un aislante de dirección o un carácter de ancho cero se leía reordenado o con texto que no se ve, mientras que la página `verify/web` y la línea de órdenes lo escribían como `\u202e`. El mismo recibo, ya verificado, se leía distinto según el verificador, y en dos de ellos podía leerse algo que no es el orden de los caracteres firmados.

Además había dos definiciones del conjunto: la del importador en Rust (`is_invisible`: U+200B–U+200F, U+202A–U+202E, U+2060–U+2069, U+FEFF) y la de `verify/display.mjs` (DEL y C1, U+061C, U+200E, U+200F, U+2028–U+202E, U+2066–U+2069, U+FEFF, más los controles C0 en la página). Ninguna contenía a la otra.

## Decisión

### 1. Una sola definición, en el núcleo

`sealedlines_protocol::shown` define el carácter señalado y parte un texto en trozos (`fragments`) y nombra cada carácter (`code`, `U+202E`). El conjunto es la unión de los dos anteriores:

- controles (categoría Cc: C0, DEL y C1), salvo el salto de línea y el tabulador, que componen el texto;
- U+061C;
- U+200B–U+200F;
- U+2028–U+202E;
- U+2060–U+2069;
- U+FEFF.

La decisión 0038 amplía esta lista a todo lo que Unicode manda no pintar (guion opcional, rellenos de hangul, selectores de variación, el bloque de etiquetas…), fija que es una lista cerrada escrita punto a punto y dice qué pasa con las secuencias legítimas de emoji. La lista vigente es la de `contracts/shown-text.json`.

De ella salen el aviso `Invisible` del importador, la revisión de importación, las líneas reveladas del escritorio y el informe del móvil. `verify/display.mjs` usa el mismo conjunto (se le añaden U+200B–U+200D, U+2060–U+2065 y los controles C0).

### 2. Casos comunes fuera de `examples/` y `schemas/`

`contracts/shown-text.json` lista textos con sus segmentos esperados: extremos de cada rango, sus vecinos de fuera, texto de derecha a izquierda sin controles y caracteres fuera del plano básico. Lo comprueban:

- Rust: `crates/protocol/src/shown.rs`;
- Verify: `verify/test/display.mjs` (línea de órdenes) y `verify/web/test/shown.mjs` (página);
- escritorio: `ui/src/components/components.test.tsx`;
- Android: las pruebas JUnit del informe, con `verified-marked.json` del contrato móvil, que el núcleo escribe y comprueba en `crates/mobile`, y `ShownTest`, que recorre el conjunto punto a punto contra el contrato.

### 3. La proyección entrega segmentos y la interfaz solo los pinta

- Escritorio: en `Line::Revealed`, `alias` y `text` dejan de ser cadenas y son listas de `Segment` (`{"text": …}` o `{"code": "U+202E"}`), el mismo tipo que usa la revisión de importación. Vale para la vista de la fuente, la vista previa, el acumulado del destinatario, el lector y el ejemplo ficticio, porque todos pasan por `private_lines`/`shown_lines` y por el componente `Lines`.
- Móvil: en el informe, `alias` y `text` de una línea revelada son listas con la misma forma. `Report`/`Fields` las leen con el mismo rigor que el resto del contrato.
- El carácter señalado no cruza: la interfaz no puede pintarlo ni dejar que se seleccione o se copie. En el escritorio el código se pinta como `[U+202E]` dentro de un `<bdi dir="ltr">` con borde, para que no se confunda con un mensaje que escriba esas mismas letras y para que el texto de derecha a izquierda que lo rodea no lo recoloque.

### 4. Una sola forma del código

Los cuatro verificadores escriben el carácter señalado con el mismo nombre, `U+202E`: `U+` y el punto de código en hexadecimal, en mayúsculas y con cuatro dígitos como mínimo.

- Núcleo Rust: `code` de `sealedlines_protocol::shown`.
- Escritorio: lo recibe en el segmento y lo rodea de corchetes y borde (`[U+202E]`).
- Android: lo recibe en el segmento y lo resalta.
- Verify: `segments` de `verify/display.mjs` parte el texto y `shown` lo une con cada carácter sustituido por su nombre. La línea de órdenes (`verify/report.mjs`) escribe esa cadena. La página (`shownParts` de `verify/web/dom.mjs`) pinta cada nombre en un elemento propio, con borde y aislado de la dirección del texto, por la misma razón que el escritorio: un mensaje que lleve escritas las letras `U+202E` no debe verse igual que uno que contenga ese carácter. En la línea de órdenes esa distinción no existe: su salida es JSON para leer, y solo lleva el nombre.

En la línea de órdenes la sustitución se aplica a los valores de texto del informe antes de escribir el JSON, no al JSON ya escrito. Así los controles C0 salen también como `U+001B` y no como escapes de JSON, y el conjunto es exactamente el de `contracts/shown-text.json`. El salto de línea y el tabulador, que componen el texto, quedan como los escapes `\n` y `\t` de JSON. Las claves, los números y la estructura no cambian.

Las pruebas de Verify comparan directamente con los segmentos del contrato, sin convertir el código a otra forma: `verify/test/display.mjs` (trozos, cadena e informe de la línea de órdenes) y `verify/web/test/shown.mjs` (elementos que pinta la página). `verify/web/test/direction.mjs` comprueba las reglas de dirección y de borde del estilo que viaja en la página construida.

### 5. La frase de coacción: confirmar al quitar y no reescribir todo tras un rechazo

- «Quitar la frase de coacción» pide confirmación con el mismo patrón que borrar un expediente (`ConfirmDialog`). Al pulsar «Quitar» el panel se cierra, así que las frases escritas desaparecen antes de preguntar.
- El diálogo espera el resultado abierto, con los botones deshabilitados, y enseña el rechazo dentro. Tras un rechazo:
  - la frase del almacén se retira siempre: es el secreto que lo abre todo y volver a escribirla reautentica el reintento;
  - la frase de coacción nueva y su repetición se conservan: aún no abren ni destruyen nada y son lo costoso de volver a escribir;
  - si la nueva o su repetición coinciden con la del almacén, se vacían las tres, porque conservarlas sería conservar la del almacén;
  - si el núcleo no responde (rechazo del adaptador), se vacían las tres.
- La regla es la misma para todos los rechazos: la interfaz no decide por la clave del rechazo (decisión 0026) y la proyección no dice qué campo falló.
- Éxito, cierre, cubierta, bloqueo y cambio de pantalla desmontan el diálogo; las frases viven solo en su estado, y una respuesta tardía no lo reabre.

### 6. El lector de códigos no se para en silencio

Si capturar la imagen de la cámara lanza, `useFrames` deja de capturar, suelta la cámara y enseña el fallo `unavailable` que la pantalla ya tenía, por el mismo camino que una pista terminada.

### 7. Android: lectura estricta de los trozos y copia marcada como sensible

- `Segment` lee cada trozo con exactamente una clave (`text` o `code`); una clave desconocida, un tipo erróneo, un código que no cumple `U+[0-9A-F]{4,6}`, un trozo `text` vacío o un trozo `text` con un carácter del conjunto señalado son fallo de contrato (`MOBILE_UNREADABLE`): no se pinta nada. Desde la decisión 0038 el trozo se recorre por puntos de código, porque parte del conjunto queda fuera del plano básico.
- `Shown` compone un `SpannableString` con el código resaltado (fondo, color y monoespaciado); el alias se coloca en el hueco de `line_revealed` en los siete idiomas. Con códigos, la descripción accesible los nombra (`marked_character`).
- El texto revelado usa `SensitiveTextView`, que sustituye la copia (`onTextContextMenuItem(android.R.id.copy)`): copia texto plano con la marca de sensible en el `ClipDescription`, `ClipDescription.EXTRA_IS_SENSITIVE` desde API 33 y la clave documentada `android.content.extra.IS_SENSITIVE` por debajo (minSdk 29), sin supresiones de lint.
- Límites: en Android 10–12 la marca no tiene efecto visible; no cubre «Compartir» ni arrastrar la selección a otra aplicación; la referencia del recibo se copia sin marca.

## Alternativas descartadas

- Escapar en cada interfaz (una función en TypeScript y otra en Java). Repite la regla en tres lenguajes y deja que una interfaz reciba el carácter; contradice la decisión 0019 («la proyección decide»).
- Aislar con `<bdi>` o `BidiFormatter` sin señalar. Evita que el mensaje reordene lo que lo rodea, pero dentro del mensaje la inversión sigue actuando y los caracteres de ancho cero siguen sin verse.
- Mantener el conjunto del importador y añadir otro «de pintar». Deja dos listas en el núcleo y permite que un registro sin aviso se pinte con códigos.

## Consecuencias

- Cambio incompatible del contrato IPC del escritorio (`Line.alias`, `Line.text`) y del informe móvil; doradas y contratos actualizados. No cambian los formatos de archivo, `examples/` ni `schemas/`.
- El importador avisa ahora también de controles, U+061C, U+2028 y U+2029 en el cuerpo de un mensaje.
- Verify señala también U+200B–U+200D y U+2060–U+2065.
- Cambio de salida de la línea de órdenes de Verify: los caracteres señalados se escribían `\u202e` y el JSON, al analizarse, devolvía el carácter original; ahora se escribe `U+202E` y el valor analizado lleva ese nombre en lugar del carácter. Quien procese la salida ya no recupera de ella los bytes del mensaje. Los controles C0 distintos del salto de línea y el tabulador pasan de escape de JSON (`\u001b`) a `U+001B`. La página cambia igual lo que pinta (`\u202e` → `U+202E`). No cambia ningún formato de archivo.
- La revisión de importación también cruza por segmentos. En `ReviewRow`, `header`, `label` y `text` dejan de ser cadenas y son listas de `Segment` (`label` sigue pudiendo ser nulo), y desaparece `marked`, que repetía el texto ya señalado: es un segundo cambio incompatible del contrato IPC del escritorio, con sus doradas (`import`, `import_telegram`) y `ui/src/ipc/contract.test.ts` actualizados. La fila pinta los tres campos con `Segments`; desaparecen el desplegable «Ver caracteres invisibles como códigos» y su clave de catálogo `review.invisible` en los siete idiomas. El aviso «Hay caracteres invisibles o bidireccionales» se conserva.
- La interfaz no usaba esos campos más que para pintarlos: el tramo, las barreras y el orden de fechas se piden por número de registro, así que ninguna acción necesita la cadena cruda.
- El aviso `Invisible` sigue mirando solo el cuerpo. Una cabecera o una etiqueta pueden enseñar un código sin que el registro lleve el aviso; en particular, las exportaciones que anteponen U+200E o U+200F a la fecha (el importador los admite ahí) enseñan `[U+200E]` al principio de cada cabecera.
