# 0050 · `verify/` se cierra por mutación de todos sus módulos, no por la lista de cada auditoría

Fecha: 27 de diciembre de 2026. Revisada ese mismo día tras la auditoría 15: nuevos operadores, la construcción de la página dentro de la medida, una pasada completa sin herencia y tres juicios corregidos.

## Contexto

La auditoría 14 (`planning/AUDITORIA-14-ANDROID-VERIFY.md`) dio a `verify/` un 10 en arquitectura y un 8,5 en código. No encontró un defecto del producto: encontró reglas de seguridad que se podían quitar sin que fallara ninguna prueba. Dos bloqueantes (la ampliación que transporta el mismo recibo, V-B1; cuatro rechazos de revelación y de codificación, V-B2), nueve menores y siete mutantes supervivientes de cuarenta hechos a mano. Una prueba que decía cubrir la codificación no canónica pasaba por otro motivo, y un comentario decía probar una ampliación de otro recibo que la prueba nunca presentaba.

Es el mismo patrón que cerró Rust en la [decisión 0044](0044-los-rechazos-se-miden-por-mutacion.md) e iOS en la [0046](0046-la-aplicacion-de-ios-se-cierra-por-mutacion.md): el auditor muestrea, cada ronda cierra su lista y la siguiente encuentra otra. El fallo está en el criterio de cierre.

La auditoría 15 (`planning/AUDITORIA-15-ANDROID-VERIFY.md`) subió el código a 9,0 y enseñó tres límites de la primera medida. Uno, de alcance: la construcción de la página (`scripts/verify-html/`) quedaba fuera, y ahí la política de contenido solo se comparaba consigo misma (V-B3) y ninguna guarda del montaje tenía prueba (V-N3). Otro, de operadores: ninguno cambiaba el orden de dos comprobaciones, y el orden decide qué fallo se comunica (V-N1, seis sitios). El tercero, de método: 1752 de los 1753 muertos se heredaban de rondas anteriores. Además, tres juicios de equivalencia de esta decisión no se sostenían. Esta revisión los corrige y repite la medida entera.

## Decisión

### 1. El criterio de cierre es la mutación de todos los módulos

Una línea de `verify/*.mjs`, de `verify/web/*.mjs`, de `scripts/verify-html/*.mjs` o de `scripts/verify-html.mjs` está cerrada cuando cambiarla hace fallar una prueba, o cuando consta aquí por qué ninguna puede fallar. Lo mismo vale para el orden entre dos líneas. Se miden los 26 módulos de producción con código: los 23 del verificador (`types.mjs` solo tiene tipos) y, desde la auditoría 15, los tres que construyen la página. Los siete catálogos de `web/texts/` son datos y los cubre la prueba de paridad de claves y marcadores.

No forma parte de `scripts/check.sh`: una pasada completa son horas. Se repite al cerrar una auditoría o al tocar el verificador.

### 2. Cómo se mide

El mutador es propio y no añade dependencias: usa el analizador `acorn` que ya instala `lint/` (lo trae ESLint) y los módulos estándar de Node. Vive fuera del repositorio (abajo, «Dónde están los guiones»).

Veinticinco operadores sobre el árbol sintáctico. Los siete últimos de la tabla son de la auditoría 15:

