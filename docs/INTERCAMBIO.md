# Intercambio de archivos y verificación

**Perfil SealedLines v1.** Los formatos de aplicación definidos aquí utilizan los mecanismos publicados en los RFC citados al final. No se asigna a ninguno de esos estándares el significado de una identidad real o de una prueba de origen. Las secciones 1 a 6 describen la versión 1, que no cambia. La [sección 7](#7-versión-2-menos-metadatos-en-los-huecos) define la versión 2, que solo modifica el recibo para revelar menos sobre lo no entregado. La aplicación de escritorio emite la versión 2 en todo expediente nuevo y sigue leyendo y ampliando los de la versión 1.

## 1. Tres archivos, dos niveles de firma

| Archivo lógico | Quién lo crea | Qué contiene                                                             | Quién lo admite                              |
| -------------- | ------------- | ------------------------------------------------------------------------ | -------------------------------------------- |
| `initial`      | Fuente        | Clave pública, recibo y posiciones elegidas dentro de la entrega firmada | Visor. Permite abrir un caso nuevo.          |
| `request`      | Visor         | Referencia al recibo, identificador de solicitud y una posición          | Fuente. Es una petición sin autenticar.      |
| `grant`        | Fuente        | Entrega firmada con la posición solicitada y el mismo recibo             | Visor con petición correspondiente guardada. |

Se usa un único sufijo `.slines`. La interfaz propone un nombre según la clase de archivo y en su idioma (en castellano, `entrega.slines`, `solicitud.slines` o `ampliacion.slines`), sin nombres ni referencias al origen; el núcleo solo añade el sufijo. La extensión y el nombre del archivo no deciden la validez.

El **recibo** es el JWT compacto firmado por la fuente que fija todas las posiciones del tramo mediante SD-JWT. Se conserva literalmente. Una **presentación** incluye ese mismo JWT y las revelaciones autorizadas en esa ocasión. Una **entrega** es un segundo JWS que firma la presentación exacta junto con las posiciones y, cuando proceda, la petición. El RFC 9901 §9.10 explica que un SD-JWT sin vinculación al titular protege cada valor, pero por sí solo no fija el subconjunto presentado. Esta es la razón de la firma exterior. La capa exterior es un contrato de SealedLines. No se implementa ni se anuncia como SD-JWT+KB.

## 2. Parámetros obligatorios

| Parámetro      | Regla v1                                                                                                                                                                                                                                                                                          |
| -------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Codificación   | JSON UTF-8 estricto sin BOM. Claves únicas en cada nivel, también dentro de cabeceras, contenidos firmados y revelaciones. Sin valores extra al final. Tipos exactos y nombres sensibles a mayúsculas.                                                                                            |
| Sobre          | `v` entero 1. Rechazar tipos desconocidos, campos no declarados, claves repetidas, fracciones, exponentes en enteros y profundidad superior a 12 niveles por documento JSON. Ver `schemas/envelope.schema.json`.                                                                                  |
| Tamaño         | Máximo de 12 MiB para una entrega, 4 KiB para una solicitud, 8 MiB para la presentación compacta, 256 KiB para el JWT del recibo, 1 KiB por cabecera decodificada y 32 KiB por revelación codificada. Medir bytes, no caracteres. Aplicar primero el máximo global.                               |
| Claves         | Un par ES256 nuevo de curva P-256 generado mediante biblioteca y aleatoriedad del sistema para cada expediente y etiqueta de destino. El mismo par firma el recibo y sus entregas con tipos protegidos distintos. La parte privada solo vive en el almacén cifrado de la fuente y memoria de uso. |
| JWK pública    | Únicamente `kty=EC`, `crv=P-256`, `x` e `y`. Coordenadas de 32 octetos cada una en base64url sin relleno. Validar la clave con la biblioteca JOSE.                                                                                                                                                |
| Cabecera JWS   | Exactamente `alg=ES256` y `typ` protegido. Para el recibo, `sealedlines+sd-jwt`. Para la entrega, `sealedlines-delivery+jwt`. Ninguna resolución de claves por red ni selección del algoritmo a partir del contenido recibido.                                                                    |
| Serialización  | JWS compacto de tres partes según RFC 7515. Base64url canónico sin relleno en todos los campos correspondientes. Usar la representación JWS nativa de ES256. Los bytes firmados se conservan literalmente.                                                                                        |
| IDs            | `requestId` en UUIDv4 minúsculo. `iss` es un identificador local aleatorio de expediente con forma `urn:uuid:<UUIDv4>`. Cada expediente lo vincula a su clave al guardar el primer recibo. No denota a una persona ni se resuelve en Internet.                                                    |
| Referencia     | `receiptId = BASE64URL(SHA-256(ASCII(JWS compacto del recibo)))`, sin relleno. Tiene 43 caracteres. Comparar entero. La huella sirve para localizar y cotejar, nunca sustituye la verificación de firma.                                                                                          |
| Tiempo         | Se omiten fechas y marcas de tiempo. No se usa un JWT de acceso, credencial de identidad ni servicio de autenticación. No hay caducidad remota. Instanciar un verificador aislado para estos dos tipos con política explícita sin exigir `exp`.                                                   |
| Campos ocultos | Algoritmo SD-JWT `sha-256`. Una sal aleatoria independiente por posición, elegida por la biblioteca, de 16 a 64 octetos en base64url sin relleno. Nunca derivarla del texto. No producir ni admitir señuelos, recursión extra o revelaciones por palabras.                                        |

Los esquemas JSON Schema 2020-12 cubren la forma. Aplicar además límites por bytes, tipos de números en la representación de entrada, orden, longitudes exactas, igualdad entre secciones, vínculo con el estado local y verificación mediante bibliotecas. Los ejemplos de esta guía que contienen nombres simbólicos no son archivos válidos. Los archivos de `examples/interop/` sí contienen firmas reales sobre datos ficticios.

## 3. Construcción del recibo

1. Asignar posiciones enteras de 1 a `n` en el tramo revisado. La clave externa es `m` seguida de tres dígitos decimales, desde `m001` hasta `m256`. No usar el índice global de la conversación.
2. Crear los campos públicos `v`, `iss`, `n` y una propiedad por posición. Bajo cada propiedad colocar una única propiedad interior de igual nombre con el valor atómico `{"alias":"A","text":"…"}`. En el marco de divulgación de la biblioteca marcar **solo esa propiedad interior** como divulgable. No hay alias o marcas horarias en la superficie pública.
3. Solicitar a la biblioteca la emisión SD-JWT. El JWT firmado contiene, además, `_sd_alg` en la raíz y un objeto con una lista `_sd` de un elemento por posición. Todos los resúmenes son distintos y válidos. El emisor comprueba el recibo generado antes de usarlo. La firma de ambos niveles usa la misma clave de ese expediente y nunca una clave global de la instalación.
4. Guardar la representación completa con todas las revelaciones en el almacén de la fuente. Hacer una comprobación completa de correspondencia con los triples originales. Para cada entrega extraer la selección autorizada usando la biblioteca. **Nunca volver a emitir el JWT interior** al responder.
5. Conservar los valores de divulgación codificados originales. El receptor verifica cada valor contra su casilla. Las posiciones se leen de la estructura firmada y del nombre interior coincidente, nunca del orden en que llegan los valores.

Ejemplo lógico de una casilla antes de emitir, del marco que la selecciona y de su forma pública tras emitir. El método concreto de configuración del marco depende de la biblioteca elegida.

```json
{
  "entrada": {
    "m002": { "m002": { "alias": "A", "text": "Voy a denunciar el vertido." } }
  },
  "marco": { "m002": { "_sd": ["m002"] } },
  "salida_publica": { "m002": { "_sd": ["RESUMEN_DE_LA_REVELACION"] } }
}
```

El contenido del recibo firmado satisface `receipt.schema.json`. Su conjunto de propiedades es exactamente `{v, iss, n, _sd_alg, m001, ..., mNNN}` con `1 ≤ n ≤ 256`, sin saltos. El objeto interior de cada posición contiene exclusivamente `_sd` con un único resumen de 32 octetos. El JWT no contiene un resumen global del TXT, el nombre del caso, el destinatario, la selección inicial, datos de dispositivo ni fechas.

La revelación decodificada cumple `disclosure.schema.json` y es el array de tres elementos definido en RFC 9901 §4.2.1, con sal, nombre de propiedad interior y valor. Una vez procesada, el alias es una única letra ASCII A–Z y el texto literal mide de 1 a 8 192 bytes UTF-8, sin NUL, CR ni cuerpos compuestos únicamente de espacio en blanco. La serialización de emisión usa UTF-8 compacto, sin escapes innecesarios. Comprobar todos los tamaños antes de fijar: quien emite no admite un texto que, escrito como cadena JSON, pase de 16 384 bytes sin contar las comillas, de modo que la revelación mayor mide 21 922 caracteres en base64url y siempre cabe en los 32 768 que admite quien la lee. Es una regla de emisión: quien lee no la aplica. Una forma excepcionalmente grande se rechaza con explicación y no se trunca. Las sales y revelaciones de las posiciones restantes jamás se añaden al sobre.

## 4. Entregas y petición

### Primera entrega

El archivo es un objeto con `v=1`, `kind="initial"`, `key` igual a la JWK pública y `delivery` igual al JWS exterior. El cuerpo verificado de `delivery` contiene exactamente `v`, `kind`, `receiptId`, `slots` y `presentation`. Los dos primeros campos coinciden con el sobre. La lista `slots` contiene entre 1 y `n` enteros en orden ascendente estricto.

`presentation` adopta la forma compacta SD-JWT sin KB-JWT. Empieza por el JWS del recibo, seguido de una tilde. A continuación viene cada revelación base64url y su tilde final, una por posición elegida. No se incluyen posiciones privadas. Emitir en orden de posición. Validar la igualdad exacta del conjunto revelado con la lista firmada incluso si la biblioteca reordena las revelaciones.

La primera entrega válida abre un expediente del visor con la clave suministrada y la etiqueta «Recibo sin cotejar». La aplicación permite mostrar y pegar el identificador íntegro para cotejarlo con el que facilita la fuente por otro canal. La comparación es local y no se persiste el texto pegado. El botón de copiar exige acción explícita. Si se introduce un identificador diferente durante el cotejo manual, marcar discrepancia y suspender nuevas solicitudes y ampliaciones hasta resolverla mediante un cotejo correcto. No reemplazar la referencia.

### Solicitud

Un archivo de solicitud contiene solo los cinco campos siguientes. El ejemplo corresponde al vector incluido.

```json
{
  "v": 1,
  "kind": "request",
  "receiptId": "456Dnf6bUWrnYAxSMNzXhS75-YneQ-iTTXvSJP_k1bQ",
  "requestId": "f40a6e40-872a-402e-9d51-eaa0ea3f5076",
  "slot": 2
}
```

El visor conserva una solicitud por posición y guarda el identificador y los bytes exactos antes de escribirla en disco. Si cancela, impide su reexportación y la incorporación de una respuesta hasta que la persona elija «Reactivar petición» con el mismo identificador. La fuente busca el expediente por `receiptId`, comprueba el rango y exige confirmación humana de posición, contenido y destinatario esperado. No inferir identidad de la solicitud. Una negativa se registra localmente y no genera contenido transferible. Si la posición ya se autorizó, la fuente no emite una nueva ampliación automática. Para recuperar una entrega perdida se reexporta la operación original. Si el visor perdió su solicitud local sin poder recuperarla, se inicia otro expediente con consentimiento de la fuente. Si otra instalación del visor que conserva el recibo vuelve a pedirlo con otro identificador, la fuente verá que ya se denegó esa posición. Se puede rechazar nuevamente. Nunca aceptar por una decisión anterior.

### Ampliación

El archivo contiene `v=1`, `kind="grant"` y `delivery`. No admite una clave nueva. El contenido firmado exterior añade `requestId` a los campos de la primera entrega y fija `kind="grant"`. La lista `slots` incluye exactamente la posición pedida y `presentation` solo esa revelación, con el mismo recibo interior que en la primera entrega. El visor usa exclusivamente la clave ya fijada. Para elegir expediente puede obtener el identificador de un contenido todavía no verificado, con el único fin de buscar una referencia local. No mostrar ni guardar datos hasta completar las validaciones.

## 5. Secuencia obligatoria del verificador

1. Leer desde el selector nativo con límite de tamaño. Validar estructura de sobre, versión, profundidad, claves únicas, enteros, codificación y tipo admitido en el modo actual.
2. Para una petición, aplicar los controles de estado y salir al flujo de consentimiento. Para una entrega, exigir la cabecera exterior exacta. Usar la clave candidata validada en `initial` o exclusivamente la clave local en `grant`. Verificar la firma exterior sobre los bytes recibidos con JOSE.
3. Validar el cuerpo de entrega. Extraer el JWS del recibo de la presentación y recalcular la referencia. Exigir igualdad con la firmada y, en ampliaciones, coincidencia **byte por byte** del JWS con el que ya guardó el visor, además del mismo emisor y la misma clave.
4. Validar la cabecera interior exacta, la firma interior, el perfil completo del recibo y las revelaciones mediante la biblioteca SD-JWT. Comprobar las casillas antes y después de su procesamiento. Exigir una revelación por cada posición declarada, sin valores ignorados ni duplicados. Rechazar permisos no expresados por la selección firmada.
5. Validar la lista de posiciones, rango, nombres interiores, cuerpos y alias. Primero, si ya se incorporó exactamente el mismo JWS exterior válido, devolver «Ya comprobada» sin escribir ni exigir que una petición siga pendiente. Si se usa el mismo identificador ya resuelto con datos distintos, rechazar. Para una ampliación nueva exigir la petición pendiente del mismo recibo, mismo identificador y misma posición. Si está cancelada, solo una reactivación explícita independiente permite volver a intentar la importación.
6. Antes de confirmar solo se presenta un resumen técnico con recibo, tipo y posiciones, sin texto ni alias. Confirmar todo en una sola transacción. Si hay error, ninguna posición, solicitud, referencia ni estado de cotejo cambia. Solo tras confirmar se proyecta el resultado en la interfaz.

Una segunda entrega inicial con el mismo recibo y JWS exterior idéntico es idempotente. Otra selección inicial bajo la misma referencia genera conflicto y no sustituye ni amplía la primera. Un recibo diferente se puede abrir como expediente nuevo tras una elección explícita. Nunca se fusiona por coincidencia de texto o alias.

## 6. Decisiones de implementación

Evaluar en la primera tarea un adaptador en Rust para [affinidi-sd-jwt](https://docs.rs/affinidi-sd-jwt/latest/affinidi_sd_jwt/) y una biblioteca JOSE con ES256 y verificación de JWK pública, por ejemplo [jsonwebtoken](https://docs.rs/jsonwebtoken/latest/jsonwebtoken/). Son candidatas. Comprobar versión publicada, soporte de cabecera personalizada, marcos anidados, selección por clave, validación de divulgaciones, fuentes de aleatoriedad, límites, licencia y compilación antes de fijar versiones en Cargo.lock.

Si una candidata no admite el perfil, probar otra implementación mantenida de RFC 9901. Documentar la decisión. Evitar adaptar los datos después de firmarlos o escribir primitivas criptográficas propias. Si el perfil exige cambios de interoperabilidad, registrar una decisión técnica, actualizar contratos y ejemplos conjuntamente y no declarar compatible un formato que diverja. Antes de liberar la v1, comprobar ida y vuelta con una segunda implementación independiente o documentar claramente lo que queda sin contrastar.

### Fuentes primarias

- [RFC 9901, formato y validación de SD-JWT](https://www.rfc-editor.org/rfc/rfc9901.html), especialmente §§4, 7, 9.10, 9.11 y 10.
- [RFC 7515, JSON Web Signature](https://www.rfc-editor.org/rfc/rfc7515.html), [RFC 7517, JSON Web Key](https://www.rfc-editor.org/rfc/rfc7517.html) y [RFC 7518, algoritmos JOSE](https://www.rfc-editor.org/rfc/rfc7518.html).
- [RFC 8725, buenas prácticas para JWT](https://www.rfc-editor.org/rfc/rfc8725.html) y [RFC 9864, identificadores de algoritmo](https://www.rfc-editor.org/rfc/rfc9864.html).

## 7. Versión 2: menos metadatos en los huecos

El recibo v1 declara el número exacto de mensajes del tramo y numera las posiciones desde el primero. La versión 2 mantiene todo el modelo (recibo SD-JWT conservado literalmente, firma exterior por entrega, petición por posición, ampliación de una sola posición) y cambia el recibo para que quien lo reciba no sepa cuántos mensajes fijó la fuente ni dónde empieza y acaba el tramo. El motivo, las alternativas y los límites están en la [decisión 0015](decisions/0015-formato-v2-metadatos.md).

### Qué cambia

| Elemento          | Regla v2                                                                                                                                                                                                                                                                                                                                  |
| ----------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Versión           | `v` entero 2 en el sobre, en la entrega firmada y en el recibo. Las tres coinciden; cualquier mezcla se rechaza. Esquemas `envelope-v2`, `delivery-v2` y `receipt-v2`. Cabecera JWS y revelación usan los contratos v1.                                                                                                                   |
| Tamaño del recibo | `n` es un cubo: 16, 32, 64, 128 o 256, el menor que contiene el tramo real. El recibo tiene exactamente las propiedades `m001` … `mNNN` de ese cubo. `n` ya no es el número de mensajes.                                                                                                                                                  |
| Relleno           | Cada posición sin mensaje contiene un único resumen señuelo de SD-JWT (RFC 9901 §4.2.5) generado por la biblioteca. Tiene la forma de una posición real no revelada, `{"_sd":["…"]}`, y no existe revelación que lo abra. Los señuelos solo se admiten así: uno por posición de relleno. Las posiciones con mensaje siguen las reglas v1. |
| Colocación        | Los mensajes ocupan posiciones contiguas `d+1 … d+t`. El desplazamiento `d` se elige al azar, uniforme entre 0 y `n − t`, con el generador del sistema. No hay relleno entre mensajes.                                                                                                                                                    |
| Posiciones        | `slots`, `slot` y el nombre interior de cada revelación usan posiciones del recibo, no índices del tramo. La contigüidad entre posiciones conserva el significado de «anterior».                                                                                                                                                          |
| Petición          | No tiene versión 2. Es el mismo documento `request` con `v` = 1 y `slot` entre 1 y `n`.                                                                                                                                                                                                                                                   |
| Lo demás          | Claves, cabeceras, tipos JWS, `receiptId`, `requestId`, límites, orden de las revelaciones y secuencia del verificador, sin cambios.                                                                                                                                                                                                      |

Ejemplo lógico de un tramo de tres mensajes en un cubo de 16 con desplazamiento 2. Solo se entrega la posición 5.

```json
{
  "v": 2,
  "iss": "urn:uuid:…",
  "n": 16,
  "_sd_alg": "sha-256",
  "m001": { "_sd": ["SEÑUELO"] },
  "m002": { "_sd": ["SEÑUELO"] },
  "m003": { "_sd": ["RESUMEN_DE_UN_MENSAJE_NO_ENTREGADO"] },
  "m004": { "_sd": ["RESUMEN_DE_UN_MENSAJE_NO_ENTREGADO"] },
  "m005": { "_sd": ["RESUMEN_DE_LA_REVELACION_ENTREGADA"] },
  "m006": { "_sd": ["SEÑUELO"] },
  "…": "hasta m016"
}
```

Quien recibe el archivo ve dieciséis resúmenes de 32 octetos y una revelación. No puede distinguir `m001` de `m003`.

### Peticiones sobre relleno

El visor muestra todas las posiciones del cubo y puede pedir cualquiera que no esté revelada. Si la posición es de relleno, la fuente lo ve al abrir la petición (`PROTO_FILLER`, «Esa posición es de relleno: no hay ningún mensaje que compartir»), no puede concederla y no se genera ningún archivo ni se anota nada en el expediente. Para el visor es indistinguible de una negativa, que tampoco se comunica. La confirmación de exposición total de la fuente se calcula sobre los mensajes reales: el destinatario seguirá viendo posiciones privadas aunque se le haya entregado todo el tramo.

### Qué aprende el receptor y qué no

No aprende, dentro del cubo: cuántos mensajes tiene el tramo; cuántos mensajes reales preceden al primero revelado o siguen al último; si queda o no contexto sin entregar en los extremos. El recibo, y por tanto la parte del archivo que no son revelaciones, tiene la misma forma y el mismo tamaño para cualquier tramo del mismo cubo.

Sí aprende, igual que en la v1 o como consecuencia del diseño:

- el cubo: con `n` = 16 el tramo tiene de 1 a 16 mensajes; con un cubo mayor, más de la mitad del cubo;
- una cota inferior: el tramo abarca al menos desde la primera posición revelada hasta la última;
- las distancias exactas entre mensajes revelados, porque todo lo que queda entre dos mensajes revelados son mensajes reales;
- el orden de los mensajes revelados y cuántos se revelan en cada entrega;
- la longitud de cada texto revelado, y con ella el tamaño de cada archivo; los textos no se rellenan;
- una pista estadística débil sobre el tamaño: el desplazamiento es uniforme, pero su rango depende del tamaño, así que una posición revelada muy cerca de un extremo del cubo es más probable con tramos grandes;
- la clave pública, la referencia del recibo, los identificadores de petición y el alias de cada mensaje revelado.

Con el tiempo, una fuente que concede todo lo que existe deja como únicas posiciones privadas el relleno y lo que decidió no entregar. El destinatario no puede separar una cosa de otra, y la fuente tampoco puede demostrarle que no queda nada.

### Compatibilidad y negociación

- No hay negociación en línea: las aplicaciones no se conectan. La versión la decide quien emite y va en el archivo.
- Un lector que solo conoce la v1 rechaza un archivo v2 con `PROTO_VERSION` («Formato de otra versión») antes de validar ningún otro campo, sin cambiar su estado. SealedLines Verify anterior lo rechaza con `E_SCHEMA`. Ambos comportamientos se han ejecutado con el código previo a esta versión sobre `examples/interop-v2/`.
- Este lector admite `v` = 1 para los tres tipos de sobre y `v` = 2 para `initial` y `grant`. Cualquier otra versión, o un `request` con `v` = 2, es `PROTO_VERSION`.
- Un expediente es de una sola versión: la ampliación debe llevar literalmente el recibo conservado, así que una ampliación v1 nunca entra en un expediente v2 ni al revés.
- La emisión por defecto es v2 ([decisión 0025](decisions/0025-emision-v2-por-defecto.md)): todo expediente que crea la aplicación de escritorio, también con «Compartir con otra persona», se emite con `SourceCase::new_v2`. No hay opción para elegir versión. Un expediente v1 ya existente conserva su versión: se abre, se reexporta y se amplía en v1, y no se migra.
- La fuente ve sus mensajes con la posición del recibo, la misma que ve y pide el lector. En el borrador, antes de emitir, los elige por su número de orden y el núcleo lo traduce a la posición.
- Tamaño medido de una entrega v2 con un mensaje breve: 2,7 KiB y 15 códigos con el cubo de 16; 4,5 KiB y 24 códigos con el de 32; 29 KiB y 155 códigos con el de 256, que es también lo que mide el tramo máximo en la v1. Los límites de archivo (12 MiB) y de intercambio por códigos (48 KiB, 256 códigos) no cambian.
- `examples/interop-v2/` contiene una entrega inicial, una petición, su ampliación y una petición sobre relleno, con firmas reales sobre datos ficticios y claves efímeras. Son contratos de lectura de la v2.

## 8. Intercambio sin archivos mediante códigos

Cualquiera de los tres archivos lógicos puede pasar de una pantalla a la cámara de otro equipo como una secuencia de códigos QR. Es **otro medio de transporte para los mismos bytes**: no añade tipos de archivo, firmas ni estados, y no sustituye al intercambio por archivo. La decisión y sus alternativas están en [0013](decisions/0013-intercambio-por-codigos.md).

### Formato de trama v1

El emisor trocea los bytes exactos del archivo `.slines` en trozos de 192 bytes (el último puede ser más corto) y antepone a cada uno una cabecera binaria de 43 bytes. Cada trama viaja en un código QR en modo byte, versión 11 y corrección de errores M (61 módulos por lado).

| Desplazamiento | Bytes | Campo                | Regla                                         |
| -------------: | ----: | -------------------- | --------------------------------------------- |
|              0 |     2 | Marca                | ASCII `SL`.                                   |
|              2 |     1 | Versión de trama     | `1`. Otro valor se rechaza con `QR_VERSION`.  |
|              3 |     2 | Total de tramas      | Entero sin signo, orden de red. De 1 a 256.   |
|              5 |     2 | Índice               | Desde 0, menor que el total.                  |
|              7 |     4 | Longitud del archivo | Bytes del conjunto. De 1 a 49 152 (48 KiB).   |
|             11 |    32 | Huella               | SHA-256 del archivo completo.                 |
|             43 | 1–192 | Trozo                | Bytes del archivo a partir de `índice × 192`. |

Reglas del lector, todas en el núcleo Rust:

1. El total debe ser exactamente `⌈longitud / 192⌉`, y cada trozo debe medir 192 bytes salvo el último, que mide el resto. Solo hay una forma válida de trocear un archivo. Una trama que no cumpla la forma se rechaza con `QR_FRAME` y no altera lo ya leído.
2. La terna total, longitud y huella identifica el envío. Una trama válida con otra terna se rechaza con `QR_FOREIGN` sin perder el progreso: no se mezclan dos envíos.
3. Las tramas pueden llegar repetidas, desordenadas o con huecos. El emisor las muestra en bucle y el lector conserva la primera copia de cada índice hasta tenerlas todas.
4. Con todas las tramas, el lector concatena los trozos y exige la longitud anunciada y la huella SHA-256. Si no coinciden, descarta todo con `QR_DIGEST` y la lectura empieza de nuevo. La huella detecta errores de transporte; **no autentica nada**.
5. Los bytes recompuestos entran por la misma función que un archivo elegido en el diálogo y siguen íntegra la secuencia del apartado 5: mismo resumen previo sin texto ni alias, misma confirmación y misma transacción. Un envío completo con contenido alterado se rechaza allí.

Límites: 256 tramas y 48 KiB por envío. Una salida mayor se rechaza con `QR_TOO_LARGE` **antes** de reservarla y debe guardarse como archivo. Las imágenes de cámara que recibe el núcleo son de luminancia, un byte por píxel, con un máximo de un millón de píxeles; otra forma se rechaza con `QR_IMAGE`. Las imágenes no se guardan ni se registran.

### Lo que viaja y lo que no

Por códigos viaja exactamente lo que viajaría en el archivo, más la cabecera de transporte (tamaño, número de tramas y huella del propio archivo). No viajan la emisión completa, sales, revelaciones de posiciones privadas, claves privadas, etiquetas locales ni rutas. Quien vea o grabe la pantalla durante el envío obtiene una copia equivalente al archivo; quien vea solo algunos códigos obtiene fragmentos de ese mismo archivo. La pantalla es un canal como cualquier otro: la fuente debe comprobar quién la tiene delante.

Una salida mostrada como códigos queda reservada en el almacén igual que una escrita en disco y cuenta en el acumulado. No se marca como escrita, porque no existe archivo, y puede repetirse por códigos o por archivo con los mismos bytes, sin volver a firmar. Mostrar los códigos no confirma que alguien los haya leído.
