# 0006 · Persistencia atómica de expedientes y reapertura verificada

Fecha: 2026-12-21. Estado: núcleo probado; servicio de archivos pendiente.

## Motivo y decisión

Conservar claves, recibos literales, decisiones y salidas autorizadas de la fuente, y exclusivamente entregas comprobadas y solicitudes propias del visor. Las instantáneas de persistencia son tipos privados sin API de exportación, separados de los sobres públicos. Los búferes de persistencia, la frase y las copias temporales del material privado usan Zeroizing; no se promete limpiar todas las copias internas de bibliotecas o del sistema.

El esquema 2 añade una tabla de expedientes al marcador del esquema 1. Cada fila conserva una instantánea cifrada completa y su revisión, con etiqueta única en origen. Las entidades lógicas (material, solicitudes, entregas y posiciones) se conservan dentro de la instantánea, en una sola transacción. No se serializa directamente SourceCase ni se exponen instantáneas a la UI. Al cargar se comprueban firmas, referencia, posiciones, solicitudes y consistencia del material con la clave. Los bytes iniciales y de ampliaciones se recuperan sin volver a firmarlos.

## Alternativas y consecuencias

Normalizar desde el inicio siete tablas duplicaría el estado ya validado por el núcleo. El límite de 256 posiciones permite guardar el agregado de forma atómica; la lista de expedientes se pagina de cien en cien sin leer sus cuerpos. La normalización será necesaria si las mediciones de volumen o las consultas lo requieren, mediante migración de base explícita. Esta decisión cambia el diseño físico propuesto en ESCRITORIO, manteniendo sus entidades e invariantes; no cambia el intercambio v1 ni sus muestras.

Guardar exige la revisión inmediatamente posterior o los mismos bytes de la revisión actual. Así una copia antigua cargada en memoria no puede sobrescribir otra decisión. Si falla el guardado, el servicio de aplicación deberá recargar el último estado válido antes de continuar; aún no existe ese servicio. Las posiciones autorizadas cuentan como exposición potencial, sin inventar recepción efectiva. Falta registrar el resultado de escritura externa y su reintento mediante outbox.

## Evidencia y límites

31 pruebas de workspace en macOS ARM64. Dos almacenes cerrados y reabiertos, misma petición y salida inicial, ampliación después de reapertura, duplicado, cotejo persistente, eliminación de origen sin afectar al visor y rechazo de operaciones del otro modo. Un ensayo independiente lanza otro proceso de pruebas, que reabre los dos almacenes y completa la ampliación del TXT sintético manteniendo 01 privado. Fallo de escritura simulado mediante trigger, revisión obsoleta, estado corrupto, fallo y éxito de migración sin reemplazar referencias.

También se impide reutilizar un identificador de petición denegada para otra posición; el historial se conserva al reabrir. No se ha ejecutado un cierre forzado durante fsync, falta inspección exhaustiva de diarios y copias, y no hay diálogo nativo, exportación atómica, bloqueo automático, interfaz ni otras plataformas. La prueba de proceso no acredita aún un arranque de aplicación instalada.
