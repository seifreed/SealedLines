# 0021 · Los hechos del núcleo también llegan decididos, y un solo despacho

2026-12-23. Segunda auditoría de la interfaz y restos de la del núcleo. Amplía la [decisión 0019](0019-la-proyeccion-decide.md): además de reglas, la interfaz repetía cifras y hechos del núcleo. Cambia el contrato IPC de forma aditiva y los tipos Rust de `Action`, no su JSON. Los cambios observables están al final.

## Motivo

La decisión 0019 retiró de la interfaz once reglas. Quedaban cinco formas de lo mismo:

- dos límites del importador escritos en el catálogo («10 MB», «50 000 mensajes»);
- una segunda definición de «carácter invisible», con su lista de rangos;
- un hecho de privacidad afirmado por la interfaz: siempre cero fechas y cero nombres de cabecera compartidos;
- el cálculo de lo que ve quien recibe, enmascarando líneas por su cuenta;
- la regla del tramo en HTML (`min="1"`, `min={start}`) y en los valores iniciales del formulario.

Y, mirando con el mismo criterio: las posiciones del ejemplo ficticio escritas en sus textos y en dos mensajes del controlador, el número de cada etapa del ejemplo, y el tamaño de imagen del lector de códigos, elegido por la interfaz sin conocer el máximo que admite el núcleo.

La prueba de contrato comparaba cinco conjuntos cerrados leyendo fuentes Rust como texto, con expresiones regulares sobre `enum` y `rename_all`.

En el núcleo, el despacho de acciones asignaba cada acción a una familia y la convertía con seis `TryFrom` que terminaban en un `_ => Err(Unrouted)` inalcanzable: una rama muerta por familia, vigilada por una prueba en lugar de por el compilador.

## Decisión

### La proyección

1. **Cada cifra y cada hecho llega en `View`.** Todos los campos son nuevos; ninguno anterior cambia. No se envía contenido que antes no se enviara: ni texto sin revelar ni identificadores.

   | Lo que afirmaba la interfaz | Campo | Dónde se calcula |
   | --- | --- | --- |
   | «10 MB» y «50 000 mensajes» | `limits.import_max_bytes`, `limits.import_max_records` | `INPUT_LIMIT` y `RECORD_LIMIT`, las constantes que aplica el importador |
   | Imagen de 800 píxeles de lado | `limits.scan_max_pixels` | `codes::MAX_PIXELS`, el máximo que comprueba el lector |
   | Rangos de caracteres invisibles | `rows[].marked`: trozos `{"text":…}` y `{"code":"U+200B"}`, o nulo | `transcript::fragments`, con el mismo `is_invisible` del que sale el aviso |
   | Cero fechas y cero nombres compartidos | `exposure.dates_shared`, `exposure.names_shared` | Posiciones a la vista por `FrozenLine::HEADER_DATES` y `HEADER_NAMES` |
   | Lo que ve quien recibe | `case.recipient` | `reveal` sobre el tramo y `SourceCase::authorized`, la función que ya pintaba el acumulado de una vista de consentimiento |
   | `min="1"`, `max={total}`, inicio en 1 | `import.bounds`: `first` y `last` | `ImportSession::range_bounds`, que usa la revisión del tramo |
   | «03», «02» y «01» del ejemplo | `demo.script`: `delivered`, `requested`, `withheld` | `Demo::script`, con las constantes que el ejemplo entrega y pide |
   | Etapas 0, 1 y 2 | `demo.phase`: `delivered`, `requested`, `granted` | `Stage`, la misma de la que sale `stage` |

2. **`marked` es el texto ya partido, no una segunda copia.** Solo lo llevan los registros con el aviso; en los demás es nulo. La interfaz no busca caracteres: pinta cada trozo y escribe el código como diga el catálogo (`[U+200B]`). `invisible` se conserva porque el contrato es aditivo.

3. **`dates_shared` y `names_shared` son un hecho del formato, dicho donde es verdad.** Un mensaje fijado (`FrozenLine`) solo tiene alias y texto: al aceptar un tramo se pierden la cabecera y el nombre. Las dos constantes están junto a ese tipo y una prueba decodifica una entrega real, capa a capa, y comprueba que no lleva ni la fecha ni el nombre de la conversación de origen. Si un formato futuro conservara algo de la cabecera, cambiaría la constante y con ella el informe.

