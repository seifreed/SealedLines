# 0051 · La interfaz se cierra por mutación de sus módulos de producción

Fecha: 27 de diciembre de 2026.

## Contexto

La auditoría 15 de la interfaz encontró casos de estado, idioma y presentación que podían cambiar sin que fallaran las pruebas. Cerrar solo la lista del auditor dejaba sin criterio para las reglas vecinas. Se adopta para React el criterio de cierre por mutación que ya siguen el dominio, iOS y Verify.

## Decisión

Se miden todos los módulos de producción de `ui/src`, sin mutar pruebas ni catálogos de idioma. La paridad de claves y marcadores cubre los catálogos; los estilos tienen controles propios. Una mutación está cerrada cuando falla una prueba, la detiene el análisis de tipos o lint, o una justificación concreta explica por qué ese cambio no altera el comportamiento.

El mutador usa el TypeScript ya instalado. Para cada mutante ejecuta primero las pruebas de la línea afectada y, si sobrevive, la suite completa. La copia sin cambios debe pasar dos veces antes de medir. Los plazos por ejecución son de 150 segundos y los procesos de medida limitan cada archivo a 4 GiB.

## Resultado y cambios

Sobre `688868d4`, sin heredar resultados anteriores, se generaron 5.504 mutantes: 2.781 los detuvieron los tipos, 2.475 las pruebas, 6 agotaron el plazo y 17 los detuvo el análisis. Quedaron 225 supervivientes. Tras aislar la prueba del elemento raíz ausente y repetir los 30 mutantes de `main.tsx` sobre la rama R15, dos dejaron de sobrevivir; la clasificación final contiene 223 supervivientes justificados y ninguno pendiente. Los plazos confirmados de la pasada completa se repitieron los seis; ninguno venció en la repetición de `main.tsx`.

La medida añadió casos para los estados de pantallas, formularios, códigos, cámara, diálogos y texto que antes no distinguían ciertas mutaciones. También cerró hallazgos de comportamiento: los paneles se cierran cuando cambia la pantalla o el bloqueo; valenciano y aranés usan sus formas propias; y las cantidades usan el formato local acotado por la importación. La guía resume el cierre de los diálogos en la tabla de características del [README](../../README.md).

## Límites

Los 223 supervivientes tienen una razón individual y acotada; no significan que toda entrada imaginable tenga una prueba. Los seis plazos de la pasada completa se contabilizan como muertos solo porque la repetición confirmó el mismo resultado. Las pruebas de interfaz usan jsdom: no sustituyen una comprobación visual en navegadores ni lectores de pantalla reales. Los catálogos se verifican por paridad, no por revisión de hablantes nativos.

## Alternativas

- **Cerrar solo los hallazgos enumerados por cada auditoría:** descartado porque cada auditoría encontraba mutaciones vecinas fuera de su lista.
- **Añadir Stryker:** descartado; TypeScript y Vitest ya están instalados y bastan para la medida.
- **Contar como comportamiento probado lo que solo detienen los tipos o lint:** descartado; se informa por separado y no se presenta como una prueba que falla.
