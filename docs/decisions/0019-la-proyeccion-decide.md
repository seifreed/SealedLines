# 0019 · La proyección decide

2026-12-23. La interfaz deja de repetir reglas del núcleo: cada una llega resuelta en la proyección. Cambia el contrato IPC de forma aditiva. La [decisión 0021](0021-hechos-del-nucleo-y-un-solo-despacho.md) la amplía a las cifras y los hechos que la interfaz aún afirmaba.

## Motivo

La interfaz repetía once reglas del núcleo, reunidas en `ui/src/lib/rules.ts` por la [decisión 0017](0017-pantallas-catalogo-y-formularios.md): cuándo hay otra página, cuándo se pausa un expediente, qué petición se cancela, qué límites tiene una frase. Dos copias de una regla pueden divergir, y ya divergían: la interfaz ofrecía «página siguiente» con cien filas aunque no hubiera más, y el núcleo devolvía una página vacía; dejaba pedir una posición con la petición cancelada y ofrecía reactivar con el cotejo en discrepancia, y el núcleo rechazaba las dos. Además reconocía un aviso por contener la palabra «invisibles» y un fallo por su código.

El núcleo tiene la última palabra en permisos, selección y revisión. La presentación no decide: pinta.

## Decisión

1. **Cada regla llega decidida en `View`.** Los campos son nuevos; ninguno de los anteriores cambia de nombre ni de significado, y no se envía contenido que antes no se enviara (ni texto privado ni identificadores nuevos).

   | Regla que repetía la interfaz | Campo | Dónde se calcula |
   | --- | --- | --- |
   | Página de 100 filas | `has_next` en `cases` e `import` | `handlers/vault.rs` consulta la página siguiente con la misma `list_cases` que la servirá; `handlers/import.rs` toma un registro más del mismo filtro y no lo proyecta |
   | Aviso que contiene «invisibles» | `rows[].invisible` | `view/import.rs`, del aviso `Warning::Invisible` del registro |
   | «discrepancia» pausa peticiones, ampliaciones y lectura | `case.can_exchange` | `ViewerCase::can_exchange` |
   | «pendiente» se cancela, «cancelada» se reactiva | `case.cancellable`, `case.reactivable` (posiciones) | `ViewerCase::check_cancel`, `check_reactivate` |
   | Elegibilidad de «pedir el anterior» | `case.previous[]`: `position`, `status` (`eligible`, `start`, `visible`) y `request`; `case.requestable` para los huecos | `ViewerCase::check_position`, `check_request` |
   | Límites 15, 512 y 64 | `limits`: `phrase_min_chars`, `phrase_max_bytes`, `label_max_chars` | `Limits::CORE`, de `sealedlines_app::phrase` y `sealedlines_protocol::LABEL_LIMIT` |
   | Telegram no cita líneas | `rows[].lines`: `[primera, última]` o nulo | `Profile::cites_lines` |
   | La operación `initial` es la entrega inicial | `case.operation_kinds`: `initial`, `request` o `grant` por nombre de operación | `sealedlines_app::retry::operation_kind` |
   | Borrador válido | Ninguno: la interfaz ya no valida antes de enviar | `SourceCase::new` y la vista previa, como siempre |
   | Seis códigos `IMP_*` muestran la ayuda | `help`: `{"topic":"import","reason":…}` o nulo | `failure.rs`, por variante de `ImportError` |
   | Posiciones `[3]` y `[2]` del ejemplo | `authorized` y `proposed` en `demo` | `Demo::authorized`, `Demo::proposed` |

2. **Proyección y decisión comparten función.** El dominio tiene una comprobación por acción del lector, sin efectos, y cada acción empieza por la suya: `make_request` por `check_request`, `cancel_request` por `check_cancel`, `reactivate_request` por `check_reactivate`. `can_exchange` es la condición que antes se repetía en cuatro sitios. La proyección llama a esas mismas funciones. `operation_kind` es la regla con la que `check_reserved` ya distinguía la entrega inicial de una ampliación. No hay una segunda copia en Rust que pueda divergir de la primera.

3. **Los conjuntos cerrados son enums.** `comparison`, el estado de una petición, `purpose`, `kind` de los códigos, `profile` y `date_order` eran cadenas en las proyecciones. Ahora son enums de `crates/desktop/src/view/` con la misma serialización (`pendiente`, `cotejado`, `discrepancia`…). `ViewerCase::request_states` devuelve `RequestState` en vez de texto en castellano: la palabra la pone la presentación. `error_code` sigue siendo texto: el conjunto de códigos es abierto y es para el diagnóstico.

4. **Las listas de pares no se tocan.** `requests` y `operations` son pares `[posición, estado]` y `[operación, escrita]`. Añadirles un tercer elemento cambiaría su forma, así que los permisos van en campos hermanos, con el mismo estilo que `authorized` y `new_positions`: listas de posiciones y un mapa por nombre de operación.

5. **`limits` va en la envoltura, no en cada pantalla.** El diálogo de la frase de coacción aplica el mínimo de la frase y se abre sobre cualquier pantalla del almacén. La política de frases pasa de `sealedlines-store` a `sealedlines_app::phrase`: la presentación no depende del adaptador, y el adaptador la valida con la misma función.

