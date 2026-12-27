# 0052 · Los guiones de control se miden por mutación

Fecha: 27 de diciembre de 2026.

## Contexto

La R15 de los guiones terminó la pasada estricta después de varias interrupciones. El primer resultado tenía 52 plazos, además de supervivientes en parsers, inventario y controles auxiliares. Se revisaron los supervivientes por grupos y se añadieron pruebas dirigidas para las brechas que sí cambian un resultado observable.

## Decisión

Conservar la pasada íntegra como evidencia y repetir los 52 plazos, sin convertir un timeout del proceso en una muerte por aserción. El runner aplica 150 segundos por mutante y limita los archivos a 4 GiB.

## Resultado

La pasada estricta sobre el árbol `dfae69ec` tiene 9.986 IDs únicos: 9.490 `killed`, 444 `survived` y 52 `timeout`. El reintento de esos 52 terminó con 52 `timeout`, cero errores de medición y cero procesos pendientes:

| Archivo | Reintentos | Resultado |
| --- | ---: | --- |
| `scripts/accessibility/css.mjs` | 5 | 5 `timeout` |
| `scripts/architecture/swift.mjs` | 39 | 39 `timeout` |
| `scripts/inventory/npm.mjs` | 6 | 6 `timeout` |
| `scripts/ios.sh` | 1 | 1 `timeout` |
| `scripts/lib/walk.mjs` | 1 | 1 `timeout` |

El reintento usó `--skip-baseline` porque esta máquina no tiene ningún dispositivo Android listo (`adb devices` no devuelve dispositivos) y la suite de `scripts/android-device.test.mjs` exige uno. Antes de medir pasaron los tests dirigidos de CSS y ESLint. Cada mutante se midió en la suite asociada que usa el runner; el resultado significa que esa ejecución no terminó antes de 150 segundos, no que una aserción identificara el fallo. La matriz remota de CI sigue siendo necesaria para comprobar el baseline completo.

Las pruebas nuevas cubren las brechas observables identificadas: lectura Swift de comentarios anidados, delimitadores y expresiones regulares; fijación de la revisión en `rebuild`; orden Unicode de informes Android; opciones Windows y retorno de `outdated`; paquetes npm obligatorios y resolución por ancestro; identidad y proveedor incompletos; creación del informe accesible; límites de disco y limpieza de `target`; y conservación de los bytes del hasher SD-JWT. La prueba de portapapeles iOS también detecta la pérdida de `.localOnly`; la variante con `options: [:]` hizo fallar las dos aserciones de `copiedTextIsOnePlainTextItemThatStaysOnThisDevice`.

No se volvió a ejecutar la campaña completa de 9.986 mutantes después de añadir esas pruebas. Por ello, los 444 supervivientes son la cifra observada en la pasada estricta original; no se descuenta de ella ninguna prueba posterior.

## Límites pendientes

- El cambio del `maxBuffer` de `scripts/architecture/disk.mjs` altera el límite en 63–65 MiB. No se crearon salidas sintéticas de ese tamaño: `cargo metadata --no-deps --locked` produjo 44.299 bytes en la medición local.
- Los supervivientes de `scripts/inventory.mjs` para el tope de salida de Cargo y la creación recursiva de `artifacts` no tienen prueba aislada. Sus funciones son privadas y cubrirlas exigiría una seam nueva o una prueba de integración artificial.
- Los supervivientes revisados de `architecture/layers`, `inventory/graph`, `inventory/native` e `inventory/notices` son redundancias bajo las invariantes descritas en sus pruebas y filtros. Los 444 supervivientes no se declaran todos equivalentes a partir de esa revisión parcial.
- La suite completa de `scripts/check.sh` no se ejecutó localmente por la falta de dispositivo Android. El workflow `52173488104` sobre `ded65c6` falló en Windows x64 y ARM por una expectativa de separadores de ruta; `d81d067` normaliza ambos lados y queda pendiente su CI. Las reconstrucciones se verificarán después con `workflow_dispatch`, que conserva `artifacts/build.json` y `artifacts/rebuild.json` incluso si fallan.

## Verificación local

- `npm run format`: correcto.
- `npm run lint`: correcto.
- `npm run typecheck:scripts`: correcto.
- Tests dirigidos de scripts modificados: 110/110.
- `sh scripts/shellcheck.sh`: correcto, sin avisos.
- `sh scripts/ios.sh`: 378 pruebas en 42 suites; al aplicar la variante que quita `.localOnly`, fallan las dos aserciones de la prueba de privacidad.
- `git diff --check`: correcto.

La evidencia íntegra está en `planning/mutacion/guiones15/r4-strict.jsonl` y la repetición en `planning/mutacion/guiones15/r4-timeout-retry-skipbase.jsonl`. Esos archivos viven en `planning/`, que se mantiene local y no se sube al repositorio.
