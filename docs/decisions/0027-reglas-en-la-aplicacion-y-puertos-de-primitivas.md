# 0027 · Las reglas de coacción y de etiqueta son de la aplicación; los puertos ofrecen primitivas

2026-12-23. Tercera auditoría del núcleo Rust (hallazgos 1–4, 9, 11, 14–21, 23 y 24). Cambia los puertos de `sealedlines-app`, la API del dominio y varios eventos de registro. No cambia formatos de archivo, el esquema del almacén, `examples/` ni `schemas/`. Los cambios observables están al final.

## Motivo

La [decisión 0020](0020-casos-de-uso-y-medida.md) dejó los puertos «mínimos, sin reglas», pero dos reglas de producto seguían en el adaptador:

- **La coacción.** Qué se destruye, en qué orden y que todo se presente como una apertura corriente lo decidía `store/src/duress.rs`. `app/src/session.rs` afirmaba «Aquí están las reglas; la puerta solo ejecuta» y no era verdad. La puerta en memoria no implementaba la coacción, así que no se podía probar sin disco.
- **La etiqueta única del destinatario** ([decisión 0006](0006-persistencia-atomica-expedientes.md)) solo existía como restricción `UNIQUE` del SQL. La persona recibía «No se pudo guardar la operación» y el almacén en memoria no la cumplía.

Además había cuatro defectos de comportamiento, ramas que ningún camino podía alcanzar y API de pruebas colgada de los tipos de producción.

## Decisión

### Puertos

1. **`StoreGate` solo ofrece operaciones sueltas.** `create` y `unlock` crean y abren, nada más. Aparecen `opens` (la frase abre el almacén), `guard_matches` (la frase es la de coacción), `set_guard` (guarda la frase de coacción o, con `None`, deja el registro sin frase que lo abra), `refresh_guard`, `destroy` (un modo) y `as_plain_unlock`. Desaparecen `set_duress`, `clear_duress` y el `destroy` de varios modos, que decidían.
2. **La coacción la decide `app::session`.** `unlock` comprueba siempre el registro de guarda; si coincide, destruye los dos modos (el elegido primero, siguiendo aunque uno falle), crea uno vacío con esa frase y deja el registro sin frase. `configure_duress` prueba la frase real contra el almacén antes de guardar. `Wipe::run` recorre los modos y devuelve el fallo más grave. Crear un almacén deja su registro sin frase: no hereda la de un almacén anterior.
3. **La constancia la decide la aplicación y la emite el adaptador.** `as_plain_unlock(mode, pasos)` ejecuta los pasos sin que ninguno deje constancia y deja en su lugar la de un desbloqueo corriente: `vault.open` si terminan bien, `vault.key_rejected` y `VaultError::Open` si fallan. El caso de uso dice qué pasos van dentro; el adaptador sabe silenciar sus propios eventos y qué forma tiene los suyos. Se descartó silenciar `tracing` desde la aplicación (mete la mecánica del registro en un caso de uso) y reabrir el almacén recién creado para obtener un `vault.open` natural (añade una derivación de clave al camino de coacción y ensancha el canal de tiempo).
4. **`MemoryGate` cumple las mismas reglas** y anota las operaciones que se le piden. Las pruebas de `app` cubren el orden de destrucción, el fallo a medias y que la frase de coacción pasa a ser la frase corriente.
5. **`CaseStore` es un solo rasgo.** `Cases` y `Outbox` nunca se usaron por separado. `list_cases` devuelve recibo y etiqueta (`CaseEntry`): la lista ya no restaura ni verifica cada expediente para leer una columna que el almacén ya guarda. `label_in_use` consulta si una etiqueta está en uso.
6. **La etiqueta repetida es `AppError::LabelTaken`.** `commit_initial` lo comprueba antes de firmar. La restricción del SQL se conserva como última defensa y `MemoryStore` la cumple igual.

### Dominio

