# 0018 · Capas del núcleo en cuatro crates

2026-12-23. Actualizada por la [decisión 0020](0020-casos-de-uso-y-medida.md), que parte `CaseStore`, concentra el azar, mueve el candado de las pruebas y endurece la medida. Cierre de la refactorización Rust: el compilador garantiza la regla de dependencias, sin cambiar formatos, la API IPC, los textos ni los eventos de registro.

## Motivo

Todo el núcleo vivía en `sealedlines-protocol`: formato y verificación, casos de uso, SQLCipher, llamadas a la API de Windows y el controlador de la interfaz. Las fronteras eran convenciones entre módulos del mismo crate. Nada impedía que el verificador abriese un archivo, que un caso de uso leyese el reloj o que la presentación tocase el almacén por dentro, y el dominio arrastraba `rusqlite`, `tempfile`, `libc` y `windows-sys`.

## Decisión

1. **Cuatro crates, una capa cada uno.**

   | Crate | Capa | Contiene |
   | --- | --- | --- |
   | `sealedlines-protocol` | Dominio | Documentos y esquemas, emisión, verificación, importación de conversaciones, códigos QR, límites y errores. |
   | `sealedlines-app` | Aplicación | Casos de uso (entrega inicial, ampliación, petición, reintento, importación, ejemplo ficticio) y los puertos que piden al sistema. |
   | `sealedlines-store` | Adaptadores | Almacén SQLCipher, coacción y borrado, privacidad de archivos, archivos de intercambio en disco y reloj del sistema. |
   | `sealedlines-desktop` | Presentación | Controlador sin ventana: acciones, proyecciones (`View`), sesión y manejadores. |

   `sealedlines-diagnostics` sigue aparte y `src-tauri` (`sealedlines`) es la raíz de composición.

2. **Regla de dependencias: las flechas solo apuntan hacia dentro.**

   ```text
   src-tauri ──► desktop ──► app ──► protocol
       │                      ▲         ▲
       └──────► store ────────┴─────────┘
   ```

   `app` → `protocol`; `store` → `app` + `protocol`; `desktop` → `app` + `protocol`; `src-tauri` → `desktop` + `store` + `diagnostics`. `desktop` no depende de `store` (solo como dev-dependency, para probar el controlador sobre SQLCipher y disco reales). El dominio no depende de ningún otro crate del proyecto ni de `rusqlite`, `tempfile`, `libc` o `windows-sys`.

3. **Cuatro puertos, en `sealedlines_app::ports`.** Cada uno invierte una dependencia real y tiene un doble en memoria:

   | Puerto | Qué pide la aplicación | Adaptador (`store`) | Doble (`app`, característica `testing`) |
   | --- | --- | --- | --- |
   | `CaseStore` | Guardar y cargar expedientes, reservar salidas y anotarlas como escritas | `Vault` | `MemoryStore` |
   | `StoreGate` | Crear, abrir y destruir almacenes; frase de coacción | `VaultGate` | `MemoryGate` |
   | `ExchangeFiles` | Lectura acotada y escritura atómica que no sustituye | `DiskFiles` | `MemoryFiles` |
   | `Clock` | Hora monótona (caducidades) y de pared (inactividad) | `SystemClock` | `FakeClock` |

   No hay puerto de aleatoriedad ni de claves: las genera el dominio con sus bibliotecas (`rand`, `p256`, `uuid`). En el dominio no hay rasgo de reloj: lo que caduca recibe `now` por parámetro.

4. **`tracing` se queda en el dominio como fachada.** `tracing` no escribe nada por sí mismo: sin un suscriptor instalado, un evento es una comprobación atómica. El destino, el formato y la redacción viven en `sealedlines-diagnostics`, que el dominio no conoce. Sacar los eventos del dominio obligaría a devolver «qué pasó» por valor en cada rechazo del verificador y a repetir en cada llamante la decisión de nivel, que hoy depende del origen (`Origin::External` frente a `Origin::Stored`) y está fijada por las pruebas `log_*`. La capa de diagnóstico solo acepta destinos que empiezan por `sealedlines`, así que los cuatro crates pasan el filtro.

5. **El campo `component` de cada evento no cambia.** El diagnóstico lo deriva del último segmento del destino. Los módulos conservan `module_path!()` (`…::vault`, `…::privacy`, `…::duress`, `…::source`, `…::viewer`, `…::transcript`). `app` y `desktop` pasaron a ser raíz de crate, donde `module_path!()` daría `sealedlines_app`: fijan su destino con `concat!(module_path!(), "::app")` y `concat!(module_path!(), "::desktop")`.

6. **`src-tauri` puede nombrar `store`.** Componer es construir los adaptadores e inyectarlos: `Controller::new(Adapters { gate: VaultGate, files: DiskFiles, clock: SystemClock })`. Alguien tiene que nombrar los tipos concretos, y ese alguien es la raíz de composición. Se limita a eso: un único archivo (`ipc.rs`), solo esos tres tipos, nunca `sealedlines_protocol` ni `sealedlines_app`.

7. **Soporte de pruebas tras la característica `testing`**, activada solo desde dev-dependencies (el patrón de `sealedlines-diagnostics`): `sealedlines_protocol::test_support` (candado de las pruebas que abren almacenes, lectura del reloj, dibujo de códigos), `sealedlines_app::test_support` (dobles de los puertos) y `sealedlines_store::test_support` (los casos de uso compuestos sobre los adaptadores reales, y una segunda conexión para dañar el estado guardado). No se compila en producción: con el resolutor 3 las características de dev-dependencies no se unifican al compilar sin pruebas.

