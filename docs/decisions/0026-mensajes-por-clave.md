# 0026 · El núcleo dice por clave; la interfaz redacta

2026-12-23. Cierra la alternativa que la [decisión 0024](0024-interfaz-en-siete-idiomas.md) dejó pendiente («que el núcleo envíe claves en lugar de frases») y los hallazgos 1 a 9 de la tercera auditoría de la interfaz. Cambia el contrato IPC de salida; no cambia ningún formato de intercambio, esquema ni ejemplo. Los cambios observables están al final.

## Motivo

Hasta ahora el núcleo redactaba en castellano cada aviso y cada fallo, y la interfaz los traducía reconociendo la frase. De ahí salían cuatro defectos:

- **La traducción dependía de la redacción.** Una coma cambiada en Rust dejaba un texto sin traducir. Lo vigilaba una prueba que leía las fuentes Rust con expresiones regulares, con una lista de archivos mantenida a mano.
- **Los avisos propios de la interfaz se guardaban ya traducidos**, así que no cambiaban de idioma con el resto, y los callbacks del controlador dependían del catálogo: cambiar de idioma relanzaba el sondeo y daba de baja y de alta las suscripciones a los avisos del núcleo, con una ventana en la que un aviso de bloqueo se podía perder.
- **Un dato de la persona se podía alterar.** El nombre generado «Recibo abc…» y la etiqueta escrita por la persona viajaban en el mismo campo: una etiqueta «Recibo de marzo…» se pintaba «Receipt de marzo…».
- **Las cifras se repetían.** «10 MiB», «50 000» o «26» estaban escritas dentro de las frases, además de en las constantes que el núcleo aplica.

## Decisión

1. **El núcleo no redacta nada para la persona.** Todo lo que dice cruza la frontera como una clave estable y, si los tiene, sus datos tipados. Son cuatro conjuntos cerrados, en `crates/desktop/src/view/text.rs` y `bridge.rs`:

   | Tipo | Qué es | Forma en el JSON |
   | --- | --- | --- |
   | `Notice` | Aviso de estado tras una acción (`View.notice`) | `{"key":"vault_open"}`, `{"key":"grant_verified","args":{"position":7}}` |
   | `Refusal` | Motivo por el que una acción no se hizo (`View.error`) | `{"key":"no_mode"}`, `{"key":"import_count","args":{"max_records":50000}}` |
   | `ImportWarning` | Advertencia del importador (`rows[].warnings`, `range.warnings`) | `"edited"` |
   | `Rejection` | Rechazo del adaptador, sin llegar al controlador (el `Err` del comando) | `{"key":"monitor_unavailable"}` |

   Los datos son siempre números que el núcleo toma de sus constantes (`PHRASE_MIN_CHARS`, `INPUT_LIMIT`, `RECORD_LIMIT`, `LINE_LIMIT`, `PARTICIPANT_LIMIT`) o de la operación (una posición del recibo). Ninguna clave lleva texto.

2. **La interfaz redacta al pintar.** `ui/src/screens/coreText.ts` es el único sitio donde una clave se convierte en texto, con el catálogo del idioma activo en ese momento. Nada se guarda redactado: lo que dice el núcleo vive en la proyección como clave y lo que dice la interfaz por su cuenta, en `state/localNotes.ts`, como qué pasó (`{kind:"gesture",gesture:"zoom"}`, `{kind:"exchange",rejection}` o el bloqueo). Por eso un aviso ya mostrado cambia de idioma con el resto, y `useController` no depende del catálogo: cambiar de idioma no recrea ningún callback, no relanza el sondeo y no toca las suscripciones.