4. *(La [decisión 0026](0026-mensajes-por-clave.md) ajusta `bounds`: son el primer y el último registro que pueden entrar en un tramo, o nulo.)* **`min` y `max` salen de `bounds`; `min={start}` desaparece.** Que el último registro no puede ser anterior al primero lo decide el núcleo al revisar el tramo, y lo dice con su mensaje. El formulario guarda nulo hasta que la persona escribe, y mientras tanto enseña `bounds.first`.

5. **El ejemplo se guía por `phase`.** `stage` sigue en el contrato; la interfaz ya no lo lee. Los dos mensajes del controlador que nombraban «02» lo toman del guion.

6. **El catálogo no escribe cifras.** Recibe los límites y las posiciones como argumento. `i18n/number.ts` da el formato: millares con el separador que pida el catálogo (`Intl.NumberFormat.formatToParts`) y megabytes. También las del tamaño del texto, que son de la interfaz, para que la regla no tenga excepciones.

7. **La dorada enumera lo que faltaba.** Modos, alcance del pánico, clases de fallo que notifica la interfaz, avisos que emite el adaptador y etapas del ejemplo, por número y por nombre. `UiErrorKind` y los nombres de los avisos (`UiEvent`) pasan de `src-tauri` a `sealedlines_desktop::bridge`: son contrato IPC y la dorada es una prueba de ese crate. Cada conjunto nuevo lleva un `match` sin comodín, así que un valor nuevo no compila hasta enumerarlo. `contract.test.ts` los compara con la dorada y `contract.sources.test.ts` desaparece.

8. **No vuelven.** `lint/decided.js` añade a `no-restricted-syntax`: los rangos de caracteres invisibles, escritos como escape o tal cual; un objeto con `kind: "private"` o `"revealed"` (una línea fabricada); `min`, `max` y `step` con un número; la lectura de `stage`; cualquier cifra de dos o más dígitos en el catálogo; y una constante numérica de módulo en una pantalla o un componente, salvo en los tres archivos cuyas cifras son ritmos de la propia interfaz. `ui/src/ipc/decided.test.ts` busca las mismas formas en las fuentes sin depender de ESLint.

### El despacho

9. **La carga de cada acción es un tipo y el despacho es un `match`.** `Action` sigue siendo un `enum` plano con etiqueta `type`. Una acción con datos los lleva en un tipo de `action::payload` que se llama como ella (`Action::Decide(payload::Decide)`); una sin datos sigue siendo `Status {}`. El controlador las atiende en un único `match` de treinta y ocho ramas de una línea, sin comodín: cada acción aparece una vez y una nueva no compila hasta tener su método. Desaparecen `routing.rs`, las seis familias, `Action::family`, `Unrouted` y la prueba que vigilaba la rama muerta.

10. **El JSON no cambia.** Lo sigue derivando serde con etiquetado interno: una variante que envuelve un `struct` se escribe igual que una variante con campos. `deny_unknown_fields` está en el `enum`, para las variantes sin datos, y en cada carga. La dorada no ha cambiado ninguna de sus treinta y ocho cadenas; añade que cada acción rechaza un campo de más y que el rechazo nombra lo que falla (`unknown variant`, `unknown field`, `missing field`, `invalid type`).

11. **La carga traduce lo que la interfaz envía como booleano.** `Decide::decision`, `Commit::medium`, `SetDateOrder::order`, `AcceptRange::confirmations`, `DemoCheck::forgery`. Las frases se leen directamente como `Zeroizing<String>`.

### Restos del núcleo

12. **La política de frases la aplica el caso de uso.** `sealedlines_app::phrase::Phrase` solo existe si la frase cumple la política. La puerta de los almacenes recibe `Phrase`: `create(mode, phrase)`, `unlock(mode, phrase)`, `set_duress(mode, &current, &phrase)`. `open_or_create` construye la frase y comprueba que se repitió; el almacén ya no valida ni compara. Un adaptador no puede recibir una frase vacía, que SQLCipher aceptaría como «sin cifrar».

13. **Pruebas del controlador.** Un accesorio único, `Desk`, reúne controlador, diálogos y archivos; las pruebas dejan de pasar `c` y `d`. Las etapas del intercambio parten del estado que deja la anterior, preparado con los casos de uso sobre los almacenes (`tests/stage.rs`), sin volver a recorrer el controlador. El recorrido completo que vigila el registro se graba una vez y tres pruebas comprueban tres propiedades de la misma grabación. De 55 pruebas, 15 siguen sobre SQLCipher: coacción y pánico (6), ese recorrido (3), las que comprueban que nada se escribe en disco (2), el intercambio completo (1), la paginación del almacén (1) y dos que miran el registro del almacén o dañan su estado guardado.

