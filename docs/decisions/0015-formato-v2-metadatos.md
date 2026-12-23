# 0015 · Formato v2: menos metadatos en los huecos

2026-12-23. Diseño previo a la implementación. La v1 no cambia. Actualizada por la [decisión 0025](0025-emision-v2-por-defecto.md): la aplicación emite ya la v2 por defecto y las pantallas de la fuente usan las posiciones del recibo, así que el último punto de «Compatibilidad» queda sustituido.

## Motivo

El recibo v1 declara `n`, el número exacto de mensajes del tramo, y numera las posiciones desde el primer mensaje real. Quien recibe una entrega (o cualquiera que vea el archivo) aprende así cuántos mensajes fijó la fuente, cuántos hay exactamente antes y después de cada mensaje revelado y cuántos quedan sin revelar. Con esos datos puede saber que existe contexto retenido, medirlo e insistir en pedirlo.

## Decisión

La versión 2 conserva el modelo completo de la v1 (recibo SD-JWT, firma exterior por entrega, petición por posición, ampliación con el mismo recibo literal) y cambia solo el recibo:

1. **Cubos fijos.** El recibo tiene `n` ∈ {16, 32, 64, 128, 256} posiciones: el menor cubo que contiene el tramo real. `n` deja de ser el tamaño del tramo.
2. **Relleno con resúmenes señuelo.** Las posiciones que no corresponden a un mensaje llevan un resumen señuelo de SD-JWT (RFC 9901 §4.2.5), generado por la biblioteca: `_sd_decoy` en el marco de `affinidi-sd-jwt` y de `@sd-jwt/core`. Tienen la misma forma que una posición real no revelada (`{"_sd":[resumen de 32 octetos]}`) y no existe ninguna revelación que los abra. No se escribe ninguna primitiva: el señuelo es el resumen SHA-256 de 32 octetos aleatorios que calcula la biblioteca.
3. **Desplazamiento aleatorio.** El tramo real ocupa posiciones contiguas `d+1 … d+t` del cubo, con `d` uniforme entre 0 y `n − t`, obtenido del generador del sistema por muestreo con rechazo (sin sesgo). Hay relleno antes y después. Sin el desplazamiento, la posición de un mensaje revelado seguiría diciendo cuántos mensajes reales lo preceden.
4. **Todo lo demás es idéntico.** Mismas cabeceras y tipos JWS, misma clave por expediente, misma forma de la entrega (`slots`, `presentation`, `receiptId`, `requestId`), mismas revelaciones. La petición no tiene versión 2: es el mismo documento v1 y su `slot` es una posición del recibo.

Las posiciones siguen siendo las del recibo: el orden relativo y la contigüidad de lo revelado se conservan y se puede pedir cualquier hueco concreto. Una petición sobre una posición de relleno no puede concederse: la fuente la ve como tal y solo puede descartarla, sin generar ningún archivo. El visor no distingue ese caso de una negativa, que tampoco se comunica.

## Qué se oculta y qué no

Se oculta, dentro del cubo:

- el número real de mensajes del tramo;
- cuántos mensajes reales hay antes del primero revelado y después del último;
- por tanto, si queda o no contexto sin revelar en esos extremos, y cuánto;
- el tamaño del archivo deja de depender del tamaño del tramo: el recibo mide lo mismo para cualquier tramo del mismo cubo.

Se sigue filtrando, y no se pretende lo contrario:

