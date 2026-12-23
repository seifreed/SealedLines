# 0025 · El escritorio emite el formato v2 por defecto

2026-12-23. Cierra lo que la [decisión 0015](0015-formato-v2-metadatos.md) dejó pendiente: el formato v2 existía en el núcleo y en Verify, pero la aplicación solo emitía v1. No cambia ningún formato, esquema ni ejemplo. Los cambios observables están al final.

## Motivo

La v2 es la función del proyecto que más reduce lo que aprende quien recibe: oculta cuántos mensajes tiene el tramo y cuántos quedan antes y después de lo entregado. Mientras `SourceCase::new_v2` estuviera tras la característica `testing`, ninguna persona la recibía. La decisión 0015 no la activó por una razón de experiencia: las pantallas de la fuente numeraban los mensajes por su orden en el tramo (1, 2, 3) y un recibo v2 los coloca en posiciones del cubo (por ejemplo 6, 7, 8 de 16). Activarla sin más habría dejado a la fuente y al lector hablando de números distintos para el mismo mensaje.

## Decisión

1. **Todo expediente nuevo es v2.** El caso de uso `sealedlines_app::initial::preview_initial` emite con `SourceCase::new_v2`. Lo usan las dos entradas que crean un expediente: la entrega de un borrador importado y «Compartir con otra persona». El ejemplo ficticio (`sealedlines_app::demo`) también, para que enseñe lo que la aplicación hace. `new_v2`, los cubos y el muestreo del desplazamiento dejan de estar tras `testing`.

2. **Un expediente conserva su versión de por vida.** La versión no se guarda aparte: está en el recibo firmado, dentro de la instantánea cifrada, y `SourceCase::restore` y `ViewerCase::restore` la leen de ahí. Por eso no hay cambio de esquema del almacén ni migración. Un expediente v1 que ya existía se abre, se amplía y se reexporta en v1: la ampliación tiene que llevar literalmente el recibo conservado. Nada emitido se reescribe.

3. **No hay opción para la persona.** El valor correcto es v2 y elegir versión no es una decisión que alguien no técnico pueda tomar con criterio. `SourceCase::new` (v1) se conserva en el dominio para los ejemplos congelados, la medida y las pruebas; la aplicación ya no lo llama.

4. **La fuente ve las posiciones del recibo.** Es el cambio que hacía falta para activar la v2. Una vez emitido el recibo, todo lo que la proyección enseña a la fuente lleva la posición del recibo, la misma que ve y pide el lector:

   | Vista | Qué lleva | De dónde sale |
   | --- | --- | --- |
   | `case.lines` (fuente) | Los mensajes del tramo con su posición del recibo | `SourceCase::own_lines` |
   | `case.recipient` | Todas las posiciones del recibo, también el relleno, con lo autorizado a la vista: exactamente lo que el lector tiene delante | `SourceCase::recipient_lines` |
   | `preview.lines` | Todas las posiciones del recibo con lo que esta salida enseña | `SourcePreview::output`, como antes |
   | `preview.cumulative` y su `exposure` | Solo los mensajes del tramo: el informe de exposición cuenta mensajes, nunca relleno | `SourceCase::span_with` |
   | Reintento y paso de consentimiento del ejemplo | Los mensajes del tramo con lo ya entregado a la vista | `SourceCase::span_with` |

   La [decisión 0026](0026-mensajes-por-clave.md) cambia la fila de `preview.cumulative`: lleva todas las posiciones del recibo, las mismas que `preview.lines`; `exposure` sigue saliendo de `span_with`.

   La presentación ya no numera nada de un expediente: `view/line.rs` solo numera un borrador, que todavía no tiene recibo.

5. **El borrador se elige por número de orden y el caso de uso lo traduce.** `preview_initial` sigue recibiendo en `slots` los números que la persona marcó en su borrador (1 a `t`). El caso de uso emite el recibo y los convierte con `SourceCase::position_of`. Un número que no es de ningún mensaje se rechaza como antes (`PROTO_PROFILE`, que el controlador muestra como «Revisa la etiqueta del destinatario y elige al menos un mensaje»): nunca selecciona relleno. El contrato IPC no cambia de forma.

6. **El azar sigue en un solo sitio.** El desplazamiento lo saca `sealedlines_protocol::entropy::uniform`, como fijó la [decisión 0020](0020-casos-de-uso-y-medida.md), y llega decidido al reparto (`Layout::Padded { offset }`). No hace falta ningún puerto nuevo ni cambia ningún adaptador.

7. **Los límites no cambian.** Medido con entregas de un mensaje breve escritas por el controlador:

   | Tramo | Posiciones del recibo | Archivo | Códigos |
   | --- | --- | --- | --- |
   | 1 a 16 mensajes | 16 | 2,7 KiB | 15 |
   | 17 a 32 | 32 | 4,5 KiB | 24 |
   | 129 a 256 | 256 | 29 KiB | 155 |

   El tramo máximo (256 mensajes) llena su cubo y mide lo mismo que en la v1. Lo que crece son los tramos pequeños: el mismo intercambio de tres mensajes ocupaba 1,4 KiB (8 códigos) en la v1. Todo queda muy por debajo de los 12 MiB de un archivo y de los 48 KiB (256 códigos) del intercambio por cámara, con unos 19 KiB libres para texto en el peor caso. No se ajusta ningún límite.