7. **`approve` y `deny` en lugar de `decide`.** `SourceCase::approve` devuelve siempre la entrega firmada y `deny` no devuelve nada. Desaparecen el `Option<Issued>` y las tres comprobaciones que la aplicación no podía alcanzar. `Decision` sigue siendo lo que eligió la persona; la aplicación lo lleva a una u otra operación.
8. **Un solo `ViewerCase::incorporate`, sin anuncio.** `preview_delivery` e `incorporate_unsaved` eran el mismo código con otro texto de registro. Registra quien llama, que sabe si guarda o descarta.
9. **`Error::Draft` (`PROTO_DRAFT`).** El tramo, el rótulo o la selección que no sirven para emitir dejan de compartir `Profile` con los documentos que incumplen el perfil, y la presentación deja de reinterpretar `Profile`. Una emisión que no supera su propia comprobación devuelve siempre `Internal`. Corrige lo que la decisión 0020 dejó como `PROTO_PROFILE`.
10. **La emisión v1 sale de producción.** `SourceCase::new` y el reparto compacto pasan a `source/legacy.rs`, que solo existe con la característica `testing` (`test_support::issue_v1`); los ejemplos declaran `required-features`. Restaurar y ampliar un expediente v1 no cambia. `test_support::issue_v2_at` fija el desplazamiento de la v2: las pruebas ya no repiten en bucle para cubrir el azar.
11. **Lo que solo miran las pruebas no cuelga de los tipos.** `format_version`, `first_position`, `receipt_positions`, `progress` y `Demo::files` son rasgos del soporte de pruebas, implementados en módulos `probe` que no se compilan en producción.
12. **El azar y el reloj siguen concentrados.** `entropy.rs` es el único azar del dominio y `metrics.rs` su única lectura del reloj, ya no pública: el almacén mide con su propio cronómetro.

### Almacén

13. **Crear es todo o nada.** El archivo recién creado se retira si la creación no termina (bloqueo, motor, esquema).
14. **Un fallo de E/S del bloqueo no es «otra sesión».** Solo `WouldBlock` es `VaultError::Locked`.
15. **El esquema es un tipo.** `Schema` enumera las versiones que se abren; una no admitida se rechaza al leerla y `migrate` recibe el esquema de partida, así que no tiene rama de «versión no admitida» ni literales sueltos.
16. **`Failure` se construye por variantes**, sin once constructores que copiaban campos.

## Pruebas

- `app`: reapertura de una entrega inicial, coacción (orden, fallo a medias, frase corriente después), borrado de pánico con un modo ocupado, etiqueta repetida, selección fuera del borrador en tres desplazamientos fijos.
- `protocol`: autocomprobación fallida, rechazos del borrador.
- `store`: creación que falla tras crear el archivo (carpeta donde va el bloqueo), creación sobre un almacén existente, error de E/S del bloqueo, lista con etiquetas sin restaurar. Las pruebas de coacción con SQLCipher pasan por `app::session::unlock` sobre `VaultGate`. La migración desde los esquemas 1 y 2 sigue cubierta por `v21_migration…` y `log_migration…`.
- `desktop`: sus pruebas de coacción comparan evento a evento con un desbloqueo corriente y siguen en verde sin cambios.

## Cambios observables

- Reabrir una entrega inicial ya incorporada devuelve `AlreadyApplied` y ninguna posición nueva. Aceptarla por primera vez devuelve en `added` las posiciones que revela.
- Etiqueta repetida: «Ya hay un expediente con esa etiqueta. Usa otra para este destinatario» (`UI_INPUT`) en lugar de «No se pudo guardar la operación» (`VAULT_WRITE`), y sin firmar nada.
- Error de E/S al tomar el bloqueo: «No se puede abrir el almacén» (`VAULT_OPEN`) en lugar de «El almacén está abierto en otra sesión».
- Una creación fallida no deja archivo: se puede volver a crear.
- Registro: desaparecen `delivery.incorporated`, `delivery.initial`, `delivery.decision`, `delivery.retry` y `request.make`; `delivery.previewed` lo emite la aplicación; aparecen `issuance.label_taken` y `vault.create_rollback_failed`; `issuance.rejected` y `selection.rejected` llevan `PROTO_DRAFT`; `issuance.self_check_failed` lleva `PROTO_INTERNAL` y la causa en `error_type`.