| Operador               | Mutación                                                                                                                              |
| ---------------------- | ------------------------------------------------------------------------------------------------------------------------------------- |
| `cond`                 | La condición de cada `if`, de cada ternario y de cada `check(…)`: forzada a verdadero (es quitar la regla), a falso y negada          |
| `logic`                | Cada `&&` y `\|\|` cambiado por el otro, y sin su lado izquierdo o sin el derecho; cada `??` sin uno de sus lados                     |
| `cmp`                  | `===` por `!==` y al revés; `<` por `<=`, `>` por `>=` y al revés                                                                     |
| `not`                  | Cada `!`, quitado                                                                                                                     |
| `ret`, `throw`         | Cada `return` y cada `throw`, quitados; lo que devuelve una condición, forzado a verdadero y a falso                                  |
| `stmt`, `loop`, `case` | Cada sentencia, cada bucle y cada rama de un `switch`, quitados                                                                       |
| `const`                | Cada número, más uno y menos uno                                                                                                      |
| `code`                 | Cada código de error escrito, por el anterior y por el siguiente de la lista                                                          |
| `str`, `bool`, `regex` | Cada texto vaciado, cada booleano invertido, cada expresión regular cambiada por una que lo acepta todo y por otra que no acepta nada |
| `arith`                | `+` por `-`, `*` por `/`, `\|` por `&`, `++` por `--`, `+=` por `-=`                                                                  |
| `elem`, `prop`         | Cada elemento de una lista y cada propiedad de un objeto, quitados                                                                    |
| `swap`                 | Cada sentencia de un bloque, detrás de la siguiente y detrás de las dos siguientes: el orden de dos comprobaciones consecutivas       |
| `logic-order`          | Los dos operandos de cada `&&`, `\|\|` y `??`, en el otro orden                                                                       |
| `optional`             | Cada `?.`, sin la guarda                                                                                                              |
| `nullish`              | Cada `??` por `\|\|` y por `&&`; cada `??=` por `=` y por `\|\|=`                                                                     |
| `default`              | Cada valor por omisión de un parámetro o de un campo desestructurado, quitado; si es una constante con nombre, además más y menos uno |
| `arg`                  | Cada argumento de una llamada, sustituido por `undefined`                                                                             |
| `arg-swap`             | Cada par de argumentos vecinos de una llamada, en el otro orden                                                                       |

Cada mutante se aplica a una copia del árbol y se le pasan las pruebas hasta la primera que falla: las del núcleo y de la línea de órdenes, archivo por archivo, y después las de la página, que la construyen con el mutante dentro; a los de la construcción, las de `scripts/verify-html/` y las de la página. Un mutante que deja una prueba sin terminar en 150 segundos cuenta como muerto por plazo, y se anota aparte.

No hay herencia entre rondas: en la pasada que se publica se mide cada mutante sobre el código final. Una ronda anterior solo puede decir qué archivo de pruebas se le pasa primero a cada mutante (`--order`); si ahí no muere, pasa por todos los demás, como cualquiera.

Cada ejecución es un grupo de procesos propio que se corta entero (la prueba y lo que haya lanzado: la línea de órdenes, el empaquetador) al primer fallo, al vencer el plazo, si pasa de 3 GiB de memoria y cuando el guion termina o recibe una señal; lleva además dentro un vigilante que corta el grupo aunque el guion haya muerto. En la primera medida se cortaba la prueba y no sus hijos, y quedaron procesos de `cli.mjs` huérfanos con gigas de memoria. Tope de 4 GiB por archivo, salida acotada y una carpeta temporal por ejecución, que se borra al acabar. A los supervivientes se les pasa después la comprobación de tipos (`tsc`, la de `scripts/check.sh`) y se anotan aparte: una regla que solo sostiene el tipo no está probada por su comportamiento.

Condición para empezar: la copia sin mutar pasa todas las pruebas. Controles: los siete mutantes que la auditoría dio por supervivientes y sus cuatro reglas de V-B2, hechos a mano sobre el código nuevo, mueren (`a-mano.sh`); y 120 mutantes tomados al azar entre los dados por muertos en rondas anteriores se volvieron a medir sobre el código final: los 120 mueren.

### 3. Qué se hace con un superviviente

Una de tres cosas: una prueba que lo mata; el código sobra y se retira; o es equivalente y se justifica aquí, uno a uno.

Para las reglas que el contrato de `schemas/` también expresa hay una cuarta herramienta, que no es una excepción: el núcleo recibe los contratos inyectados (`createVerifier`), así que `test/defense.mjs` le da uno que lo admite todo en lugar del que se prueba. Lo que sigue rechazándose lo rechaza el código. Así dejan de ser «defensa en profundidad razonable» sin prueba, que es como las describía el menor 7.

## Qué cambió en el código

Medir obligó a decidir, regla por regla, quién la sostiene. Lo que resultó duplicado se retiró; no se añadió ninguna supresión.

