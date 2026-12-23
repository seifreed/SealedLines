# 0020 · Casos de uso completos, puertos mínimos y una medida que no mide de menos

2026-12-23. Segunda auditoría del núcleo Rust: la regla de dependencias de la [decisión 0018](0018-capas-y-crates.md) se cumplía, pero la separación de responsabilidades no. Se conserva el contrato IPC, los formatos y los ejemplos. Los cambios observables están al final.

## Motivo

`scripts/architecture.sh` daba cero incumplimientos y aun así:

- el controlador llamaba a los puertos sin caso de uso (abrir, listar, borrar, pánico, coacción);
- el almacén decidía reglas de negocio (confirmación del borrado, qué bytes reservar, validación de la frase de coacción) y el doble en memoria las copiaba;
- la aplicación y el almacén leían a mano el JSON del formato;
- el despacho de acciones estaba partido con veintitrés variantes muertas para no pasar de sesenta líneas;
- había cuatro copias del registro «guardado → DEBUG, externo → WARN» y constantes del formato definidas dos veces.

La medida certificaba la forma. Una medida que se puede cumplir sin cumplir el criterio invita a optimizar contra ella.

## Decisión

1. **El dominio es el único que lee el formato.** `Envelope` lee un sobre y entrega tipos: `kind()`, `slot()` y `declared()` (recibo, petición y posiciones). `format` reúne los tipos JOSE, el nombre de cada posición del recibo y la lectura de una posición JSON. `read_document`, `read_compact` y `Document` dejan de ser públicos; las pruebas que leen documentos sueltos los toman de `test_support`. El dominio ya no expone `serde_json::Value`.

2. **El azar sale de un módulo.** `sealedlines_protocol::entropy` es el único que pide identificadores, la clave de emisión y el muestreo. Son valores de bibliotecas mantenidas (`uuid`, `p256`, `rand`) que solo deben ser únicos e impredecibles: ninguna regla depende de ellos, así que no hace falta un puerto. La excepción era el desplazamiento del recibo v2, que sí cambia el resultado: ahora llega decidido (`Layout::Padded { offset }`) y el reparto es determinista. Las sales de las revelaciones las genera la biblioteca de SD-JWT al emitir. La presentación concentra los suyos en `ids`. La aplicación no genera ninguno.

3. **Un único punto de registro por origen.** `Origin::log_rejected` decide el nivel (lo guardado, DEBUG; lo ajeno, aviso) para la verificación y para la incorporación. Los eventos no cambian.

4. **Tipos en lugar de booleanos.** `Decision::{Approve { confirm_all }, Deny}`, `Confirmations`, `DateOrder`, `Forgery`, `FileKind`, `Medium`. `SourceCase::decide` devuelve la entrega con el identificador de su petición (`Issued`).

5. **Casos de uso de sesión y de expedientes.** `sealedlines_app::session`: `open_or_create`, `configure_duress`, `clear_duress` y `Wipe` (se confirma, quien tenga el almacén abierto lo cierra, y se ejecuta). `sealedlines_app::cases`: `list_page` (con `has_next`), `open_case`, `delete_case`, `source_lines`, `check_exchange`. El controlador traduce acción → caso de uso → proyección.

6. **Puertos mínimos, sin reglas.** `CaseStore` se parte en `Cases` (expedientes) y `Outbox` (salidas reservadas). Guardar acepta una `Reservation` (identificador, clase y bytes) que decide el caso de uso; borrar no recibe confirmación; `StoreGate::set_duress` recibe frases ya validadas. `OperationId` sustituye al texto. `Vault` implementa los puertos directamente y deja de ser público: fuera del crate solo existe `VaultGate`.

7. **Los códigos de la presentación viven en la presentación.** `AppError` ya no tiene código ni texto para sus reglas propias (`Unconfirmed`, `ExchangeKind`, `ModeRequired`, `Directory`, `Input`): los pone `desktop/src/failure.rs`.

8. **Despacho en dos pasos, sin variantes muertas.** (Sustituido por el punto 9 de la [decisión 0021](0021-hechos-del-nucleo-y-un-solo-despacho.md): un único `match`.) `Action` es un contrato plano que la dorada fija también en Rust. `Action::family` asigna cada acción a una familia en un `match` sin comodín: una acción nueva no compila sin familia. Cada familia tiene su tipo (`SessionAction`, `CaseAction`, `ImportAction`, `ExchangeAction`, `CodesAction`, `DemoAction`) y su manejador es exhaustivo. La conversión de `Action` al tipo de su familia tiene un comodín que no puede alcanzarse si las dos listas coinciden; lo comprueba `every_action_reaches_its_family` sobre las 38 acciones.

9. **La confirmación del tramo la comprueba solo el dominio.** `ImportSession::accept` recibe `Confirmations` y no consume la sesión: un rechazo deja la conversación y la revisión en memoria.