## Alternativas

- **Una casilla «formato compatible (v1)» al preparar la entrega.** Descartada. Añade una decisión que la persona no puede valorar y un camino que emite más metadatos. Quien reciba con una versión antigua ve «Formato de otra versión» y nada cambia en su equipo; la solución es actualizar el lector, no degradar la emisión.
- **Migrar los expedientes v1 a v2.** Imposible sin emitir otro recibo, y el producto prohíbe emitir un recibo nuevo para ampliar uno existente. Para volver a compartir un tramo en v2 ya existe «Compartir con otra persona», que crea otro expediente con consentimiento nuevo.
- **Guardar la versión en una columna del almacén.** Descartada. Sería una segunda copia de un dato que ya está firmado en el recibo, y podría divergir de él.
- **Que la fuente siga viendo 1, 2, 3 y el núcleo traduzca en cada dirección.** Descartada. La fuente recibiría una petición «del 07» y la pantalla le hablaría «del 02»; al cotejar de palabra con el lector, cada uno nombraría el mismo mensaje con un número distinto.
- **Enseñar a la fuente el cubo entero también en su tramo y en el informe de exposición.** Descartada. El informe diría «16 mensajes, 15 privados» de un tramo de tres. El relleno solo aparece donde es verdad: en lo que ve quien recibe.
- **Dejar el ejemplo ficticio en v1.** Descartada. Sería lo primero que prueba una persona y enseñaría un formato que la aplicación ya no emite.
- **Cubo único de 256.** Sigue descartado por lo dicho en la decisión 0015: 155 códigos y 29 KiB para un tramo de un mensaje.

## Consecuencias

- La decisión 0015 queda vigente salvo su punto «la emisión por defecto sigue siendo v1».
- En producción ya no hay ningún camino que cree un expediente v1. Los que existen siguen funcionando indefinidamente.
- Un lector anterior a la v2 no puede abrir una entrega nueva: la rechaza con «Formato de otra versión» sin cambiar su estado. Verify anterior la rechaza con `E_SCHEMA`.
- Para tramos de 129 a 256 mensajes, mostrar la entrega como códigos lleva 155 tramas aunque se revele un solo mensaje breve. Con archivo no se nota.
- Las pruebas del controlador ya no pueden escribir posiciones fijas: las leen de la proyección («pedir el anterior») o del propio recibo.
- `docs/RESULTADOS.md` describe ejecuciones anteriores a este cambio.

## Cambios observables

- **Entregas nuevas.** El archivo lleva `v` = 2 y un recibo de 16, 32, 64, 128 o 256 posiciones. Quien recibe ve todas esas posiciones; las que no son mensajes revelados son huecos iguales.
- **Numeración en la fuente.** En un expediente nuevo, los mensajes del tramo ya no se numeran desde 01: llevan la posición del recibo (por ejemplo 06, 07 y 08). En el borrador, antes de emitir, se siguen numerando desde 01.
- **«Ya autorizado» en la fuente.** La lista «Acumulado autorizado» enseña el recibo entero tal como lo tiene quien recibe, con sus huecos de relleno. El recuento «N de M posiciones» sigue contando los mensajes del tramo.
- **Petición sobre relleno.** El lector puede pedir cualquier hueco. Si es relleno, la fuente ve «Esa posición es de relleno: no hay ningún mensaje que compartir», no puede concederla y no se genera ningún archivo.
- **Ejemplo ficticio.** Enseña dieciséis posiciones con una a la vista, y las posiciones de sus textos cambian en cada inicio. Su informe de exposición sigue contando los tres mensajes del tramo. El texto que acompaña a los archivos del destinatario deja de decir que los huecos revelan el tamaño del tramo.
- **Expedientes v1 existentes.** Sin cambios: misma numeración desde 01, mismas ampliaciones en v1.

## Verificación

- `crates/desktop/src/tests/format.rs`: creación por defecto en v2 desde el controlador, sobre SQLCipher y disco; un expediente v1 y otro v2 en el mismo almacén de la fuente y del lector, tras reiniciar; la ampliación de un v1 sale en v1; la propiedad de privacidad sobre archivos escritos por la aplicación (mismo recibo sin sus valores aleatorios y mismo tamaño de archivo para tramos de 1, 2, 9, 15 y 16 mensajes; la posición del mensaje entregado varía); el lector ve quince huecos iguales y pedibles sea cual sea el tramo; y los tamaños y códigos de la tabla del punto 7.
- `crates/app/src/tests/ports.rs`: el caso de uso emite v2, traduce la elección a posiciones del recibo y rechaza los números que no son de ningún mensaje.
- `crates/desktop/src/tests/`: el intercambio completo por archivo sobre almacenes reales y por códigos, ahora en v2; `case.recipient` es, línea a línea, lo que el lector tiene tras verificar.
- `npm run interop`: además de la ida y vuelta v1 y v2 del núcleo, `crates/desktop/examples/interop_desktop.rs` recorre el intercambio con el controlador real, acción a acción y con el JSON de la interfaz, y SealedLines Verify y `@sd-jwt/core` validan los archivos que escribió.
- `crates/protocol/src/source/tests.rs` y `examples/interop/`, `examples/interop-v2/`: sin cambios. Las pruebas v1 pasan sin modificarse.
- `sh scripts/check.sh`.
