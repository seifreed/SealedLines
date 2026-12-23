# 0004 · Importación determinista en memoria

Fecha: 2026-12-21. Estado: aceptada para motor; interfaz pendiente.

## Motivo y decisión

Implementar los dos perfiles acotados del contrato, sin heurísticas de soporte universal. Mantener el importador en un módulo independiente de la misma biblioteca hasta que existan razones para dividir crates. Recibe bytes y conserva una instantánea; no acepta rutas, no abre adjuntos, no modifica archivos ni almacena el TXT. Regex 1.13.2 define la gramática y detecta cabeceras dudosas; unicode-normalization 0.1.26 detecta etiquetas similares sin normalizar los cuerpos ni fusionar participantes. Versiones contrastadas en crates.io y docs.rs.

## Alternativas y consecuencias

No implementar normalización Unicode manual. No ordenar por tiempo ni deducir autoría. Cuerpos vacíos, largos, eventos y marcadores son barreras. Solo se puede confirmar un intervalo inclusivo continuo de hasta 256 entradas. La revisión está vinculada a sesión y revisión; cambiar extremos o marcar barreras invalida las anteriores. Al confirmar se consume la instantánea y se devuelven únicamente alias y cuerpos. Las asignaciones conservan la igualdad nominal exacta por bytes dentro del tramo.

## Evidencia y límites

Veinticuatro pruebas totales de workspace en macOS ARM64. Los cinco TXT coinciden con `esperado.json`. Se ejecutaron los límites exactos de bytes, registros, cuerpos, participantes e intervalos, calendario gregoriano, mezcla de perfiles, encabezados dudosos, alias, continuaciones, BOM/CRLF, revisión obsoleta y recorrido importación → entrega 03 → petición 02 → ampliación, manteniendo privado 01.

IMP-14 demuestra instantánea y revisión en el motor; no sustituye al ensayo con selector. IMP-15/16/17/18 tienen evidencia parcial sin interfaz: renderizado inerte, ausencia de conexiones, limpieza al bloquear y archivos reales siguen pendientes. No se han importado exportaciones de teléfonos reales. La sesión libera sus asignaciones al consumirla o descartarla, sin prometer borrado físico de memoria.