- **Base64url canónico es una sola regla** (`encoding.mjs`): al volver a codificar los bytes sale el mismo texto. Sustituye a la expresión regular del alfabeto, la longitud mínima y la comparación final, que se tapaban entre sí. Sin tope de tamaño propio: lo pone quien tiene uno que decir.
- **El contenido que se lee de una firma es el que la biblioteca verificó** (`jws.mjs`), no otra descodificación comparada después. Se retiran el tamaño de la firma y el recuento de sus tres partes, que decide JOSE con el mismo código; el contenido y la firma siguen exigiéndose canónicos, que JOSE no mira.
- **Las coordenadas de la clave** (`chain.mjs`) solo se exigen canónicas; que sean un punto de la curva lo decide la biblioteca.
- **Una posición del recibo se compara entera** (`disclosures.mjs`): lo que la biblioteca reconstruye, escrito como JSON, es la revelación leída bajo su nombre, o nada. Cuatro comprobaciones parciales pasan a ser dos.
- **Las posiciones declaradas dejan de ser un paso aparte** (`receipt.mjs`): que estén en rango y en orden lo exige ya la comparación con las reveladas, con el mismo código.
- **La sintaxis de JSON la decide `JSON.parse`** (`document.mjs`); el árbol del analizador tolerante solo añade lo que aquel calla (claves repetidas, forma de los números, Unicode mal formado). Antes se pedía al tolerante que no tolerase y se volvía a analizar.
- **La línea de órdenes lee a trozos** (`input.mjs`, menor 8) y cuenta lo leído: ya no reserva 12 MiB por archivo ni consulta dos veces qué es.
- **El cotejo es un código** (`pending`, `matched`), no prosa en castellano (menor 1); el texto lo pone cada adaptador. La referencia se coteja en el núcleo sin los blancos que la rodean: antes solo los quitaba la página (menor 3).
- **Envoltorios a los que no llegaba nada**: el `try` de `verifyChain`, la guarda de cadena de texto en `verifyJws`, una clase sin regla de estilo en la vista, `TextDecoder` en lo que la página mira del navegador (sin él el guion no arranca).

### Cambios observables

- `verifyChain` devuelve `comparison: "pending" | "matched"`. La salida de `cli.mjs` no cambia: sigue escribiendo «pendiente» e «identificador coincidente».
- `--receipt-id " REFERENCIA "` coincide con `REFERENCIA`. Una referencia de solo blancos sigue siendo `E_RECEIPT_MISMATCH`.
- Una entrega con posiciones declaradas inválidas **y además** una revelación inválida se comunica ahora con el código de la revelación (`E_DISCLOSURE` o `E_SD_JWT`), que se comprueba antes; con solo las posiciones mal, sigue siendo `E_POSITION`.
- Un archivo mayor de 12 MiB se sigue rechazando con `E_SIZE`, pero la línea de órdenes lee antes sus primeros 12 MiB.

## Resultado

Sobre el código auditado (`da9b49c0`) solo llegaron a medirse `chain.mjs` y parte de `cli.mjs` antes de cortar la ronda para trabajar: 253 mutantes y 20 supervivientes, entre ellos los de V-B1. Sirve de control de que el mutador encuentra lo que encontró el auditor, no de cifra «antes».

Código final:

| Módulos                                                   | Mutantes | Muertos por una prueba | Sobreviven a las pruebas | de ellos, mueren por tipos | Equivalentes justificados |
| --------------------------------------------------------- | -------: | ---------------------: | -----------------------: | -------------------------: | ------------------------: |
| Núcleo e informe (14 módulos)                             |      995 |                    969 |                       26 |                         23 |                         3 |
| Adaptadores de Node (`cli`, `input`, `schemas`, `verify`) |      183 |                    159 |                       24 |                          9 |                        15 |
| Página (`web/`, 5 módulos)                                |      630 |                    625 |                        5 |                          4 |                         1 |
| **Total**                                                 | **1808** |               **1753** |                   **55** |                     **36** |                    **19** |

De los 1753 muertos, 21 lo son por tiempo (bucles que el mutante deja sin fin). Las pruebas pasaron de 80 a 128 (70 del núcleo y la línea de órdenes, 58 de la página).

### Los 19 que pasan pruebas y tipos

