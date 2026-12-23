# 0003 · Emisión nueva y consentimiento transitorio

Fecha: 2026-12-21. Estado: aceptada para ensayo del motor.

## Motivo y decisión

Superar los vectores precalculados con casos nuevos. Affinidi 0.2.4 permite emitir el marco anidado y seleccionar por nombre interior sin modificar bytes firmados. P256 0.14.0 genera las claves mediante `Generate::try_generate` y aleatoriedad del sistema; UUID 1.29.3 genera emisor y solicitudes v4. Ambas versiones contrastadas con crates.io y docs.rs. Las sales las genera la biblioteca SD-JWT. La clave viaja a JOSE en PKCS#8 mediante las APIs de las bibliotecas.

La previsualización es un valor opaco ligado a recibo, revisión y caducidad; se consume al decidir. No existen casillas premarcadas en el motor. La negativa modifica solo el estado local. La autorización del último mensaje exige confirmación específica. Se mantienen los bytes de cada salida para reintentar sin emitir otro recibo. Una petición repetida conserva su identificador; la reactivación es explícita. Los registros y la política persistente de bloqueo pertenecen a los siguientes avances.

## Alternativas y consecuencias

No añadir un generador criptográfico propio ni adaptar el JWT después de firmarlo. Reutilizar el mismo verificador para autocomprobar todas las emisiones. El estado permanece en memoria y no se escriben claves en archivos. No se promete borrado físico ni recuperación después de cerrar el proceso. La etiqueta de destinatario es local; su unicidad entre expedientes se impondrá en el servicio de almacén.

## Evidencia

Casos nuevos de 1–256 posiciones, selecciones no consecutivas, aislamiento entre destinatarios, ida y vuelta, doble solicitud, cancelación/reactivación, rechazo sin respuesta, consentimiento total, vista caducada y revisiones antiguas. Negativos firmados con clave efímera: selección diferente, casilla ausente, digest repetido, excedente, n fuera de rango y nombre interior discrepante. Respuestas en orden contrario y respuesta distinta a una solicitud ya resuelta. Marcadores privados ausentes de los recibos y divulgaciones transmitidos. Falta contraste independiente de casos nuevos y persistencia real.
