# SealedLines Verify

Verificador técnico independiente de SealedLines v1 y v2, sin Rust, Tauri, almacenes ni claves privadas. Lee archivos locales mediante JOSE (`jose`) y SD-JWT de Identity Common TS (`@sd-jwt/core`). Comparte únicamente los contratos JSON Schema públicos de `schemas/`, no el código del verificador Rust. La licencia del código es [MIT](../LICENSE).

## Preparar y usar

Necesita Node 26.15.1. Desde la raíz de este repositorio:

```sh
npm --prefix verify ci --ignore-scripts
node verify/cli.mjs examples/interop/01-inicial.slines
node verify/cli.mjs examples/interop/01-inicial.slines examples/interop/02-pedir-contexto.slines examples/interop/03-ampliacion.slines --show-text
```

La instalación descarga las diez dependencias de este verificador; no instala ni compila la aplicación. Después funciona sin conexión. Conserva juntos `verify/` y `schemas/`; `examples/` solo hace falta para repetir las muestras y pruebas. Si ya preparaste el entorno completo, también puedes usar `npm run verify -- ARCHIVO`.

Por defecto muestra referencia, estado y posiciones, sin cuerpos ni alias. `--show-text` autoriza mostrarlos como JSON. En toda la salida se escapan como `\uXXXX` los caracteres que alterarían un terminal: controles C0, DEL, controles C1 (U+0080–U+009F), separadores U+2028/U+2029, marcas y controles bidireccionales (U+061C, U+200E, U+200F, U+202A–U+202E, U+2066–U+2069) y U+FEFF; el JSON sigue siendo válido y conserva el texto exacto. `--help` muestra la línea de uso. `--receipt-id IDENTIFICADOR` coteja localmente una referencia recibida por otro canal: su igualdad no acredita una identidad humana. Las claves y los esquemas no se buscan en Internet. No escribe archivos ni incorpora datos a un almacén.

Lee los dos formatos de intercambio. La salida incluye `format` (1 o 2). En el formato 2 el recibo se rellena hasta un tamaño fijo, así que `lines` contiene 16, 32, 64, 128 o 256 posiciones y una posición `private` puede ser un mensaje no entregado o relleno sin mensaje: el verificador no puede distinguirlos y lo recuerda en el campo `relleno`. Ejemplo: `node verify/cli.mjs examples/interop-v2/01-inicial.slines`.

Comprueba la firma exterior, la interior, el perfil completo, las revelaciones exactas, las posiciones y la continuidad literal del recibo. Para una ampliación exige los tres archivos en orden inicial/petición/ampliación, con la misma referencia, identificador y posición solicitada. Es una auditoría de ese conjunto explícito: **no convierte una petición aportada en una petición local pendiente del visor**, no administra cancelaciones y no sustituye su estado persistente. Cada ejecución comprueba una inicial y, opcionalmente, un único par petición/ampliación.

Salida 0: comprobación completada; 1: datos inválidos, lectura fallida o contexto incompatible, sin contenido por stdout; 2: cualquier error de uso (número incorrecto de archivos, opción desconocida, `--receipt-id` repetido o sin valor), con la línea de uso por stderr. Una clave inicial aportada por quien envía solo permite comprobar coherencia interna hasta cotejar la referencia. No acredita WhatsApp, autoría, fechas reales, chat completo, veracidad ni valor judicial. Los archivos son legibles y reenviables.

## Códigos de error

Con salida 1, stderr contiene una sola línea de texto fijo con un código estable y, si procede, el archivo responsable según su orden en la línea de órdenes (1 inicial, 2 petición, 3 ampliación):

```text
No se pudo verificar (E_OUTER_SIGNATURE, archivo 2). No se muestra contenido.
```

La línea nunca incluye contenido de los archivos, argumentos, rutas ni mensajes de las bibliotecas. Se informa del primer fallo encontrado.

