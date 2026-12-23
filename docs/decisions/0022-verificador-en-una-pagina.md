# 0022 · El verificador en una sola página, sin instalar nada

2026-12-23. Quien recibe un recibo es la persona menos técnica de la cadena y hasta ahora necesitaba instalar la aplicación o Node para comprobarlo. `sealedlines-verify.html` es el verificador de [0011](0011-verificador-independiente.md) en un único archivo que se abre con doble clic. No cambia formatos, contratos ni ejemplos.

## Decisión

1. **Un núcleo portable y dos adaptadores finos.** Los módulos de `verify/` que comprueban la cadena dejan de usar `node:crypto` y `Buffer`: resumen SHA-256 con WebCrypto (`crypto.subtle`), bytes en `Uint8Array` y base64url con la función de `jose`. Node 26 y los navegadores ofrecen las mismas interfaces. Solo quedan ligados a Node `input.mjs` y `cli.mjs` (archivos y terminal) y `schemas.mjs` (lee `schemas/` y compila con Ajv). La página (`verify/web/`) usa el mismo núcleo: no hay segunda implementación. (Desde la revisión de abajo el núcleo es `chain.mjs` y recibe los contratos inyectados.)

2. **Los contratos se compilan al construir.** Ajv compila cada esquema con `new Function`, que una política de contenido estricta prohíbe. La construcción genera con `ajv/dist/standalone` el código de los mismos ocho esquemas. Al principio sustituía `verify/schemas.mjs` por un módulo de la página al empaquetar; desde la revisión de abajo no se sustituye nada: la página pasa esos validadores al núcleo. Se conservan las opciones de Ajv (`strict`, longitudes en puntos de código). Se retira `$schema` antes de compilar: solo nombra el dialecto y dejaría una dirección en la página.

3. **Sin criptografía propia.** Las firmas ES256 las verifica `jose` sobre WebCrypto; SD-JWT, `@sd-jwt/core`; el JSON estricto, `jsonc-parser`. Son las versiones que ya fijaba el verificador.

4. **Una página que no puede conectarse.** Estilo y guion van en línea y la política `default-src 'none'; script-src 'sha256-…'; style-src 'sha256-…'; connect-src 'none'; img-src 'none'; form-action 'none'; base-uri 'none'` solo admite ese guion y ese estilo. No hay `fetch`, `XMLHttpRequest`, `WebSocket`, almacenamiento web, `eval` ni HTML interpretado: el contenido de un archivo entra por `textContent` y los caracteres de control y bidireccionales se ven como `\uXXXX`, con la misma función que usa la línea de órdenes. Alias y texto no se pintan hasta que la persona lo pide, como en el visor.

5. **Construcción reproducible con lo que ya hay.** `scripts/verify-html.mjs` empaqueta con Vite (ya presente) en un único guion, lo incrusta en `verify/web/page.html` y calcula los resúmenes de la política. No añade dependencias. Dos construcciones seguidas dan los mismos bytes. El flujo de publicación adjunta el archivo y su huella entra en `SHA256SUMS`.

6. **Tres pasos y textos en un objeto.** Elegir, comprobar, leer. El veredicto recibe el foco; un rechazo es una alerta con su código estable y el archivo responsable. `verify/web/texts.mjs` reúne todos los textos por idioma. Al principio solo había castellano; desde la revisión de abajo están los siete idiomas de la aplicación.

## Alternativas descartadas

- **Reescribir la verificación para el navegador.** Dos implementaciones del mismo contrato divergen; la página ejecuta el código que ya prueban los ejemplos.
- **`script-src 'unsafe-eval'` para que Ajv compile en el navegador.** Abre justo lo que la política debe cerrar.
- **Una página alojada en la web.** Exigiría red y confianza en un servidor; el producto no usa Internet en ejecución.
- **Leer códigos QR con la cámara.** `BarcodeDetector` solo existe en algunos navegadores y entrega el contenido como texto (`rawValue`), mientras que las tramas de [0013](0013-intercambio-por-codigos.md) son binarias (cabecera y huella SHA-256): la lectura no sería fiable. Hacerlo bien pide un descodificador de QR incrustado, una dependencia nueva y pesada. Queda pendiente; la página trabaja con archivos.
- **Quitar `zod` del guion.** Llega con `@owf/identity-common`, dependencia de `@sd-jwt/core`, y no se puede separar sin tocar la biblioteca. Aporta tamaño (la página pesa unos 220 KiB) y cuatro direcciones constantes que nada solicita; la prueba fija esa lista para que no crezca sin verse.

## Consecuencias

- `sha256Base64Url` es asíncrona y `decodeBase64Url` devuelve `Uint8Array`. `SCHEMAS` se exporta para que la construcción use la misma lista. El escapado para terminal sale de `cli.mjs` a `display.mjs` sin cambiar un solo carácter de la salida.
- La línea de órdenes da las mismas salidas: las veintidós pruebas de `verify/test/` pasan sin tocar sus expectativas.
- La página necesita `crypto.subtle` y `String.prototype.isWellFormed` (navegadores de 2023 en adelante); si faltan lo dice y no comprueba nada.
- Un archivo HTML recibido por un canal no fiable puede estar modificado: la garantía es la huella publicada, no la página. La guía lo indica.

## Pruebas