14. **Las pruebas Rust se ejecutan una vez.** `scripts/functional.sh` guarda la salida de `cargo test` y se la pasa a `scripts/architecture.sh` en `ARCHITECTURE_TEST_LOG`. La medida la juzga igual que una ejecución propia: falla si el archivo no existe, si cargo lo cerró con un error o si no hay un resultado por cada binario de pruebas.

15. **Un gesto de prueba espera el estado.** `ImportScreen.test.tsx` (F01) fallaba con la máquina cargada. El teclado ficticio da un gesto por terminado con un `setTimeout(0)` y React pinta con `setImmediate`; cuál llega antes depende de la carga. Si ganaba el gesto, el siguiente encontraba los controles deshabilitados por la acción anterior y se perdía. Ahora cada gesto espera a que el documento deje de anunciarse ocupado (`aria-busy`), con un `MutationObserver` y sin reloj. Se reprodujo retrasando el planificador de React: fallaban F01 y una prueba de foco; con la espera pasan las dos.

## Alternativas

- **`Action` como `enum` de familias con `#[serde(untagged)]`**: descartado. No repite ninguna variante, pero un JSON inválido da siempre «data did not match any variant of untagged enum Action»: no distingue una etiqueta desconocida de un campo de más o de un tipo equivocado.
- **Deserialización manual por etiqueta a familias**: descartado. Conserva los mensajes, pero necesita la tabla etiqueta → familia, es decir, las treinta y ocho etiquetas escritas otra vez, y un valor JSON intermedio en un crate que hoy no depende de `serde_json`.
- **Un único `match` sobre las variantes con campos**: descartado en la decisión 0020 y sigue descartado: pasa de sesenta líneas.
- **Enviar `marked` en todos los registros**: descartado. Duplicaría el texto de cada página.
- **Enviar el texto con los códigos ya escritos** (`"Con[U+200B]marca"`): descartado. Los corchetes son presentación y el texto original podría contener esa misma cadena.
- **Quitar `min` y `max` sin más**: descartado. El campo numérico perdería sus topes y la persona no sabría el intervalo hasta fallar.
- **Que la interfaz calcule megabytes y millares por su cuenta en cada pantalla**: descartado. El formato es del catálogo.
- **Validar la frase en el almacén además de en el caso de uso**: descartado. Con `Phrase` la segunda comprobación no puede fallar.

## Cambios observables

- **Tramo con el último registro anterior al primero.** Antes lo impedía el navegador con su aviso. Ahora responde el núcleo: `IMP_RANGE`, «Elige un tramo continuo de 1 a 256 mensajes dentro del archivo».
- **Campos del tramo.** `min` del último registro es el primero admitido, no el primer registro escrito.
- **Registro.** `vault.create_rejected` y `vault.open_rejected` por una frase que no cumple la política pasan del componente `vault` al componente `app`, con los mismos campos.
- **Mensajes del ejemplo.** Mismos textos; «02» sale del guion.
- Ningún otro texto visible cambia.

## Verificación

- `crates/desktop/tests/ipc_golden.rs`: cada campo nuevo con su comentario, los conjuntos cerrados nuevos y los rechazos de `Action`.
- `crates/protocol/src/transcript/tests.rs`: `invisible_warning_and_marked_fragments_share_one_definition` recorre los extremos de cada rango y sus vecinos; `range_bounds_are_the_ones_review_accepts`.
- `crates/desktop/src/tests/projection.rs`: lee cada campo de la proyección y ejecuta después la acción. Los límites del importador y del lector, justos y pasados por uno; `marked` contra el texto del registro; `bounds` contra la revisión; `recipient` contra lo que el lector tiene tras verificar las entregas; `dates_shared` y `names_shared` contra los bytes de una entrega real; el guion del ejemplo contra lo que entrega, pide y deja privado.
- `crates/app/src/tests/session.rs`: la política de frases al abrir, al crear y en la frase de coacción.
- `ui/src/ipc/contract.test.ts`, `ui/src/ipc/decided.test.ts` y `npm run lint`.
- `ui/src/test/harness.test.tsx`: un gesto no termina hasta que la pantalla vuelve a admitir gestos.
- `sh scripts/check.sh`.