| Código | Significado |
| --- | --- |
| `E_READ` | El archivo no existe, no es un archivo regular (directorio, enlace simbólico, dispositivo) o no se pudo leer. |
| `E_SIZE` | Archivo vacío o mayor de 12 MiB, petición mayor de 4096 bytes, o presentación o recibo por encima de su límite. |
| `E_ENCODING` | Marca BOM inicial o bytes que no son UTF-8 válido. |
| `E_JSON` | No es JSON estricto: sintaxis, comentarios, claves duplicadas, números no enteros, Unicode mal formado o profundidad excesiva. |
| `E_SCHEMA` | El sobre no cumple el esquema de su versión (campo ausente, sobrante o con formato o versión no admitidos), es una petición que no es v1, o es un sobre v2 cuya entrega declara otra versión. |
| `E_KIND` | Tipo de sobre inesperado para su posición (inicial, petición, ampliación) o distinto del tipo firmado. |
| `E_KEY` | La clave pública del sobre inicial no es un punto P-256 válido en codificación canónica. |
| `E_OUTER_SIGNATURE` | Firma exterior (entrega): JWS malformada, cabecera o tipo no admitidos, o firma que la clave no verifica. |
| `E_RECEIPT_SIGNATURE` | Firma interior (recibo): JWS malformada, cabecera o tipo no admitidos, o firma que la clave no verifica. |
| `E_PROFILE` | Contenido con firma válida (entrega o recibo) que no cumple el perfil de la versión del sobre: campos, versión distinta o, en el formato 2, un tamaño de recibo que no es 16, 32, 64, 128 o 256. |
| `E_RECEIPT_ID` | La referencia declarada en la entrega no es el resumen del recibo que contiene. |
| `E_SD_JWT` | Presentación SD-JWT malformada o rechazada por la biblioteca, por ejemplo una revelación que no corresponde a ningún resumen firmado. |
| `E_DISCLOSURE` | Revelación malformada, repetida, con sal o texto no admitidos, o distinta de lo que reconstruye la biblioteca. |
| `E_POSITION` | Posiciones declaradas desordenadas, fuera de rango o distintas de las reveladas (incluida una posición de relleno); o petición sobre una posición que ya estaba revelada. |
| `E_CHAIN` | La petición o la ampliación pertenecen a otro recibo que el del archivo inicial. |
| `E_REQUEST_MISMATCH` | La ampliación no responde a esa petición: identificador distinto o posición distinta de la solicitada. |
| `E_RECEIPT_MISMATCH` | La referencia del recibo no coincide con la indicada en `--receipt-id`. |
| `E_SCHEMAS_UNAVAILABLE` | No se pudieron cargar los esquemas de `schemas/`: conserva esa carpeta junto a `verify/`. |
| `E_DEPENDENCIES` | Faltan las dependencias: ejecuta `npm --prefix verify ci --ignore-scripts`. |
| `E_INTERNAL` | Fallo inesperado del verificador o de una biblioteca; no es un resultado de verificación. |

Como módulo, `verifyChain` rechaza con `VerifyError`, cuyas propiedades `code` y `file` llevan esos mismos valores; `E_USAGE` indica que se aportó solo uno de los dos archivos del par petición/ampliación (en la línea de órdenes, los errores de uso salen con 2). El error original de una biblioteca queda en `cause` y no debe mostrarse: puede contener valores de los archivos.

## Estructura

Cada módulo tiene un solo propósito; `verify.mjs` es la única entrada como biblioteca y `cli.mjs` la de la línea de órdenes.

| Módulo | Contenido |
| --- | --- |
| `verify.mjs` | API pública (`verifyChain`, `document`, `VerifyError`, `CODES`, `MAX_FILE`) y orquestación de la cadena inicial/petición/ampliación. |
| `delivery.mjs` | Comprobación de una entrega: orden de firma exterior, recibo, perfil, revelaciones y posiciones. |
| `jws.mjs` | Verificación de una JWS compacta con `jose` y lectura de su contenido. |
| `receipt.mjs` | Perfil del recibo: partes de la presentación, nombres de posición, resúmenes y posiciones declaradas. |
| `disclosures.mjs` | Revelaciones, verificación SD-JWT con `@sd-jwt/core` y líneas resultantes. |
| `document.mjs` | Lectura estricta de JSON y validación contra el contrato de su versión. |
| `schemas.mjs` | Carga perezosa de los contratos de `schemas/`. |
| `encoding.mjs` | Base64url canónico y resumen SHA-256. |
| `guards.mjs` | Guarda de tipo de un objeto JSON aún sin validar. |
| `limits.mjs` | Única fuente de límites y tamaños. |
| `errors.mjs` | Códigos, `VerifyError` y atribución de un fallo a su archivo. |
| `types.mjs` | Tipos de datos en JSDoc, derivados de los contratos de `schemas/`; no contiene código. |
| `input.mjs` | Lectura acotada de los archivos de la línea de órdenes. |
| `cli.mjs` | Opciones, informe y línea de error. |

## Comprobar la herramienta

```sh
npm --prefix verify test
npm --prefix verify run typecheck
npm --prefix verify audit
npm --prefix verify outdated
```

`typecheck` comprueba los tipos JSDoc de los módulos con `checkJs` y `strict` (`verify/tsconfig.json`). Usa el TypeScript del entorno completo, así que necesita `npm ci` en la raíz; el verificador no lo instala ni lo necesita para ejecutarse.

Diecinueve pruebas cubren los cinco contratos originales, los ejemplos y emisiones nuevas del formato 2 (cubo completo, señuelos de la biblioteca, tamaño de archivo independiente del tamaño real, mezcla de versiones), casos nuevos con claves efímeras, firmas interior/exterior, perfil con firmas nuevas válidas, discrepancias de contexto, JSON estricto, el código y el archivo de cada clase de fallo y la salida del CLI: mensajes exactos de stderr, errores de uso, escapado para terminal y ausencia de esquemas o dependencias. El intercambio de desarrollo también comprueba emisiones Rust nuevas con este módulo. La ejecución sin red se ha contrastado en contenedor Linux ARM64; no es una auditoría externa ni una prueba nativa de Windows.