8. **Lints en `deny` y `unsafe` acotado.** `[workspace.lints]` deniega `unreachable_pub`, `unwrap_used`, `expect_used`, `panic`, `todo`, `dbg_macro`, `print_stdout`, `cast_possible_truncation`, `cast_sign_loss`, `too_many_lines` (60), `too_many_arguments` (7), `cognitive_complexity` (25), `wildcard_imports` y `undocumented_unsafe_blocks`. El control es el comando literal `cargo clippy --workspace --all-targets --locked -- -D warnings`. `protocol`, `app` y `desktop` llevan `#![forbid(unsafe_code)]`. `store` conserva `unsafe` en tres archivos, cada bloque con su `// SAFETY:`: `sqlite3_key` (`vault/open.rs`), `MoveFileExW` (`files.rs`) y la lista de control de acceso de Windows (`privacy/windows.rs`). Quedan dos `#[expect(clippy::expect_used, reason = …)]` en producción: la compilación de los esquemas JSON y la de las expresiones del importador, ambas sobre datos embebidos en el binario y respaldadas por `embedded_schemas_compile` y `embedded_grammar_compiles`.

## Alternativas

- **Módulos de un solo crate con visibilidad `pub(in …)`**: descartado. Era el paso intermedio de la refactorización; la regla la vigilaba un guion que lee importaciones, no el compilador, y las dependencias del almacén seguían siendo del dominio.
- **Un crate por módulo del dominio** (`document`, `source`, `viewer`, `transcript`, `codes`): descartado. Comparten errores, límites y tipos de línea; partirlos multiplicaría la superficie pública sin proteger ninguna frontera nueva.
- **`desktop` depende de `store` y construye sus adaptadores**: descartado. La presentación volvería a conocer SQLCipher y el disco, y no se podría probar con dobles.
- **Un quinto crate de composición entre `desktop` y `src-tauri`**: descartado. Solo movería tres nombres de tipo a otro sitio.
- **Un crate `sealedlines-testing` para el soporte de pruebas**: descartado. Los dobles necesitan lo mismo que el crate que define el puerto; una característica los deja junto a él sin otro paquete en el inventario.
- **Puerto de registro en lugar de `tracing`**: descartado por lo dicho en el punto 4.

## Consecuencias

- Superficie pública del dominio que antes era interna al crate: `SourceCase::{snapshot, restore, revision, private_lines, authorized}`, `ViewerCase::{snapshot, restore, revision, request_states, request_bytes, preview_delivery, incorporate_unsaved}`, `verify_stored` (sustituye a exponer `verify` y `Origin`), `TEXT_LIMIT` y `metrics`. Dejan de ser públicos `BUCKETS`, `codes::{CHUNK, FRAME_VERSION, MAX_FRAMES}` y `ViewerCase::initial_delivery`, que nadie usaba fuera.
- Las pruebas de los casos de uso sobre SQLCipher y disco reales pasan de `app` a `sealedlines-store` (`src/tests/disk.rs`): una dev-dependency de `app` sobre `store` compilaría `app` dos veces y los tipos no coincidirían.
- La prueba dorada del contrato IPC está en `crates/desktop/tests/ipc_golden.rs`; el ejemplo `native_seed`, en `sealedlines-store`. Los ejemplos de interoperabilidad y `measure` siguen en `sealedlines-protocol`.
- Las rutas de las pruebas cambian de prefijo (`store::vault::tests::…` pasa a `vault::tests::…` dentro de `sealedlines-store`). Las dos pruebas que se relanzan a sí mismas en otro proceso usan el nombre nuevo.
- El inventario lista tres componentes locales más.
- Desde otra plataforma solo se puede comprobar el código condicional de `store` con un compilador cruzado de C, por SQLCipher y OpenSSL. `protocol`, `app` y `desktop` se comprueban con `cargo clippy --target …` sin más.

## Verificación

Desde la [decisión 0031](0031-medida-por-hechos-estructurales.md) la medida solo conserva lo que se apoya en `cargo metadata` y en el manifiesto de contratos; el resto de esta lista lo garantizan el compilador, Clippy y las pruebas, o consta allí como no medido.

`npm run architecture -- --enforce` (hasta la auditoría 5, `sh scripts/architecture.sh --enforce`), dentro de `sh scripts/check.sh`, mide los criterios C1–C10 y falla si alguno incumple:

- C1 y C2: dependencias de cada crate según `cargo metadata` contra la lista del punto 2, y crates que nombra cada archivo de producción.
- C3: ni `std::fs`, ni `SystemTime`, ni `thread_local!` en dominio, aplicación y presentación; `Instant::now` solo en `metrics.rs`.
- C5: el soporte de pruebas solo se declara tras `cfg(test)` o la característica `testing`, y ninguna dependencia que no sea de desarrollo la activa.
- C6: los catorce lints en `deny` y heredados por todos los crates, el Clippy literal sin fallos, ningún guion ni flujo que rebaje un lint, `forbid(unsafe_code)` en tres crates, `unsafe` solo en los tres archivos citados y como mucho dos `#[expect]`, ambos de `clippy::expect_used` y con razón.
- C9: `src-tauri` no nombra el dominio ni la aplicación, y de `sealedlines_store` solo los tres adaptadores, en un único archivo.
- C10: número de pruebas, `examples/` y `schemas/` sin cambios, y la prueba dorada del contrato IPC.

La [decisión 0028](0028-medida-de-arquitectura-en-modulos.md) reescribe la medida en módulos con pruebas y sustituye las cifras de esta lista (número de pruebas, tope de `#[expect]`) por invariantes; `examples/` y `schemas/` se comparan con un manifiesto de huellas.