`npm run test:verify-html` (también en `scripts/functional.sh`): construcción idéntica dos veces; política de contenido igual a la calculada sobre el guion y el estilo; ausencia de interfaces de red, almacenamiento, `eval` y elementos que carguen recursos; lista cerrada de direcciones; los ejemplos de `examples/interop/` e `interop-v2/` y dieciocho variantes manipuladas o mal combinadas dan en la página (jsdom con el WebCrypto de Node) el mismo resultado que `verify/cli.mjs`, incluido código y archivo; aviso sin WebCrypto; contenido hostil pintado como texto.

Comprobado a mano el 2026-12-23 en macOS: en Chrome sin interfaz, abierta desde `file://` con la política aplicada, la página verifica la cadena del formato 2 y rechaza una ampliación que no responde a la petición, sin más petición de red que la del propio archivo y sin errores de consola; en Firefox sin interfaz arranca y pinta sus textos. **Sin probar:** una comprobación completa en Firefox, Safari, navegadores de Windows y Linux, y cualquier móvil real; lectores de pantalla reales.

## Revisión del 2026-12-23: estado de la página, contratos inyectados e idiomas

Una auditoría de `verify/` encontró un fallo de presentación en la página y cinco debilidades de diseño. Se corrigen sin cambiar formatos, contratos, ejemplos ni una sola salida de la línea de órdenes.

1. **El veredicto pertenece a la entrada que se comprobó.** Tras un «Válido», elegir otro archivo dejaba ese veredicto bajo el nombre nuevo, y «Empezar de nuevo» durante una comprobación no impedía que su veredicto llegara después. Ahora el estado es explícito (`web/session.mjs`, sin DOM): cada cambio de archivos o de referencia y cada comprobación abren una generación; un veredicto solo se acepta si su generación sigue vigente, y cualquier cambio de entrada vuelve al estado inicial. La página se pinta entera desde ese estado. Alternativa descartada: deshabilitar los controles mientras se comprueba; no resuelve el veredicto que queda en pantalla al cambiar de archivo y bloquea a la persona sin necesidad.
2. **Los contratos se inyectan.** El núcleo importaba `node:fs` a través de `schemas.mjs` y era portable solo porque el empaquetado cambiaba ese módulo por otro: la frontera no se veía en el código. Ahora `createVerifier(validadores)` (`chain.mjs`) recibe los contratos compilados; `verify.mjs` es el adaptador de Node (los carga de `schemas/`) y `web/app.mjs` el de navegador (los trae generados). `contracts.mjs` define qué es un validador sin depender de Ajv. `test/boundary.mjs` exige que ningún módulo del núcleo importe `node:*` o un adaptador ni use globales de Node o del DOM, y comprueba con los adaptadores que la medida los detecta. Alternativa descartada: una configuración de tipos del núcleo sin las bibliotecas de Node y del DOM; `TextDecoder`, `crypto.subtle` y los tipos de `jose` viven en esas bibliotecas y habría que declararlos a mano.
3. **Un solo diagnóstico.** `diagnosis` (qué código y qué archivo se comunican) estaba repetida en la línea de órdenes y en la página; ahora está en `errors.mjs`. La lectura de archivos de la línea de órdenes anota el archivo en el propio `VerifyError`, como ya hacía la página, y desaparece `InputError`. El límite de tamaño de un archivo se comprueba con `checkFileSize` en los dos adaptadores.
4. **`readDocument` con opciones.** La función `document` ocultaba el global del DOM y tenía parámetros posicionales; pasa a `readDocument(validadores, nombre, bytes, { limit, version })`.
5. **Siete idiomas.** La página tenía el andamiaje y un solo idioma. Lleva los siete de la aplicación ([0024](0024-interfaz-en-siete-idiomas.md)), con su terminología, un catálogo por idioma en `web/texts/`, el mismo criterio de idioma inicial (`navigator.languages`, con valenciano y aranés reconocidos por sus subetiquetas) y un selector con el nombre de cada idioma en ese idioma. No se guarda la elección: guardar exigiría almacenamiento web, que la página no usa. Cambiar de idioma repinta el veredicto en pantalla y vuelve a ocultar alias y texto. El aviso sin JavaScript se genera al construir, del mismo catálogo, en los siete. Los textos fijos ya no están duplicados en la plantilla. Las traducciones no tienen revisión de hablantes nativos.
6. **Un solo comando de pruebas.** `npm --prefix verify test` ejecuta núcleo, línea de órdenes y página; `test:core` queda para quien solo instaló el verificador. La documentación deja de citar cuántas pruebas hay.

La página crece hasta unos 250 KiB por los catálogos; sigue siendo un único archivo, reproducible byte a byte y con la misma política de contenido.

Pruebas nuevas: las de estado fallan con el código anterior (comprobado ejecutándolas contra él: veredicto presente tras cambiar de archivo, tras reiniciar y tras cruzar dos comprobaciones). Comprobado además el 2026-12-23 en macOS con la página construida, desde `file://` y sin interfaz, en Chrome 159 y en Firefox 162: política aplicada (guion inyectado y conexión bloqueados), entrega v2 real válida, cadena v2 con referencia, rechazo `E_REQUEST_MISMATCH` en el archivo 3, borrado del veredicto al cambiar de archivo, reinicio durante la comprobación y cambio de idioma. Las únicas entradas de consola son las de esos dos intentos bloqueados a propósito. **Sin probar:** Safari, navegadores de Windows y Linux, móviles reales y lectores de pantalla.