3. **La exhaustividad la da el tipo, no una prueba que lee fuentes.**
   - Rust ↔ TypeScript: `crates/desktop/tests/ipc_golden_text.rs` enumera cada clave con su JSON y un `match` sin comodín; `ui/src/test/coreMessages.ts` declara las mismas listas con un tipo que no compila si falta una clave de `ipc/text.ts`, y `contract.text.test.ts` comprueba que son, letra a letra, las de la dorada.
   - Clave ↔ catálogo: `REFERENCE`, en `coreText.ts`, no compila si a `es` le falta el texto de una clave, le sobra el de una que ya no existe, o un texto no tiene exactamente los huecos `{nombre}` de los datos de su clave. Los otros seis idiomas tienen las mismas entradas por su tipo (`Catalog`) y los mismos huecos por la prueba de paridad, que además exige que no copien el castellano sin justificarlo.
   - Dato ↔ forma: cada nombre de dato tiene declarado cómo se escribe (una posición, con dos cifras; una cantidad, con los millares del idioma). Un dato nuevo sin forma no compila.

4. **Lo que escribe la persona viaja aparte de lo que se genera.** `cases[].label` es la etiqueta que puso la persona o nulo, y `short_id` el principio del recibo. El nombre de un expediente sin etiqueta lo compone la interfaz con su catálogo. Una etiqueta nunca pasa por el catálogo ni se compara con nada.

5. **La interfaz conoce claves de mensaje, no códigos de diagnóstico.** La decisión 0019 prohíbe que la interfaz decida por `error_code`, y sigue en pie: una clave de `Refusal` no es un código. Se parece a `help.reason`, que ya era un conjunto cerrado con el que la interfaz elige un texto. La diferencia con un código es de uso y queda fijada así:
   - `error_code` conserva su significado y su sitio: el span `operation` del registro y el campo de la proyección. En `ui/src/ipc/types.ts` su tipo es `Unread`, igual que el de `demo.stage`: la interfaz lo recibe pero compararlo, pintarlo o decidir con él no compila. Varios motivos comparten un código (`UI_STATE`) y un motivo puede salir con dos (`review_selection` con `UI_TICKET` y `PROTO_STALE_PREVIEW`): son dos ejes distintos.
   - La clave de un mensaje solo elige su texto. Lo que se enseña o se puede hacer sigue llegando en campos de la proyección (`help`, `can_exchange`, `bounds`…). Leer `.key` fuera de `coreText.ts` y de `ipc/dispatch.ts`, que reconoce los rechazos del adaptador, lo señala ESLint.
   - Las claves no se escriben en el registro. El registro sigue llevando `error_code` y frases fijas, nunca un texto para la persona.

6. **Catálogos de solo datos.** Un catálogo es textos con huecos y formas plurales de la frase entera; no tiene funciones ni importa código (lo impide su tipo y lo señala ESLint). Rellenar, elegir la forma de una cantidad, enumerar y escribir cifras lo hace `i18n/format.ts` para los siete idiomas. `Messages` recuerda en su tipo los huecos de cada texto: rellenarlo sin un dato no compila. El porcentaje privado del informe de exposición llega como número (`private_hundredths`) y lo escribe el idioma con su signo decimal.

7. **Reglas de sintaxis, donde no llega un tipo, y dichas como lo que son.** `lint/decided.js` pierde las reglas que un tipo sustituye (`error_code`, `stage`, los literales con forma de código, la búsqueda de texto en un mensaje) y las que quedan se presentan como una red contra descuidos, no como garantía. La exención por archivo desaparece: las cifras propias de la interfaz están juntas en `ui/src/lib/figures.ts`.

8. **`Display` de los errores del dominio se conserva.** `sealedlines_protocol::Error`, `ImportError`, `CodeError`, `VaultError` y `DuressError` siguen implementando `std::error::Error` con su frase: la usan `crates/mobile` y las herramientas de línea de órdenes. El escritorio ya no la envía: `failure.rs` traduce cada variante a su `Refusal` con un `match` sin comodín.

## Alternativas