10. **Cuatro lints más en `deny`.** `clippy::indexing_slicing`, `clippy::string_slice`, `clippy::as_conversions` y `missing_docs`, con cada elemento público documentado.

11. **Pruebas.** Una prueba por comportamiento con un accesorio común (`Desk`). Las pruebas del controlador mueven un reloj falso en lugar de escribir la hora de la sesión, llegan a un borrador por el camino de la persona y usan almacenes en memoria salvo cuando lo que comprueban es SQLCipher, el disco, la coacción o el registro del almacén. El candado de las pruebas que abren almacenes sale del dominio a `sealedlines_store::test_support`.

## La medida

`scripts/architecture.sh` cambia donde medía de menos:

| Criterio | Antes | Ahora |
| --- | --- | --- |
| Producción | Todo lo que no se llamase `tests` o `test_support` | Lo que el árbol de módulos declara sin `cfg(test)` ni `testing` |
| C1 | Cuatro dependencias prohibidas | Además, tiempo y red en el dominio; azar en la aplicación |
| C2 | Flechas entre crates | Además: la presentación no llama a puertos, el adaptador no decide y nadie fuera del dominio lee el formato |
| C3 | `std::fs`, `SystemTime`, `thread_local!` | Además `std::env`, `process`, `net`, crates de tiempo y azar fuera de `entropy` e `ids` |
| C6 | Catorce lints | Dieciocho |
| C7 | Límites numéricos | Además, cada literal del formato aparece una sola vez |
| C8 | `Result<_, ()>` y tuplas | Además `&str`, `String` y `Box<dyn Error>` |
| C9 | `src-tauri` no nombra el dominio | Además, lo `pub` lo usa otra capa en producción |
| C10 | Lista las pruebas; la dorada existe | Ejecuta las pruebas; la dorada cubre cada acción y cada pantalla |

Las medidas nuevas encontraron defectos que la auditoría no había listado: errores `String` y `&'static str` en el adaptador Tauri, y API de `sealedlines-diagnostics` que solo usaban las pruebas.

## Alternativas

- **Puerto de aleatoriedad**: descartado. Obligaría a pasar un generador a cada emisión para valores que ninguna regla lee. Basta con que haya un solo sitio que los pida y con inyectar el único que sí cambia el resultado.
- **Un único `match` para el despacho**: descartado. Treinta y ocho ramas con sus campos ocupan más de sesenta líneas; el límite por función es un criterio y no se añaden excepciones.
- **Structs de carga por acción** (`Action::Decide(Decide)`): daría un único `match` corto, pero cambia la forma de `Action` en Rust, que la dorada fija.
- **Mover al caso de uso la carga y el guardado de expedientes**: descartado. El almacén guarda agregados enteros con la instantánea del dominio; lo que se le quitó son las decisiones.
- **Validar la frase solo en la aplicación**: no se ha hecho. El almacén sigue rechazando una frase que no acepta como clave; la política y su texto están en `sealedlines_app::phrase`.

## Cambios observables

- **Tramo sin una confirmación.** Antes, `UI_CONFIRMATION` («Confirma los límites, participantes y advertencias»). Ahora, `IMP_REVIEW` («La revisión ha cambiado. Vuelve a revisar el tramo»), el rechazo del dominio. Sin tramo revisado, `UI_STATE` («Revisa el tramo»), que ahora se comprueba antes.
- **Fallo interno al emitir** (generar la clave, firmar): `PROTO_INTERNAL` en lugar de `PROTO_PROFILE`. Un tramo o una selección no aptos siguen siendo `PROTO_PROFILE`.
- **Fallos internos del ejemplo ficticio**: mismo código (`DEMO_INTERNAL`), texto fijo en lugar del de una biblioteca.
- **Registro.** `case.delete_refused`, `vault.unlock_requested`, `vault.wipe_refused`, `vault.wiped` y el `vault.mode_mismatch` de los casos de uso pasan del componente `vault` o `desktop` al componente `app`, con la regla. `case.delete` pierde el campo `confirmed`. Aceptar una ampliación y decidir una petición releen el sobre menos veces: menos eventos `document.read` (TRACE).
- **Borrado sin confirmar**: mismo código y texto que antes (`VAULT_WRITE`), que ahora pone la presentación.

## Sin resolver

Los dos puntos siguientes se describen como quedaron entonces. El segundo y la validación de la frase en el almacén los resuelve la [decisión 0021](0021-hechos-del-nucleo-y-un-solo-despacho.md).

- La aplicación nunca emite el formato v2. `SourceCase::new_v2` y lo que lo acompaña quedan tras `testing`, para los ejemplos de interoperabilidad y las pruebas.
- Veinte de las cuarenta y seis pruebas del controlador siguen sobre SQLCipher real: coacción y pánico, el recorrido completo que vigila el registro, la paginación y los límites del almacén, y las que comprueban que nada se escribe en disco.

## Verificación

`sh scripts/check.sh`, que incluye `sh scripts/architecture.sh --enforce`.