6. **`help` lleva el motivo.** Con un simple `"import"` la interfaz tendría que elegir el texto por `error_code`, es decir, seguir conociendo los códigos. El motivo (`input`, `encoding`, `header`, `json`, `size`, `count`) es un conjunto cerrado que el compilador comprueba en los dos lados: el `match` de `ImportError` es exhaustivo y el catálogo de textos está indexado por `ImportReason`.

7. **Un borrador rechazado dice qué revisar.** Sin validación previa, el rechazo del dominio llega a la persona. `preview_initial` traduce `PROTO_PROFILE` a «Revisa la etiqueta del destinatario y elige al menos un mensaje» (`UI_INPUT`).

8. **No vuelven.** `no-restricted-syntax` rechaza en `ui/src`, fuera de las pruebas: los estados del núcleo escritos como valor, las búsquedas de texto con un literal (`includes("…")`), los literales con forma de código de fallo, la lectura de `error_code`, `minLength` y `maxLength` con un número, y comparar una longitud con un número mayor que uno. `ui/src/ipc/decided.test.ts` busca las mismas formas en las fuentes sin depender de ESLint y comprueba que no existe un módulo de reglas.

## Alternativas

- **Ampliar los pares** (`[3,"pendiente",true,false]`): descartado. Booleanos posicionales ilegibles y cambia la forma de un campo existente.
- **Sustituir los pares por objetos** (`requests[].can_cancel`): descartado. Cambia el tipo de un campo existente; el contrato dejaría de ser aditivo.
- **`help: "import"` sin motivo**: descartado por lo dicho en el punto 6.
- **`can_commit` para el borrador**: descartado. La etiqueta y la selección viven en el formulario de la interfaz; para que el núcleo las juzgara antes de enviarlas habría que consultarle en cada pulsación o mover el formulario al núcleo.
- **Límites en cada pantalla**: descartado por lo dicho en el punto 5.
- **Que el soporte de pruebas de la interfaz deduzca los permisos** de las líneas y las peticiones: descartado. Sería la misma copia de las reglas, ahora en `ui/src/test/`. Cada prueba indica los permisos que su caso necesita.
- **Generar `types.ts` desde Rust**: no se añade una herramienta. La prueba de contrato ya compara cada proyección con la dorada, campo a campo, y ahora también cada conjunto cerrado.

## Consecuencias

- El núcleo es más estricto donde la interfaz ya lo era: `cancel_request` exige una petición pendiente y `reactivate_request` una cancelada (antes cancelaba cualquiera y reactivaba una activa sin efecto). Las demás devuelven `PROTO_REQUEST_MISMATCH`.
- `choose_exchange` y `scan_start` se rechazan con `PROTO_COMPARE_MISMATCH` si el expediente abierto del lector tiene el cotejo en discrepancia. Antes solo lo impedía el botón deshabilitado. Desde la lista de expedientes siguen abiertos: una entrega de otro recibo no depende de ese cotejo.
- La interfaz es más exacta donde adivinaba: una página llena sin otra detrás no ofrece avanzar; un hueco con la petición cancelada no se puede pedir; con discrepancia no se ofrece reactivar.
- «Ver como destinatario» está siempre activo. Sin etiqueta o sin selección responde el núcleo con el mensaje del punto 7.
- `list` hace una segunda consulta de identificadores para saber si hay otra página.
- Las claves de `importHelp.reasons` del catálogo pasan de códigos (`IMP_HEADER`) a motivos (`header`). Los textos no cambian.
- La dorada usa un cotejo real y la prueba de contrato deja de parchearla. La prueba se reparte en `contract.test.ts` (proyecciones y conjuntos cerrados) y `contract.actions.test.ts`.
- `view.rs` se reparte en `view/` (`case`, `import`, `line`, `preview`) para seguir por debajo de 400 líneas.

## Verificación

- `crates/desktop/tests/ipc_golden.rs`: cada campo nuevo con su comentario, las dos formas de `rows[].lines` y todos los valores de cada conjunto cerrado.
- `crates/protocol/src/source/tests.rs`, `projection_request_checks_are_the_decision_in_every_state`: en cada estado (sin peticiones, pendiente, cancelada, satisfecha, discrepancia) y en cada posición, dentro y fuera del tramo, la comprobación y la acción dan el mismo resultado.
- `crates/desktop/src/tests/projection.rs`, sobre SQLCipher y disco reales: lee el permiso de la proyección y ejecuta después la acción. Si la proyección dice que se puede, se acepta; si dice que no, se rechaza. Cubre pedir, cancelar, reactivar, pedir el anterior, abrir un intercambio y leer códigos; `has_next` con 100 y 101 filas en expedientes e importación; los límites justos y los que se pasan por uno; la ayuda de los seis fallos de lectura y de ningún otro; las líneas y los caracteres invisibles; la clase de cada salida contra lo que dicen sus códigos; y las marcas del ejemplo en cada paso.
- `ui/src/ipc/contract.test.ts`: cada proyección de la dorada es un `View` válido y cada unión literal de `types.ts` tiene exactamente los valores de la dorada.
- `ui/src/ipc/decided.test.ts` y `npm run lint`: punto 8.
- `sh scripts/check.sh`.