- **Indexar el catálogo por `error_code`.** Descartado en la 0024 y por lo mismo aquí: un código cubre varias frases.
- **Generar `ipc/text.ts` desde Rust.** Añade una herramienta y un paso de compilación para un archivo que la dorada ya ata por los dos lados; se descarta mientras baste la prueba.
- **Tipo opaco también para las claves de mensaje**, con una única función de lectura en `ipc/`. Obliga a que el redactor viva fuera de `screens/` y llegue por props a cada pantalla; el beneficio sobre la regla de ESLint no compensa hoy la fontanería. Queda anotado.
- **Dejar de enviar `error_code` y `stage`.** Cambiaría un contrato que las decisiones 0019 y 0021 mantienen a propósito; el tipo `Unread` consigue lo mismo en la interfaz sin tocarlo.
- **Quitar `Display` del dominio.** Rompería `crates/mobile`, que es de otro trabajo en curso.

## Cambios observables

- `View`: `message: string` pasa a `notice: Notice | null`; `error: string | null` pasa a `error: Refusal | null`. `error_code`, `help` y `limits` no cambian.
- `cases[].label` puede ser nulo y hay `cases[].short_id`. `rows[].warnings` y `range.warnings` son claves. `exposure.private_percent` (texto) pasa a `exposure.private_hundredths` (número).
- El comando `dispatch` rechaza con `{"key":…}` en lugar de con una frase.
- **Aviso de bloqueo.** «Almacén bloqueado. Los borradores se han descartado» solo aparece si había un almacén abierto: ya no sale al elegir modo en el primer arranque ni al salir del ejemplo. El aviso propio de la interfaz ante un bloqueo del sistema sigue el mismo criterio.
- **Extremos del tramo.** `import.bounds` es el primer y el último registro que pueden entrar en un tramo (`ImportSession::range_bounds` salta las barreras de los extremos), o nulo si ninguno puede. El formulario ya no empieza en 1–1 cuando el registro 1 es una barrera; sin ningún registro apto queda vacío y no se puede enviar. Sustituye la fila de `import.bounds` de la decisión 0021. La revisión de un tramo sigue rechazando con `IMP_BARRIER` el que cruza una barrera y con `IMP_RANGE` el que se sale del archivo.
- **Vista previa de la fuente.** `preview.lines` y `preview.cumulative` llevan las mismas posiciones: todas las del recibo, como las tendrá quien recibe (`SourceCase::receipt_with`). `exposure` sigue contando solo los mensajes del tramo. Sustituye la fila de `preview.cumulative` de la decisión 0025.
- **Diálogo de guardar.** Abre en la carpeta de documentos del sistema y no en la última usada, que solía ser la del archivo importado. Sin carpeta de documentos, decide el sistema.
- El progreso del lector de códigos tiene `role="status"`.

## Pruebas

- `crates/desktop/tests/ipc_golden_text.rs` y `ipc_golden.rs`; `ui/src/ipc/contract.text.test.ts` y `contract.test.ts`.
- `crates/desktop/src/tests/messages.rs`: el aviso de bloqueo, la etiqueta intacta, los extremos del tramo y las columnas de la vista previa. `crates/protocol/src/transcript/tests.rs`: `range_bounds_skip_leading_and_trailing_barriers`. `src-tauri/src/ipc/tests.rs`: la carpeta del diálogo de guardar.
- `ui/src/screens/coreText.test.ts`: cada clave, en los siete idiomas, con todos sus datos y sin huecos.
- `ui/src/components/LanguageSelect.test.tsx`: cambiar de idioma no suscribe ni llama al núcleo; lo ya mostrado, del núcleo o propio, cambia de idioma; una etiqueta de la persona no se traduce.
- `ui/src/ipc/decided.test.ts`: `error_code` y `stage` no tienen tipo que leer.

Sin comprobar: el diálogo de guardar en una ventana real de macOS, Windows y Linux (la prueba cubre la carpeta que se le pasa a `rfd`, no lo que hace cada sistema con ella), y la lectura de los seis idiomas traducidos por hablantes.