| Dónde                               | Mutante                                                                              | Por qué ninguna prueba puede fallar                                                                                                                                                   |
| ----------------------------------- | ------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `input.mjs:15-17` (10)              | `O_NOFOLLOW` y `O_NONBLOCK` quitados de la apertura, o su valor por omisión cambiado | Solo actúan si la ruta cambia entre `lstat` y la apertura; sin esa carrera, `lstat` rechaza antes el enlace, el directorio y el dispositivo. No hay forma determinista de provocarla. |
| `input.mjs:20` (2)                  | Trozo de lectura de 65 535 o 65 537 bytes                                            | Cualquier tamaño de trozo lee lo mismo; la prueba del archivo que no cabe en una lectura pasa con los tres.                                                                           |
| `document.mjs:52`, `:66`, `:67` (3) | El recorrido del anidamiento empieza una posición antes o acaba una después          | Leer fuera del texto da `NaN`, que no es comilla ni corchete: la cuenta no cambia.                                                                                                    |
| `schemas.mjs:32` (2)                | Ajv sin `strict: true`                                                               | Solo cambia ante un contrato mal escrito; los ocho de `schemas/` compilan igual. Se conserva para el siguiente.                                                                       |
| `schemas.mjs:37` (1)                | `E_SCHEMAS_UNAVAILABLE` sin `cause`                                                  | La causa es para quien depura; la línea de órdenes no la imprime y los contratos se cargan una vez por proceso.                                                                       |
| `web/app.mjs:303` (1)               | El aviso de «varios archivos» empieza activo                                         | Solo se pinta con un archivo inicial, y elegirlo o soltarlo lo fija antes.                                                                                                            |

### Los 36 que solo mueren por tipos

`tsc` los rechaza, y `scripts/check.sh` lo ejecuta, pero no hay prueba de comportamiento. Uno a uno o por grupo homogéneo:

- **Guardas que solo exige el tipo** (18): `document.mjs:86`, `:87`, `:89` (4), `:121`, `:155` (hijos de un nodo y árbol de un texto que ya es JSON: nunca faltan); `cli.mjs:93` (3: forma del error al cargar el verificador); `web/app.mjs:268`, `:288`, `:345`; `jws.mjs:123`; `cli.mjs:68` (2) y `web/app.mjs:303` (valores iniciales que, ausentes, valen lo mismo). En ejecución el mutante hace lo mismo que el original.
- **Clasificación de los códigos** (10, `errors.mjs:53-73`): las cinco entradas `unchecked`. `isVerdict` solo mira `rejected`; la entrada existe para que el tipo obligue a clasificar un código nuevo, y es el tipo quien lo exige.
- **`document.mjs:224`** (1): versión por omisión 0 en vez de 1. Cualquier valor que no sea 2 elige los mismos contratos.
- **`schemas.mjs:20`** (1), **`cli.mjs:97`** (1): la codificación al leer un contrato y un `return null` que sin él devuelve `undefined`, igual de falso.
- **`jws.mjs:78`** (1): JOSE sin la lista `algorithms`. Equivalente: el contrato de la cabecera solo admite `ES256` y la clave se importa para `ES256`. Se conserva porque es la práctica que pide JOSE.
- **`disclosures.mjs:87`** (1): el resumen de una revelación siempre recibe texto de la biblioteca; el otro brazo cumple su tipo.
- **`disclosures.mjs:91`** (1): la biblioteca SD-JWT vuelve a verificar la firma del recibo. **Es equivalente y conviene saberlo**: `verifyDelivery` ya la ha verificado antes, con `E_RECEIPT_SIGNATURE`, y esta segunda vez no puede fallar. Se le da el verificador real porque la biblioteca pide uno y cualquier otro valor sería peor de leer.
- **`input.mjs:55`** (2): la consulta `lstat`. **No es equivalente en Windows**, donde no hay `O_NOFOLLOW` y es lo único que impide seguir un enlace; en macOS y Linux el indicador rechaza el enlace igual. La mata la prueba del enlace simbólico en el runner de Windows, si el sistema deja crear enlaces. No se ha ejecutado ahí en esta ronda.

## Lo que encontró la medida y no estaba en la lista

