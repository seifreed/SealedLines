# 0029 · Los casos de uso salen del controlador y el contrato pierde lo que no dice nada

2026-12-23. Tercera auditoría del núcleo Rust, hallazgos de `crates/desktop` (6, 7, 8, 10, 12, 13, 16, 22 y 25) y el cabo del 1. Continúa la [decisión 0027](0027-reglas-en-la-aplicacion-y-puertos-de-primitivas.md). Cambia el contrato IPC de salida quitando campos; no cambia formatos de archivo, esquemas ni ejemplos. Los cambios observables están al final.

## Motivo

Tras la 0027 quedaban reglas y casos de uso en la presentación:

- El controlador llevaba la máquina de estados del trabajo previo a emitir (conversación, tramo, borrador), con sus invalidaciones, la búsqueda y la paginación.
- La lectura por cámara estaba escrita dos veces, en el escritorio y en el verificador móvil, y cada una trataba distinto un código rechazado.
- La vista del expediente decidía cuál es «el anterior» de una línea y convertía cualquier error en «es la primera».
- La regla de qué archivo abre cada modo estaba en tres sitios, y el controlador tenía un modo por omisión que no podía ocurrir.
- El dominio serializaba la matriz de un código tal como cruza a la interfaz.
- El contrato llevaba dos cifras que eran siempre cero y cuatro campos sin consumidor.

## Decisión

1. **`app::drafting`.** `Drafting` guarda la conversación importada, el tramo en revisión y el borrador, y es quien sabe qué invalida a qué: cambiar la conversación descarta el tramo revisado, revisar otro tramo descarta el borrador, aceptar suelta la conversación con sus nombres. También pagina y busca. El controlador pide y pinta. Los pasos que faltan son errores de la aplicación (`NoImport`, `NoRange`, `NoDraft`, `PageOutOfRange`), con el mismo motivo y código que tenían.
2. **Una sola lectura por cámara.** `Assembler::read_image` devuelve `Reading`: nada, avance, envío completo o código rechazado con el avance que queda. La regla es del dominio y la comparten el escritorio y `crates/mobile`: el envío completo gana a todo, y un código rechazado se dice aunque otra trama de la misma imagen sirviera. Decodificar el base64 de la imagen sigue en el escritorio, que es quien lo recibe así.
3. **Lo que el lector puede hacer lo decide el dominio.** `ViewerCase::permissions()` entrega lo pedible, lo cancelable, lo reactivable y, de cada línea visible, su anterior: no hay anterior solo en la primera posición del recibo; en las demás está a la vista o se puede pedir. La vista copia.
4. **`app::import::open_exchange`.** Es la única regla de modo y tipo: la fuente abre peticiones y el lector, entregas y ampliaciones. Devuelve qué se abrió (`OpenedExchange`) o `ExchangeKind`, y deja el aviso `exchange.kind_rejected`. `Incoming::belongs_to` desaparece y `preview_request` deja de ser público.
5. **El dominio entrega módulos; la proyección decide el cable.** `codes::Matrix` es `size` y un booleano por módulo. `CodeMatrix`, en `crates/desktop/src/view/codes.rs`, los empaqueta en bits y base64. El JSON no cambia.
6. **Fuera lo que no dice nada.**
   - `exposure.dates_shared` y `exposure.names_shared` eran `shared * 0`. La decisión 0021 los puso para que la interfaz no afirmara el hecho por su cuenta; pero una cifra que no puede ser otra no informa. El hecho es del formato (un mensaje fijado solo lleva alias y texto), lo comprueba `projection_deliveries_carry_nothing_from_the_original_headers` sobre los archivos que escribe la aplicación, y el informe de exposición lo dice con una frase de su catálogo. Sustituye esa fila de la decisión 0021.
   - `demo.stage` repetía `demo.phase`. La decisión 0026 lo conservó ilegible (`Unread`) para no tocar el contrato; aquí se quita, y con él el tipo que lo escondía. `error_code` sigue como estaba.
   - `rows[].first_line` y `rows[].last_line` repetían `rows[].lines`; `rows[].invisible` equivalía a `rows[].marked != null`.
7. **Un evento por exportación.** El controlador deja de repetir lo que la aplicación ya anota. Solo consta lo que nadie más ve: `delivery.export_cancelled`, cuando la persona cierra el diálogo sin elegir. `delivery.export_result` desaparece.
8. **Sin duplicados.** `DeliveryKind` es la del dominio; el nombre de un modo en el registro sale de `Mode::name`.
9. **Pruebas.** Las tres pruebas del emisor que agrupaban requisitos son trece, de una conducta. Los archivos de prueba de más de 600 líneas se parten por tema; el original conserva lo compartido.

## Alternativas

- **Dejar la lectura por cámara en `app`.** El verificador móvil solo depende del dominio (decisión 0023): en `app` no la podría compartir.
- **Que `Drafting` invalide también la vista de consentimiento.** El tique es del controlador (ata una decisión a lo que hubo en pantalla); la aplicación no lo conoce. El controlador lo descarta en los mismos puntos.
- **Conservar `dates_shared` y `names_shared` con una cuenta de verdad.** No hay nada que contar: el tipo `FrozenLine` no tiene dónde guardar una fecha ni un nombre.

## Cambios observables

- `View`: desaparecen `exposure.dates_shared`, `exposure.names_shared`, `demo.stage`, `rows[].first_line`, `rows[].last_line` y `rows[].invisible`. Nada más cambia de forma.
- Informe de exposición: dos filas menos y una frase: «De la cabecera del archivo original no se comparte nada…», en los siete idiomas.
- Reabrir una entrega inicial ya incorporada avisa «Ya se había comprobado…» (`already_verified`) en lugar de volver a pedir el cotejo, y `delivery.accepted` lleva `count` 0. En la primera aceptación `count` son las posiciones que revela.
- «Pedir el anterior»: `start` solo en la primera posición del recibo. Antes cualquier error de la comprobación se presentaba como `start`; con los datos actuales el resultado es el mismo.
- Lector de códigos: si una imagen trae a la vez una trama válida y un código rechazado, el escritorio avisa del primero rechazado (antes, del último) y el móvil avisa en lugar de enseñar solo el avance. El avance se conserva en los dos.
- Registro: `delivery.export_result` desaparece; `delivery.export_cancelled` lo sustituye para la cancelación; `exchange.kind_rejected` lo emite la aplicación; `demo.step` lleva la etapa por su nombre.

## Pruebas

- `app`: `tests/drafting.rs` (pasos que faltan, páginas, búsqueda, invalidaciones) y `exchange_each_mode_opens_only_its_kind_of_file`.
- `protocol`: `qr12…` y `qr13…` (lo que deja una imagen), `permissions_…`.
- `desktop`: `notice_of_a_reopened_initial_delivery_says_nothing_changed`; doradas `ipc_golden.rs` sin los campos retirados.
- Interfaz: `contract.test.ts` con las mismas doradas; el informe de exposición afirma el hecho y solo tiene filas de mensajes.

Sin comprobar: la lectura con una cámara real, y las traducciones de la frase nueva por hablantes.