- **El cubo.** Con `n` = 16 el tramo tiene de 1 a 16 mensajes; con un cubo mayor, más de la mitad del cubo (17–32, 33–64, 65–128 o 129–256).
- **Una cota inferior.** El tramo abarca al menos desde la primera posición revelada hasta la última.
- **Las distancias entre revelados.** Entre dos mensajes revelados, el número de posiciones intermedias es exacto: todas son mensajes reales, porque el tramo es contiguo. No se inserta relleno en el interior: rompería el significado comprobable de «anterior» (posición contigua del tramo fijado), que es una garantía del producto.
- **El orden** de los mensajes revelados y **cuántos** se revelan en cada entrega y en total.
- **Las longitudes de los textos revelados** y, con ellas, el tamaño de cada archivo. Los textos no se rellenan.
- **Inferencia estadística sobre el desplazamiento.** `d` es uniforme, pero su rango depende del tamaño del tramo: una posición revelada muy cerca de un extremo del cubo es más probable con tramos grandes. Es una pista débil, no una medida.
- **El comportamiento de la fuente.** Si la fuente concede todo lo que se le pide y existe, las posiciones nunca concedidas acaban siendo, con el tiempo, relleno o negativas; el destinatario no puede distinguirlas, pero tampoco la fuente puede demostrar que no queda nada.
- Que el archivo es de SealedLines, su versión, la clave pública, el identificador del recibo, los identificadores de petición y el alias (una letra) de cada mensaje revelado.
- Todo lo que queda fuera del archivo: canal, nombres de archivo, fechas del sistema.

## Alternativas descartadas

- **Cubo único de 256.** Ocultaría también el cubo, pero el visor mostraría siempre 256 posiciones y el recibo pesaría unos 14 KiB aunque el tramo tuviera un mensaje. Queda como posible ajuste posterior; no exige otro cambio de formato que el conjunto de valores de `n`.
- **Relleno interior u ocultar las distancias.** Incompatible con comprobar la contigüidad. Descartado por regla del producto.
- **Ocultar del todo la posición (identificadores opacos sin orden).** El visor no podría ordenar lo revelado ni pedir «el anterior»; la petición dejaría de señalar un hueco concreto. Rompe el modelo de solicitud y consentimiento.
- **Rellenar con revelaciones reales que nunca se entregan.** Equivalente para quien recibe, pero obliga a custodiar material sin uso. El señuelo estándar de la biblioteca es más simple.
- **Rellenar los textos a longitudes fijas.** Cambia el contenido firmado de cada mensaje o exige un esquema propio de relleno dentro de la revelación; fuera de alcance.
- **Cambiar la v1 en sitio.** Prohibido: los ejemplos v1 son contratos congelados.

## Compatibilidad

- La v1 se lee, verifica y emite exactamente igual. Sus esquemas, ejemplos y pruebas no se tocan.
- La v2 usa `v` = 2 en el sobre, en la entrega firmada y en el recibo; las tres deben coincidir. Esquemas nuevos: `envelope-v2`, `delivery-v2` y `receipt-v2`. Cabecera y revelación no cambian.
- Un lector v1 rechaza la v2 con `PROTO_VERSION` («Formato de otra versión») antes de validar nada más; comportamiento ya existente y cubierto por pruebas. SealedLines Verify anterior la rechaza con `E_SCHEMA`.
- Un sobre con `v` = 2 solo existe para `initial` y `grant`. Cualquier otra combinación de versión distinta de 1 y tipo sigue siendo `PROTO_VERSION`.
- La emisión por defecto **sigue siendo v1**. La v2 es una opción explícita del núcleo (`SourceCase::new_v2`). El visor del núcleo, el del escritorio y Verify leen ambas. No pasa a ser la emisión por defecto porque las pantallas de la fuente numeran los mensajes por su índice en el tramo y un visor v2 muestra todas las posiciones del cubo (un tramo de tres mensajes enseña dieciséis posiciones): activar eso en la interfaz es una decisión de experiencia que corresponde a Marc.

## Pruebas previstas

- Núcleo: ida y vuelta v2 completa (inicial, petición, ampliación, restauración), petición sobre relleno sin archivo ni cambio de estado, rechazo de mezcla de versiones y de recibos v2 con `n` fuera de los cubos.
- No deducibilidad: para todos los tamaños de un cubo, con el mismo mensaje revelado en la misma posición, el archivo mide lo mismo y es idéntico una vez enmascarados los valores aleatorios; ninguna posición no revelada se distingue por su forma.
- Distribución del desplazamiento: cubre todo el rango y nunca saca el tramo del cubo.
- Interoperabilidad v2 Rust → Verify y Node (`@sd-jwt/core`) → Rust, con claves efímeras.
- Ejemplos nuevos en `examples/interop-v2/` leídos por Rust y por Verify.
- Todas las pruebas v1 existentes pasan sin modificarse.