- **El separador final de la presentación no era equivalente**, como daba por hecho la auditoría (V10: «la biblioteca»). Sin esa comprobación y sin el contrato, lo que queda tras el último `~` con forma de JWS se acepta: la biblioteca lo toma por una clave de enlace y no la verifica. Con el contrato de `schemas/` no se llega; ahora lo prueba `test/defense.mjs`.
- **Mitad de la regla del par**: `verifyChain(inicial, null, ampliación)` no tenía caso; un mutante devolvía la inicial sola sin `E_USAGE`.
- **Una opción desconocida** que dejaba tres argumentos se habría leído como archivo sin que fallara nada.
- **La línea de órdenes** distinguía dependencias ausentes de cualquier otro fallo de carga sin prueba.
- **La página** solo tenía caso para la falta de WebCrypto; no para un archivo ilegible, uno mayor que el límite (que no debe leerse), un control ausente o un veredicto atrasado que robase el foco.

Ninguno era un defecto del producto: en todos el código real hacía lo correcto.

## Lo que queda sin medir

- Los siete catálogos de `web/texts/`, `page.html` y `style.css`: datos y marcado. Los cubren la paridad de claves, el marcado comparado entero de las vistas y la prueba de que cada clase que pinta la vista tiene regla.
- `scripts/verify-html/` (construcción de la página): fuera de `verify/`.
- Operadores que no están: quitar un `?.`, cambiar un valor por omisión de un parámetro, quitar un argumento de una llamada, alterar una expresión regular por dentro (las de las reglas del texto revelado se mutaron a mano: `\r` y `\0` por separado, `\p{White_Space}` por `\s`).
- De los 1753 muertos, 1752 se heredan de rondas anteriores de esta misma medida, hechas mientras el código cambiaba: se reconoce al mutante por el texto de su línea, su operador y su sustitución. El control de 120 al azar vuelve a medirlos sobre el código final; no es una pasada completa.
- Windows y Linux: no se ha ejecutado nada ahí. La página, en ningún navegador real en esta ronda.
- En un navegador que no pueda ejecutar el guion (sintaxis posterior a la suya, o sin `TextDecoder`), la página quedaba en blanco: el aviso de `noscript` solo sale sin JavaScript. Arreglado después (2026-12-27): la plantilla lleva un aviso escrito, en los siete idiomas y detrás del guion, que la hoja oculta con `html[data-ready]` o cuando se ve `noscript`; no cambia el guion y la política sigue calculándose al construir. Probado en jsdom y, a mano, en Chrome sin ventana con un guion que lanza y con otro de sintaxis inválida; no en un navegador antiguo de verdad ni, en un navegador real, con JavaScript desactivado.

## Dónde están los guiones

`planning/mutacion/verify14/` (local, fuera del repositorio): `mutar.mjs` (operadores), `medir.mjs` (copias, pruebas hasta el primer fallo, plazo, límite de 4 GiB por archivo, temporales propios y corte del grupo de procesos), `tipos.mjs` (pasada de tipos a los supervivientes), `informe.mjs` (resumen), `a-mano.sh` (un mutante escrito a mano) y los resultados (`final.jsonl`, `final-tipos.jsonl`, `control.jsonl`).

```sh
node planning/mutacion/verify14/medir.mjs --tree "$PWD" --work CARPETA_TEMPORAL --out final.jsonl --workers 4
node planning/mutacion/verify14/tipos.mjs --tree "$PWD" --work CARPETA_TEMPORAL --out final-tipos.jsonl final.jsonl
node planning/mutacion/verify14/informe.mjs final.jsonl --by-file --survivors
```

## Alternativas descartadas

- **Stryker u otra herramienta de mutación**: el proyecto no añade herramientas que no usa.
- **Contar como cubierto lo que mata `tsc`**: es un control real, pero no dice nada del comportamiento. Va en columna aparte.
- **Conservar cada comprobación duplicada y justificarla como defensa en profundidad**: es lo que había, y nada distinguía la que protege de la que duplica. Se conserva la que tiene una entrada que la separa del resto, aunque haga falta relajar el contrato para alcanzarla.
- **Añadir un punto de inyección para la biblioteca SD-JWT** y así probar las comprobaciones cruzadas con una biblioteca falsa: una costura de producción que solo usarían las pruebas.
