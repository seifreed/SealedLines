# 0007 · Compromiso transaccional y archivos sin sustitución

Fecha: 2026-12-21. Estado: servicio probado en macOS ARM64; adaptador nativo pendiente.

## Motivo y decisión

Coordinar permisos del núcleo, persistencia y escritura externa. El esquema 3 añade outbox con clave compuesta por recibo/operación, bytes exactos y estado local escrito/pendiente; la relación con el expediente se elimina en cascada. El expediente y la salida se comprometen en una transacción antes de escribir. Ni la tabla ni las instantáneas guardan destinos. Las migraciones desde 1 y 2 son atómicas.

Tempfile 3.27.0, ya utilizado en pruebas, se usa también en ejecución para publicar desde un temporal privado en el mismo directorio, con sincronización y `persist_noclobber`. Se sincroniza después el directorio. Un error posterior al compromiso conserva la exposición potencial y la posibilidad de recuperar los mismos bytes. Ningún fallo hace volver a firmar. Cancelar antes del compromiso o rechazar no crea una respuesta.

El lector abre un descriptor, exige archivo regular y lee como máximo un byte adicional al límite. En Unix usa O_NOFOLLOW y O_NONBLOCK para rechazar enlaces y no bloquear al abrir una tubería; se añade dependencia directa del libc ya presente, 0.2.192, última estable de la serie 0.2 comprobada con `cargo info libc@0.2`. La versión 1.0 anunciada por el buscador es alpha y no se utiliza.

## Alternativas y consecuencias

Escribir antes de comprometer permitiría perder el historial de exposición. Escribir directamente sobre el destino permitiría sustituir archivos o dejar un resultado parcialmente visible. No se guarda una ruta para automatizar reintentos: la persona debe volver a elegir el destino. Los estados de outbox no acreditan envío ni lectura remotos. Reexportar una solicitud cancelada o satisfecha se rechaza, aunque su copia permanezca en outbox.

Las APIs reciben rutas del adaptador local Rust; no deben exponerse como comandos IPC con rutas arbitrarias. Los diálogos nativos y el vínculo de rol con la ventana están pendientes. Los temporales de intercambio contienen únicamente datos autorizados y pueden dejar fragmentos tras una caída; no se promete borrado físico.

## Evidencia y límites

34 pruebas totales. Ensayo con TXT sintético, dos bases, entrega/petición/ampliación en archivos reales, reapertura, destino existente intacto, directorio ausente con salida recuperable, copia posterior idéntica y duplicado idempotente. Etiqueta duplicada fuerza fallo transaccional sin archivo externo. Cancelación previa deja cero expedientes y rechazo produce cero respuestas. Lectura de TXT en mayúsculas, directorios, symlinks, dispositivo y límite por descriptor comprobados.

Las pruebas con bases se serializan dentro del harness para que los subprocesos de ensayo no hereden fugazmente bloqueos de otros casos en paralelo; los dos modos siguen abriéndose juntos dentro del mismo caso. Se detectó esa carrera al ejecutar la matriz completa y se mantuvo el bloqueo estricto del producto. Falta cortar procesos durante cada fase de fsync/publicación, inspeccionar todos los auxiliares, simular disco lleno real y ejecutar Windows/Linux. El servicio aún no cubre los bloqueos automáticos ni la interfaz.
