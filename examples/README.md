# Ejemplos públicos de SealedLines

Todo el contenido es ficticio. No mezclar estos archivos con conversaciones de usuarios. El ejemplo de prueba revela expresamente a los desarrolladores los textos de origen para que puedan comprobar las salidas. Solo se trasladan los archivos de intercambio previstos en cada paso.

## Importación

En `whatsapp/` hay dos formatos equivalentes, un mensaje multilínea, una barrera de contenido multimedia y una mezcla de perfiles no admitida. `esperado.json` define las filas o códigos de error por nombre de archivo. Los extremos de `range` son números de registro de entrada desde 1, ambos incluidos. Las posiciones de salida son los índices de `rows` más uno. El ejemplo iOS usa BOM y CRLF. Preservar los bytes de estos archivos al versionarlos.

## Interoperabilidad

Los archivos de `interop/` son JSON firmados o solicitudes sin firma conforme a su tipo. El verificador debe comprobarlos localmente. `esperado.json` contiene las dos referencias y los estados de visibilidad. No se incluye ninguna clave privada.

1. Abrir `01-inicial.slines` en el visor. El texto 03 es el único visible.
2. En la prueba automatizada, registrar en el almacén del visor la solicitud ya emitida `02-pedir-contexto.slines` usando el repositorio de pruebas o una fábrica de ID inyectada solo durante el ensayo. En la aplicación de producción el visor crea sus propias solicitudes. No añadir una vía para importar solicitudes arbitrarias como si se hubieran emitido allí.
3. Incorporar `03-ampliacion.slines`. Verificar que se añade únicamente el mensaje 02. Repetir y comprobar la idempotencia. Sin el paso 2, el visor debe rechazarla.
4. `04-pedir-privado.slines` solicita la primera posición. Comprobar su forma y referencia. El rechazo en origen se prueba con un caso nuevo generado por el motor, ya que el ejemplo público carece de material del emisor. El rechazo no emite archivo.
5. `05-otro-recibo.slines` es un expediente independiente con los mismos mensajes ficticios. Solo debe abrirse como caso separado. Nunca completa una solicitud del primero.

## Interoperabilidad del formato v2

Los archivos de `interop-v2/` son contratos de lectura de la versión 2, descrita en la sección 7 de `docs/INTERCAMBIO.md`. Los generó el motor Rust con `interop_generate_v2`, claves efímeras que no se conservan y la misma conversación ficticia de tres mensajes. El recibo tiene 16 posiciones: 13 son relleno y el tramo ocupa las posiciones 3 a 5.

1. `01-inicial.slines` entrega solo la posición 5. El visor muestra 16 posiciones y 15 privadas.
2. `02-pedir-contexto.slines` pide la posición 4 y `03-ampliacion.slines` la concede con el mismo recibo. Como en la v1, la prueba automatizada registra la petición ya emitida en el visor de ensayo.
3. `04-pedir-relleno.slines` pide la posición 1, que es relleno. Es una petición válida para el visor; la fuente no puede concederla y no existe archivo de respuesta.
4. `esperado.json` indica qué posiciones son visibles en cada paso, cuál contiene el mensaje nunca entregado y cuál es el relleno pedido. Esa distinción **no puede obtenerse de los archivos**: se publica solo para comprobar las pruebas.

No regenerar estos archivos para hacer pasar una prueba. Los casos nuevos se generan en un directorio temporal.

**Controles efectuados al preparar los ejemplos.** Cinco esquemas revisados con JSON Schema 2020-12. Tres entregas con dos firmas ES256 cada una, verificadas tanto con PyJWT como con OpenSSL. Comprobados los resúmenes de las tres revelaciones públicas, la igualdad literal del recibo entre 01 y 03, las dos referencias distintas y la asociación con la petición 02. No se ha ejecutado todavía un motor Rust, SQLCipher ni una aplicación de escritorio. Los vectores son una referencia de integración y no una certificación de conformidad integral con RFC 9901.
