# Estado de implementación

**2026-12-22.** Núcleo y aplicación Tauri/React implementados. Recorrido nativo macOS con archivos, dos almacenes y reinicio ejecutado; núcleo/paquete Linux ARM64 y dos reconstrucciones por destino verificados. La candidatura queda bloqueada por comprobaciones externas, no se ha publicado. Resultado detallado: [docs/RESULTADOS.md](../docs/RESULTADOS.md).

| Bloque | Estado actual | Evidencia |
|---|---|---|
| Especificación y muestras sintéticas | Preparadas | Cinco contratos estructurales y muestras revisadas según `examples/README.md`. |
| SL-00 | Verificada en macOS ARM64 | Cinco pruebas Rust; cinco contratos 2020-12 y cinco vectores leídos. No acredita firmas. |
| SL-01 | Verificada en memoria | Ambas firmas, posiciones, selección y negativos con firmas nuevas válidas. |
| SL-02 | Verificada en núcleo y almacén | Emisión efímera por expediente, consentimiento, solicitudes y recuperación de bytes tras reapertura. |
| SL-03 | Implementada; aceptación móvil pendiente | Cinco TXT, límites, controlador y selector nativo macOS ejecutados; sin teléfonos reales. |
| SL-04 | Implementada; ensayos físicos pendientes | SQLCipher, migraciones, modos, reinicio, corte de proceso y SQLITE_FULL comprobados. No pérdida eléctrica ni suspensión física. |
| SL-05 | Implementada; recorrido principal verificado | Archivos reales, transacción/outbox, no sobrescritura y recuperación; diálogos y reinicio macOS ejecutados. Fallos físicos exhaustivos pendientes. |
| SL-06 a SL-09 | Implementadas; otras plataformas pendientes | Controlador por rol, IPC, fuente, visor, cotejo, recuperación y bloqueo; recorrido nativo macOS completo con archivos sintéticos. |
| SL-10 | Implementada; validación humana pendiente | Ejemplo, privacidad DOM, 16 pruebas UI y ocho Verify; contraste, teclado y zoom nativo de la revisión anterior. Sin lector completo ni participantes. |
| SL-11 | Verificada localmente en dos destinos | App/DMG macOS y deb Linux ARM64; dos clones por destino coinciden en ejecutable/web de 51beb26. Windows/CI bloqueados por facturación; sin firma de distribución. |
| SL-12 | Bloqueada por puertas externas documentadas | Cuatro parejas de núcleo/archivos ejecutadas; cinco con Windows pendientes. Sin cinco participantes, teléfonos ni candidata publicada. |

## Registro que se actualiza al terminar cada sesión

Crear una entrada con fecha, tareas, revisión local si existe, decisiones de integración, archivos modificados, pruebas ejecutadas con resultado, comprobaciones pendientes, impedimentos concretos y próxima tarea recomendada. No registrar rutas personales, conversaciones, identificadores privados o secretos.

### 2026-12-21 · SL-00

- Conservados documentos y vectores iniciales; indexación y compilados excluidos de Git. Añadidos workspace, lockfile, toolchain, atributos de conservación, lector, pruebas, script y decisión 0001. README y AGENTS actualizados.
- `sh scripts/check.sh`: formato, Clippy con `-D warnings`, cinco pruebas, doc-tests y compilación con `--locked` correctos. `cargo audit`: 74 paquetes examinados, sin avisos. `cargo machete`: sin dependencias no utilizadas.
- `eol-cli products release rust latest --json`: 1.100.1, mantenido. Serde 1.0.230, serde_json 1.0.157, base64 0.23.1 y jsonschema 0.67.0 contrastados con crates.io. No hay frontend ni herramientas npm necesarias aún.
- Pendientes: verificación real JOSE/SD-JWT, casos nuevos, almacenes, interfaz y otras plataformas. No hay binarios de producto ni uso seguro con conversaciones reales.

### 2026-12-21 · SL-01: lectura criptográfica

- Commit anterior: `8192a62`, publicado en `main`. Añadidos adaptadores JOSE/SD-JWT, estado transitorio del visor y decisión 0002; README actualizado.
- `cargo test --workspace`: ocho pruebas correctas. Firmas exteriores e interiores de 01, 03 y 05 comprobadas; petición 02, selección exacta, huecos, duplicados y rechazo sin mutación ensayados. No se importa una petición como si se hubiera creado localmente fuera de pruebas.
- `sh scripts/check.sh`: formato, Clippy, pruebas y compilación bloqueadas correctos; `cargo audit` sin avisos sobre 131 paquetes y `cargo machete` sin dependencias sobrantes.
- Continuidad tras reinicio real, emisión nueva y negativos con firmas válidas todavía pendientes. No se sustituye SQLCipher por memoria en el producto.

### 2026-12-21 · SL-02 y negativos de SL-01

- Commit anterior: `6d39bc1`, publicado en `main`. Añadidos emisor, consentimiento opaco, petición local, cancelación/reactivación, reexportación y decisión 0003. README actualizado.
- `sh scripts/check.sh`: catorce pruebas, formato, Clippy y compilación bloqueadas correctos en macOS ARM64. Auditoría RustSec sin avisos (132 paquetes); machete sin dependencias sobrantes. P256 0.14.0 y UUID 1.29.3 comprobados en registros oficiales.
- Las nuevas pruebas cubren negativos con firmas válidas, 256 posiciones, emisiones independientes, orden inverso, rechazos, confirmación total, caducidad y marcadores privados. Las muestras públicas permanecen intactas.
- Pendientes: importador, recuperación real tras cierre, dos almacenes SQLCipher, integración, interfaz, plataformas adicionales y contraste de casos nuevos con segunda implementación.

### 2026-12-21 · SL-03

- Commit anterior: `7b42d25`, publicado en `main`. Añadido módulo de importación sin E/S, pruebas y decisión 0004; README actualizado.
- `sh scripts/check.sh`: 24 pruebas correctas, formato, Clippy y compilación bloqueadas. `cargo audit`: 134 paquetes sin avisos; `cargo machete`: sin dependencias sobrantes. Regex 1.13.2 y unicode-normalization 0.1.26 contrastados en crates.io y documentación oficial.
- IMP-01–13 ejecutados en motor. IMP-14–18 tienen cobertura del núcleo, sin acreditar selector, DOM, bloqueo, escritura de archivos ni teléfonos reales. Las muestras se mantienen sin cambios.
- Próximo paso: SQLCipher real, dos modos, reapertura, transacciones y recuperación de operaciones.

### 2026-12-21 · SL-04: motor cifrado

- Commit anterior: `7e07b87`, publicado en `main`. Añadido motor Vault, pruebas y decisión 0005; README actualizado.
- `sh scripts/check.sh`: 27 pruebas, formato, Clippy, compilación bloqueada, RustSec y machete. Reapertura cifrada, frase incorrecta, no sobrescritura, separación de modos, bloqueo concurrente y rollback comprobados en macOS ARM64. SQLite ordinario del sistema no lee el marcador sintético.
- Versiones: rusqlite 0.44.0, zeroize 1.9.2, tempfile 3.27.0. Últimos wrappers publicados verificados. Excepción nativa documentada: SQLCipher fijado en 4.21 por el wrapper (hay 4.22); OpenSSL integrado 4.1.0 (catálogo EOL indica 4.1.1 del ciclo mantenido). No se declara resuelta esta diferencia para distribución.
- Incidencia resuelta: bloqueo del descriptor de base interfería con SQLite; archivo de bloqueo separado. Los errores transitorios de prueba no se publican como pruebas superadas hasta corregir y ejecutar de nuevo.
- Próximo paso: persistir material y operaciones en transacciones, reabrir ambos modos y ejecutar la prueba decisiva con el mismo recibo. Pendientes ACL de Windows y todas las verificaciones de escritorio.

### 2026-12-21 · SL-04: persistencia y proceso independiente

- Commit anterior: `2a96367`, publicado en `main`. Añadida persistencia privada del núcleo, revisión por operación, migración 1→2, etiquetas únicas, lista paginada y eliminación; decisión 0006 y README actualizados.
- `sh scripts/check.sh`: 31 pruebas, formato, Clippy con avisos denegados, compilación bloqueada, `cargo audit` sin avisos (155 paquetes) y `cargo machete` sin dependencias sobrantes.
- `v05_process_restart` lanza un proceso independiente, reabre dos bases, recupera la petición y amplía el mismo recibo del TXT sintético; 01 permanece privado. Otros ensayos cubren cotejo persistente, salidas recuperables, revisiones antiguas, fallo de escritura mediante trigger, estado corrupto, migración fallida sin avance de versión y migración correcta.
- Incidencia resuelta: petición denegada con el mismo ID y otra posición ahora se rechaza también después de reabrir. Las instantáneas privadas no son formatos de intercambio. Se registra el agregado atómico frente al modelo físico inicial de siete tablas en decisión 0006.
- Pendientes: servicio que coordine persistencia y escritura externa, outbox, cortes reales de proceso durante escritura, inspección de auxiliares, bloqueo automático, UI Tauri/React, Windows/Linux, contraste independiente de casos nuevos y ensayo con participantes. La diferencia de versiones nativas de la decisión 0005 sigue abierta. No se recomienda uso con conversaciones reales.

### 2026-12-21 · SL-05: servicio de archivos y outbox

- Commit anterior: `e3d6487`, publicado en `main`. Añadido servicio local, outbox, migración a esquema 3, lectura regular acotada y publicación sin sustitución; decisión 0007 y README actualizados.
- `sh scripts/check.sh`: 34 pruebas correctas, formato, Clippy, compilación bloqueada, RustSec sin avisos (155 paquetes) y machete sin dependencias sobrantes. Libc 0.2.192 estable verificado; se descarta la 1.0 alpha. Tempfile pasa a dependencia de ejecución sin incorporar otro paquete.
- Recorrido de TXT a archivos reales probado en macOS ARM64: entrega, petición, ampliación tras reapertura, duplicado, cancelación, rechazo, no sobrescritura, error de destino, salida reservada recuperable y copia idéntica. Un error de etiqueta única revierte antes de crear el archivo. Las rutas no se persisten.
- Incidencia resuelta de pruebas: herencia fugaz de bloqueos al lanzar subprocesos junto a otras pruebas de base; se serializan esos casos sin debilitar el bloqueo de ejecución. Migraciones 1→3 y 2→3 comprobadas.
- Próximo paso: SL-06, adaptador Tauri con diálogos nativos, sesiones por modo y bloqueos, manteniendo las rutas fuera de IPC web. Pendientes: corte durante escrituras, disco lleno, auxiliares, Windows/Linux, controles de privacidad de UI, accesibilidad, empaquetado y participantes. Las versiones nativas señaladas en decisión 0005 siguen como límite abierto para distribución.

### 2026-12-21 · SL-06–10: escritorio y validación local

- Commit anterior: `5974fbe`, en `main`. Añadidos controlador Rust, Tauri, React, TypeScript, estilos locales, guía castellana, iconos propios, licencia Apache 2.0 y decisión 0008. Sin publicación de paquetes ni candidatura.
- `sh scripts/check.sh`, con Node 26.15.1: formato, tipos, siete pruebas UI, 38 pruebas Rust correctas, Clippy, compilación bloqueada, RustSec (490 paquetes) sin avisos, machete sin dependencias sobrantes, interoperabilidad independiente, npm audit sin vulnerabilidades y npm outdated sin actualizaciones. Una prueba cruzada queda ignorada localmente por requerir vectores de otros emisores; el workflow la ejecuta expresamente.
- `npm run tauri -- build --bundles app`: paquete macOS ARM64 correcto. Ensayo de producción con accesibilidad: abrir ejemplo, 03 visible, pedir 02, revisar fuente y autorizar solo 02; 01 permanece privado. No se observaron conexiones TCP/UDP del proceso durante el ensayo. El monitor nativo de energía/sesión inicia correctamente en una prueba ejecutada.
- Incidencias resueltas: variantes unitarias de serde admitían campos extra; se usan variantes vacías estructuradas. Cubierta de privacidad podía permanecer al regresar; notificación nativa de foco y regreso explícito. Se añade zoom nativo con permiso mínimo. Los cuerpos nuevos se resaltan por posición; duplicados no se vuelven a resaltar. Búsqueda y datos de importación se descartan al abandonar la revisión.
- Interoperabilidad nueva Rust → JOSE/SD-JWT de Identity Common TS ejecutada. Node y Rust se contrastaron con eol-cli; se emplean versiones estables y se excluyen Tauri 3/libc 1 alpha. Npm no ejecuta scripts de dependencias.
- Se prepara CI con runners oficiales macOS 26, Windows 2025 y Ubuntu 26.04, acciones fijadas por SHA, compilación de paquetes sin publicarlos y nueve parejas de lectura. Solo se trasladan vectores sintéticos entre jobs. Los resultados remotos todavía no se han obtenido en esta entrada.
- Pendientes: Windows/Linux ejecutados, ensayo de zoom/lector de pantalla completo, cortes reales durante escritura, disco lleno, inventario/avisos, dos reconstrucciones por plataforma y participantes. Se mantienen los límites nativos de decisión 0005 y no se recomienda usar conversaciones reales.

### 2026-12-21 · Cierre local de SL-04/05 y herramientas de SL-11

- Commits anteriores: `1be0376` y `90b5831`, publicados en `main`. Interoperabilidad nueva en los dos sentidos Rust ↔ Identity Common TS ejecutada con selección exacta y el mismo recibo.
- `sh scripts/check.sh`: formato, tipos, siete pruebas UI, pruebas Rust, Clippy, compilación bloqueada, audit 0.23.0, machete 0.10.1, intercambio, npm audit sin vulnerabilidades y npm outdated sin actualizaciones. Suite completa repetida con 39 pruebas Rust correctas y una prueba cruzada ignorada por requerir otros emisores; prueba específica de corte y Clippy también correctos.
- Nueva prueba ejecutada: terminación del proceso antes/después de confirmar SQLCipher, recuperación correcta, comprobación de integridad, base y diario sin marcador en claro; límite de páginas produce SQLITE_FULL sin perder la fila confirmada. No acredita pérdida eléctrica durante fsync ni un volumen físicamente lleno.
- Medición en memoria, diez muestras, Apple M5 Max con 128 GiB: TXT de 10 MiB/40.960 registros, mediana 78,18 ms y máximo 85,52 ms; verificación de 256 mensajes cortos, mediana 2,18 ms y máximo 2,40 ms. No corresponde al equipo de referencia 4 núcleos/8 GiB ni al tiempo de UI/E/S.
- Añadidas recetas de paquetes, inventario CycloneDX, avisos de revisiones oficiales, BUILD.md, reconstrucción en dos clones y decisión 0009. La revisión de redistribución sigue abierta.
- Bloqueo remoto observado: GitHub Actions rechazó los jobs antes del primer paso por pagos fallidos o límite de gasto (runs 50911228733 y 50911256871). No se modifica la facturación. Windows y las nueve parejas no pueden darse por ejecutados.
- Linux local: el primer intento llegó a Clippy y detectó un import solo válido para macOS/Windows; corregido, repetición en curso. El contenedor es ARM64, no acredita escritorio instalado ni Ubuntu 24.04 x64.
- Paquete macOS recompilado con inventario/avisos: 24,94 MiB. Ramas de DACL y MoveFileExW comprobadas con cargo check para x86_64-pc-windows-msvc en un módulo aislado; no acredita enlazado ni comportamiento Windows. Dependencias Rust directas contrastadas de nuevo con crates.io; windows-sys actualizado a 0.101.0.
- La repetición Linux abortó correctamente por bloqueo de resolución: coincidió con la actualización local del manifiesto antes del lockfile. La receta ahora archiva el commit y rechaza cambios tracked sin confirmar para evitar snapshots inconsistentes; no se elimina --locked.

### 2026-12-21 · Avisos y contraste

- Commit anterior `b803f94`, confirmado y subido a `main`. Inventario completado con componentes nativos, icono, avisos de proveedores de herramientas y licencia MPL/ISC de fuentes oficiales.
- `npm run inventory`: 432 componentes macOS, cero declaraciones o avisos faltantes detectados. JSON validado con jsonschema contra bom-1.6.schema.json del repositorio oficial CycloneDX; la web de esquemas devolvió 403 y se usó esa fuente primaria alternativa. No acredita revisión jurídica de SDK o redistribución.
- `npm run accessibility`: 19 pares CSS cumplen razón de texto ≥4,5:1, con autocomprobación negro/blanco. No sustituye renderizado, zoom ni lector de pantalla.
- Nueva inspección nativa bloqueada por la herramienta de interfaz (`cgWindowNotFound` al seleccionar la instancia); el proceso sigue en ejecución. Se conserva la evidencia anterior del ejemplo, sin declarar superado un nuevo ensayo visual o de zoom.
- En curso: dos clones limpios macOS del commit b803f94 y compilación/test/paquete Ubuntu 26.04 ARM64 del mismo snapshot. El resultado se añadirá al cerrar las ejecuciones, sin convertir un workflow preparado en evidencia remota.

- Resultado de reconstrucción macOS b803f94: dos clones independientes, ejecutable y manifiesto web idénticos byte a byte; informe local artifacts/rebuild.json. Los instaladores se evalúan aparte.
- Linux llegó a compilar el adaptador y detectó un requisito omitido de la receta: los recursos de inventario deben generarse antes de Clippy. Corregido el orden (inventario y contraste antes de Cargo). Esta ejecución no se registra como superada; se repite con el snapshot corregido y resolución bloqueada.

### 2026-12-21 · Evidencia conservada y control de procedencia

- Dos reconstrucciones macOS del commit b803f94 coinciden: ejecutable SHA-256 f3ae60fffc0fa95edcee176df146a5375f556b11c762c048cd3a59faf773c5f9. Informe sin rutas personales conservado en docs/evidence/macos-rebuild-b803f94.json; contraste en docs/evidence/contraste.json.
- Construidos localmente `.app` (24,99 MiB) y `.dmg` (8,11 MiB), sin distribución, Developer ID ni notarización. El empaquetado coincidió con cambios documentales en el árbol: se detecta una limitación del informe que solo miraba el estado al terminar.
- Corregida la receta para registrar también el estado inicial y la revisión final, marcar cambios y fallar si cambian durante la construcción. Ensayo aislado con CLI ficticia comprueba snapshot limpio, commit durante compilación y árbol con cambios. No confunde ese ensayo de receta con compilación de producto.
- Ubuntu 26.04 ARM64: Clippy y 38 pruebas Rust correctas (una prueba de intercambio ignorada por defecto), siete pruebas UI y 19 pares de contraste correctos. En curso el paquete Debian y dos reconstrucciones independientes en contenedores propios. Se detectan y añaden avisos oficiales de dlopen2; se excluye del inventario el binario opcional musl no instalado.

### 2026-12-21 · Verificación técnica de paquete macOS

- Commit anterior ebc724a publicado en main; paquete completo de esa revisión registra árbol limpio y revisión estable. El ejecutable dentro de la app coincide con el binario registrado.
- `codesign --verify --deep --strict` detecta que la firma del enlazador no sella recursos de la app. Se configura la firma ad hoc oficial de Tauri (identidad `-`) para comprobar el paquete completo sin certificados ni cuenta externa. No es firma de distribución ni notarización.
- Se incluyen los iconos de escritorio de forma explícita y se alinea el mínimo configurado con macOS 15 de la especificación, sin declarar probado ese sistema. Se repite construcción/verificación antes de cerrar este avance.
- 38 pruebas del núcleo/contratos Linux también pasan con los binarios ya compilados en un contenedor con `--network none`. Esto cubre núcleo y archivos; no la ventana ni instalación de escritorio.
- Resultado: la app sellada ad hoc supera `codesign --verify --deep --strict`; Info.plist y recursos quedan vinculados. Paquetes locales: app 23,89 MiB y DMG 8,01 MiB. Se incorpora esa verificación a la receta macOS para impedir que vuelva a pasar inadvertida. Prueba aislada de la receta y formato correctos.
- Linux 8d9c935: paquete Debian ARM64 de 10,78 MiB generado correctamente. Intercambio macOS→Linux y Linux→macOS ejecutados, además del contraste con TypeScript. Las cinco parejas que requieren Windows siguen sin ejecutarse; todavía se prepara el cierre de las dos parejas del mismo sistema.
- Precisión del ensayo macOS←Linux: el primer intento usaba ruta relativa y falló por cwd del crate. El comando compuesto terminaba con una copia correcta y se había interpretado demasiado pronto como éxito. Repetido con ruta absoluta: pasa. Se corrige también el env del workflow con github.workspace; los errores no se registran como pruebas superadas.

### 2026-12-21 · Zoom y cierre de parejas disponibles

- El paquete sellado vuelve a abrirse y la ventana se inspecciona mediante accesibilidad. Ejemplo 03 y huecos 01/02 correctos. Los intentos de atajos de zoom no mostraron cambio observable; no se registran como prueba al 200 %.
- Se añade acción explícita en cabecera para 200 %/100 % usando la API nativa ya autorizada, sin ampliar permisos ni incorporar dependencias. Ocho pruebas UI, tipos, producción web y 19 pares de contraste correctos, incluida ida/vuelta y fallo de zoom sin falsear el estado. Ensayo nativo de esa acción a continuación.
- Completadas las cuatro parejas de núcleo/archivos disponibles: macOS→macOS, macOS→Ubuntu ARM64, Ubuntu ARM64→macOS y Ubuntu ARM64→Ubuntu ARM64. Las pruebas de núcleo Linux y su pareja local también se ejecutan sin red de contenedor. No equivale al recorrido GUI de nueve escritorios instalados.

### 2026-12-21 · Acumulado del ejemplo y verificación final

- Ensayo nativo de 70b2fd2: activar el botón 200 %, recorrer con Tab/espacio, abrir el ejemplo, solicitar 02 y aprobar solo 02. Resultado ampliado legible, foco y desplazamiento correctos; AX conserva 01 privado, 02/03 visibles. El regreso al 100 % queda por comprobar al cerrar este ensayo. No equivale a lector de pantalla completo.
- La inspección detectó que el consentimiento ficticio mostraba únicamente la propuesta 02 y ocultaba el 03 ya autorizado. Prueba de aceptación añadida primero: falla por falta de 03. Se reutiliza source_preview(...).cumulative; la UI distingue Nuevo/Ya autorizado y resalta solo 02 al terminar. No cambia permisos ni formatos de intercambio.
- `sh scripts/check.sh` completo: 39 pruebas Rust correctas (una cruzada ignorada por defecto), nueve UI, formatos, tipos, Clippy, compilación bloqueada, audit 0.23.0 sin avisos sobre 490 dependencias, machete sin sobrantes, ida/vuelta TypeScript, npm audit sin vulnerabilidades y npm outdated sin actualizaciones.
- Dos reconstrucciones Linux ARM64 de 8d9c935: ejecutable y recursos web coinciden byte a byte; SHA-256 A/B 7138a80eb6b55fc14db5f7ee1cae1e0ef0b02935e6a8b5fa0a15d19d9034e192. El informe no acredita igualdad de instaladores ni revisiones posteriores.

### 2026-12-21 · Requisitos del selector Linux

- La inspección del deb construido mostraba solo libwebkit2gtk-4.1-0 y libgtk-3-0. RFD 0.18 activa xdg-portal por defecto: faltaba declarar el servicio y un proveedor FileChooser en el paquete. Se añaden xdg-desktop-portal y xdg-desktop-portal-gtk y se documentan D-Bus/logind. No se afirma probado un escritorio Linux por ello.
- Se comprobará el campo Depends del paquete reconstruido para confirmar que conserva las dependencias de Tauri y añade ambas del selector. El cambio no altera bibliotecas Rust, permisos o formato.
- Añadido native_seed para preparar almacenes vacíos del ensayo nativo sin interactuar con directorios ordinarios. Creación y reapertura de ambos modos ejecutadas, guardia de namespace y Clippy comprobados. Se preparará una app de ensayo con identificador, nombre y directorios aislados dentro de artifacts; no es una segunda aplicación de producto ni usa datos reales.
- Corrección del preparador: el primer intento no creó almacenes porque faltaba el directorio privado que exige Vault; el comando combinado dejó ver solo el éxito posterior de Clippy. Ahora crea un directorio nuevo 0700 (DACL del núcleo en Windows), exige ruta absoluta y no sustituye un directorio existente. Repetición: ambas bases creadas y reabiertas correctamente. Se conservan separados los resultados de cada comando.

### 2026-12-22 · Cierre de implementación y evaluación disponible

- Código de producto confirmado y subido hasta `8619ed3d3e41a85018864f4c09bcf75593860e78`. Los informes conservados identifican esa revisión; este cierre modifica documentación, evidencias y CI, no el código de esos binarios. AGENTS contiene la obligación de últimas versiones compatibles, EOL, audit y machete.
- `sh scripts/check.sh`, con Node 26.15.1/npm 11.21.3: 39 pruebas Rust y nueve UI correctas, formatos, tipos, Clippy, compilación bloqueada, autoprueba de empaquetado, 19 pares de contraste, RustSec sobre 490 paquetes sin avisos, machete sin dependencias sobrantes, interoperabilidad Rust ↔ TypeScript, npm audit sin vulnerabilidades y npm outdated sin actualizaciones. Una prueba cruzada está ignorada por defecto y se ejecutó expresamente con vectores disponibles.
- `npm run package -- --bundles app,dmg` y `npm run rebuild` en macOS: sello completo ad hoc verificado, árbol limpio/revisión estable y dos clones independientes con ejecutable/web idénticos. `sh scripts/linux-container.sh` y reconstrucción en el SDK local Ubuntu 26.04 ARM64: Clippy, 38 pruebas Rust, nueve UI, intercambio, deb y dos clones idénticos. Se conservan informes de ambos destinos en docs/evidence/*8619ed3* y huellas en REPRODUCIBILITY.md. No se afirma identidad de instaladores ni máquinas físicas distintas.
- Comprobados Depends real del deb (los dos portales, GTK y WebKit) y LICENSE/NOTICE/SBOM/avisos en ambos paquetes. Inventarios: 432 componentes macOS y 470 Linux, cero declaraciones/textos faltantes detectados; validación CycloneDX 1.6. Revisión de redistribución pendiente.
- Ensayo nativo release con nombre, identificador y directorio sintéticos propios: dos bases vacías, TXT ficticio, revisión, primera entrega solo 03, visor independiente, petición 02 y cierre real de la app. Tras reabrir, fuente y visor conservan expediente/petición; autorización acumulada muestra 02 nuevo y 03 previo, incorpora solo 02 y mantiene 01 privado. Repetir ampliación no cambia el expediente. Los tres archivos y sus huellas se verificaron también en Linux sin red mediante `interop_cross_platform -- --ignored --nocapture` y directorios absolutos.
- Cuatro parejas de núcleo/archivos disponibles comprobadas, incluidas las dos del mismo sistema. Linux ejecutó además sus binarios de pruebas con `docker run --network none`. No sustituye nueve escritorios instalados. Las cinco parejas con Windows continúan pendientes.
- Zoom nativo al 200 % y teclado comprobados en el ensayo anterior de 70b2fd2. Las comprobaciones GUI complementarias quedaron bloqueadas por `cgWindowNotFound`; no se declara su causa ni se acredita regreso nativo al 100 %, nuevo cotejo/denegación por GUI o suspensión física. El controlador y las llamadas de zoom sí se prueban automáticamente.
- CI añade dos reconstrucciones en workflow_dispatch y conserva informes siete días. Ubuntu 24.04 x64 es el destino Linux mínimo de la matriz; Ubuntu 26.04 ARM64 queda como evidencia local adicional. `actionlint .github/workflows/check.yml` (1.7.12, última versión publicada comprobada) y `git diff --check` correctos al cerrar el cambio.
- Bloqueo remoto confirmado: run 50914718946 no inició pasos por pagos fallidos/límite de gasto; run candidato 50919896922 tampoco ejecutó los jobs. No se cambia facturación. No hay certificados, prueba con cinco participantes, teléfonos ni equipos mínimos adicionales disponibles. SQLCipher/OpenSSL siguen sujetos a decisión 0005.
- Próximo paso para candidatura: habilitar recursos externos de CI/Windows y ejecutar el workflow manual; completar mínimos, lector/suspensión, exportaciones móviles ficticias, usabilidad y revisión nativa/licencias. Sin esos resultados no se recomienda usar conversaciones reales ni distribuir. No se publica la app ni se envía la candidatura.

### 2026-12-22 · Candidatura A: cotejo visible

- Plan de Marc leído; Actions y visibilidad del repositorio se posponen por instrucción expresa. Se mantiene el formato v1.
- Tres pruebas de aceptación fallaron primero por ausencia del resultado visible. La UI presenta los tres estados y el formulario fuera del desplegable; una discrepancia desactiva Abrir ampliación además de las peticiones. El motor y la referencia no cambian.
- Node 26.15.1: Prettier, tipos, build, 12 pruebas UI, contraste de 19 pares, npm audit y npm outdated correctos. Sin ensayo nuevo de lector nativo. Próximo avance: demo de discrepancias y recuento de exposición.

### 2026-12-22 · Candidatura B y exposición acumulada

- Demo: negativos con texto divulgado cambiado después de firmar y otro recibo válido, verificados por ViewerCase; snapshot comparado antes/después, mismo recibo y 01 privado. Denegar deja explicación local sin archivo; reinicio/salida descartan estado. El destinatario puede examinar los archivos reales autorizados del ensayo, sin la emisión completa.
- Informe calculado en Rust sobre la proyección acumulada del consentimiento; redondeo a dos decimales, límites y 256/3 comprobados. Se explicita que no mide anonimato ni recepción y que los datos del cuerpo se mantienen.
- sh scripts/check.sh correcto: 41 pruebas Rust, 14 UI en esa ejecución; dos pruebas de decisión añadidas después dejan 16 UI correctas. Clippy detectó inicialmente división comprobada manual y se corrigió con checked_div, sin exclusiones. Formato, tipos/build, contraste, audit sin avisos, machete, intercambio y npm audit/outdated correctos. Se repiten UI/tipos tras el control de regreso de foco. Próximo avance: verificador independiente y reconstrucciones robustas.

### 2026-12-22 · Recetas: aislamiento y evidencia de fallos

- rebuild fija HEAD y hace checkout explícito por clon; exige revisión inicial/final y árbol limpio. Cada target es absoluto y propio, sin metadatos heredados de un archivo de fuentes.
- Cinco escenarios sintéticos ejecutan la receta completa con sustituto del compilador: target heredado, diferencia de huellas, revisión incorrecta, proceso fallido e informe ausente. A/B y resumen se conservan también al fallar, sin reutilizar un informe B antiguo. No equivalen a compilar el producto.
- Se separan functional.sh y dependencies.sh; check.sh mantiene ambas etapas para compatibilidad con el workflow que Marc pospone. No se cambian permisos, facturación, visibilidad ni publicación.
- Autoprueba y sh scripts/check.sh correctos con Node fijado: 41 Rust, 16 UI, formatos, tipos/build, Clippy, intercambio, contraste, audit sin avisos, machete y npm audit/outdated. Reconstrucciones reales de la nueva candidata pendientes del cierre de los cambios de código.

### 2026-12-22 · SealedLines Verify

- Nuevo comando independiente de Rust/Tauri con jose 6.3.1, @sd-jwt/core 0.25.2, AJV 8.20.0 y jsonc-parser 3.3.1. Versiones nuevas contrastadas con el registro oficial npm. Instalación aislada con lockfile propio: diez dependencias, sin scripts de terceros.
- Ocho pruebas Node correctas en macOS y contenedor Linux ARM64 con --network none: contratos fijos intactos, caso nuevo efímero, ambas firmas, perfil firmado incorrecto, contexto/identificador, Unicode/duplicados/números/profundidad/límites y stdout de error sin contenido. El intercambio Rust↔TS comprueba ahora también las emisiones Rust nuevas con este módulo estricto.
- sh scripts/check.sh correcto: 41 Rust, 16 UI, ocho Verify, formato, tipos/build, Clippy, recetas, contraste e intercambio. RustSec sin avisos, machete sin sobrantes, ambos npm audit sin vulnerabilidades y outdated sin actualizaciones. Inventario macOS: 438 componentes, sin declaraciones/textos faltantes detectados.
- Alcance explícito: inicial y opcionalmente un par petición/ampliación; comprueba correspondencia sin convertir una solicitud aportada en petición local del visor. No persiste, no busca claves ni esquemas en red, no imprime cuerpos por defecto. Próximo avance: portada de usuario, capturas reales, guion y protocolo de estudio; Actions y publicación siguen pospuestos.

### 2026-12-22 · Portada, material de candidatura y verificación real

- Código confirmado hasta 51beb26. Portada reorganizada para usuarios: caso, ejemplo/guía, disponibilidad real, funcionamiento, amenazas, evaluación, estudio y compilación. Instrucciones internas en docs/DESARROLLO.md; documentos iniciales marcados históricos sin cambiar el contrato v1.
- Guion de 90 segundos, borrador de candidatura no enviado, protocolo de piloto de cinco y estudio de 15–20, plantilla TSV sin filas y estructura de paper. SUS castellano enlazado a publicación original; no se inventan mediciones, afiliaciones ni revisión externa. Recursos humanos y envío requieren coordinación de Marc.
- npm run package -- --bundles app,dmg y npm run rebuild correctos en macOS, commit 51beb26: app sellada ad hoc y dos clones limpios con ejecutable/web idénticos. Informes conservados sin rutas privadas. Compilación Linux nueva en curso; no se califica hasta recoger su resultado.
- UI nativa: app recompilada; la herramienta mostró inicio, falló al accionar un control con elementHasNoFrame, agotó una lectura y devolvió cgWindowNotFound al capturar. Se documenta el impedimento sin inferir causa; dos capturas y nuevo recorrido instalado pendientes. Sin fotos inventadas ni capturas del navegador.
- Consultas reales EOL y crates.io reconfirman Rust/Node mantenidos y las excepciones nativas de decisión 0005. Actions, visibilidad, facturación, permisos, releases y envíos siguen pospuestos por Marc. Se validan enlaces locales y diff antes de confirmar este avance.

### 2026-12-22 · Claridad de cobertura en portada

- La tabla de macOS identifica las revisiones ejecutadas, sin atribuir el ejemplo nativo anterior a 51beb26. La nueva prueba del cotejo exige una región accesible y que resultado/formulario no estén dentro de details; no se conforma con encontrar texto oculto.
- La recogida remota de informes ante fallos y su retención superior a siete días quedan enumeradas entre los cambios de Actions pospuestos. La receta local ya conserva fallos.
- Se ejecutan las 16 pruebas UI y formato tras estas aserciones; el código de producto no cambia y las reconstrucciones siguen ligadas a 51beb26.

### 2026-12-22 · Evidencia final del código candidato 51beb26

- Mac: 41 Rust, 16 UI y ocho Verify; Linux ARM64: 40 Rust y 16 UI. Las ocho Verify también pasaron en Linux con red deshabilitada. Formato, tipos/build, Clippy, auditorías y recetas comprobados según las entradas anteriores. Los contratos fijos de schemas y examples/interop no cambian frente a 13e4a8b.
- App/DMG y deb actuales registrados limpios en 51beb26. npm run rebuild en Mac y en SDK Linux aislado: dos clones reales por destino, targets independientes, misma revisión y ejecutable/web idénticos, coincidentes con los ejecutables previos a empaquetar. Informes conservados en docs/evidence más allá de la retención de Actions. No se compararon instaladores ni equipos físicos distintos.
- Paquetes contrastados con sus SHA-256, cuatro recursos legales y Depends del deb. Inventarios: 438 Mac/476 Linux, cero declaraciones/textos faltantes detectados; revisión jurídica y excepciones nativas abiertas.
- Cuatro parejas nuevas del verificador Rust pasaron; Linux con --network none y Cargo offline. El primer comando falló por expansión de la ruta del here-doc en el host; la repetición desde script con delimitador protegido pasó las dos parejas Linux. Las cinco parejas Windows siguen pendientes.
- Revisadas huellas, JSON, enlaces locales, ausencia de rutas personales/claves PEM en informes y git diff --check. Los cambios de documentación/pruebas posteriores no cambian el código de producto 51beb26 ni se adjudican a esos binarios.
- Pendientes externos concretos: herramienta UI para nuevas capturas/recorrido, lector/suspensión reales, equipos Windows/Ubuntu x64/macOS mínimo, móviles ficticios, participantes, vídeo y revisión independiente/licencias. Actions, repositorio público, releases y envíos continúan pospuestos por Marc. No se solicita ni se cambia facturación.

### 2026-12-23 · Limpieza del repositorio

- Por instrucción de Marc dejan de seguirse en Git, conservándose en local: `.gitignore`, `.cursor/`, `AGENTS.md`, `INICIO_CODEX.md`, `SPEC.md`, `SealedLines_SPEC.md`, el PDF de candidatura, `planning/`, `docs/CANDIDATURA.md`, `docs/ENTREGA.md`, `docs/DESARROLLO.md`, `docs/research/` y `docs/media/`. `.github/workflows` se mantiene. Este fichero ya no se publica.
- Enlaces corregidos en README, BUILD, docs/RESULTADOS y docs/DEMO. Commit `29baf68` subido a `main`; `git diff --check` correcto. No cambia código de producto: no se repitieron pruebas ni reconstrucciones.
- Los ficheros retirados siguen en el historial de Git; reescribirlo exigiría un push forzado y no se ha hecho. Un clon nuevo no trae `.gitignore`.
- Después, por instrucción de Marc, el historial de `main` se sustituye por un único commit `work` (`6503602`) con el mismo árbol que `29baf68`, subido con push forzado. Los commits citados en docs/evidence, REPRODUCIBILITY y RESULTADOS (`51beb26`, `8619ed3`, `b803f94`…) ya no existen en el repositorio remoto: sus huellas no pueden reproducirse desde esa revisión hasta repetir las reconstrucciones sobre `6503602`.

### 2026-12-23 · README con plantilla y licencia MIT

- Por instrucción de Marc: README reescrito en castellano con su plantilla (logo conservado) y licencia cambiada de Apache 2.0 a MIT en LICENSE, NOTICE, Cargo.toml, verify/package.json y su lockfile, scripts/inventory.mjs (icono), verify/README, BUILD y AGENTS. Historial de nuevo en un único commit `work` (`4b47c3d`), sin atribución, con push forzado.
- `sh scripts/functional.sh` correcto en macOS ARM64: 41 pruebas Rust (una cruzada ignorada), 16 UI, formato, tipos/build, Clippy e intercambio Rust ↔ TS. No se ejecutaron `scripts/dependencies.sh`, empaquetado, inventario ni reconstrucciones.
- Pendiente: regenerar inventario/paquetes (el SBOM y los paquetes conservados declaran Apache-2.0) y repetir reconstrucciones sobre la revisión actual; los informes de docs/evidence citan commits que ya no existen. Las insignias dinámicas de CI/estrellas/incidencias se omiten mientras el repositorio sea privado y Actions siga bloqueado.

### 2026-12-23 · Repositorio público, CI en seis destinos y releases por etiqueta

- Por instrucción expresa de Marc el repositorio pasa a público. Antes se revisó lo seguido en Git: sin rutas personales, correos ni claves.
- `check.yml`: matriz `ubuntu-latest`, `ubuntu-24.04-arm`, `windows-latest`, `windows-11-arm`, `macos-latest` y `macos-26-intel` (no hay etiqueta `-latest` para Linux ARM64, Windows ARM64 ni macOS Intel; etiquetas contrastadas con la documentación de GitHub el mismo día). Push limitado a `main`, límite de 60/120 minutos y `rustup toolchain install` explícito. Acciones fijadas por SHA en sus últimas versiones comprobadas.
- `release.yml` nuevo: etiqueta `vX.Y.Z` igual a la versión de `package.json` → seis compilaciones, `.deb`/NSIS/`.dmg` y `SHA256SUMS`, release creada con `gh`. No probado: no se ha subido ninguna etiqueta. `actionlint` correcto en ambos flujos. BUILD.md actualizado.
- Commit único `work` `9333e7c`. Con el repositorio público Actions ya inicia jobs: run 51296055615 en curso al cerrar esta entrada, resultado sin recoger. docs/RESULTADOS.md todavía describe el bloqueo de facturación; actualizar cuando haya resultado.

### 2026-12-23 · Registro y observabilidad (en curso)

- Encargo de Marc: sistema de registro de nivel producción, con commits descriptivos y sin push forzado (deja de aplicarse el commit único `work` durante este trabajo). Auditoría inicial: 1/10; el producto no tenía registro y las causas de los errores se perdían (`map_err(|_| …)`, `text()` en el controlador, `publish` descartando el fallo de escritura).
- Commit `59b0ff6` subido: crate `sealedlines-diagnostics` (tracing 0.1.45, tracing-subscriber 0.3.24, tracing-appender 0.2.6, time 0.3.55; versiones contrastadas con crates.io) y `code()` en Error/VaultError/AppError. Sin archivo salvo `SEALEDLINES_LOG_DIR`; lista cerrada de campos; valores de texto solo como identificadores cortos; límite de ráfaga; pánico sin mensaje. 11 pruebas correctas en macOS ARM64. Medición release en este equipo: 0 ns evento descartado, ~0,7 µs evento JSON, ~1,7 µs operación con cierre.
- En curso, sin confirmar: instrumentación de vault/app/privacy, controlador, protocolo/importación, adaptador Tauri + UI y verificador/scripts. Pendiente: documentación `docs/OBSERVABILIDAD.md`, decisión 0012, control completo y auditoría final.
- CI run 51296055615 (primera ejecución real, repositorio público): macOS ARM64 pasó la etapa funcional y falló en `npm outdated` por `@vitejs/plugin-react` 6.4.0; Windows ARM64 falló una prueba UI (`App.test.tsx:170`, acción `commit` no observada a tiempo). Los otros cuatro destinos se cancelaron por el push siguiente. Ambos fallos por corregir.
- Commits locales sin subir (se suben con la instrumentación del núcleo): `1517f11` plugin-react 6.4.0; `22fc4cc` adaptador Tauri + UI (`report_ui_error` con cuatro tipos fijos, límite de errores de render, cierre del almacén aunque el candado esté envenenado, reinicio síncrono de la selección al cambiar de pantalla como hipótesis del fallo de Windows ARM); `e822f6b` Verify con 21 códigos estables y scripts que conservan la causa; `788734b` pruebas de archivo/retención/pánico y medición; lockfile. Resultados comunicados por los agentes en macOS ARM64: `cargo test -p sealedlines` 9 correctas, UI 23 correctas, Verify 14 correctas, `npm run interop` correcto. No verificado: `app.exiting` en ejecución real, `start` de Linux, compilación Windows.
- Instrucción de Marc: corregir todo lo que falle en CI. Run 51298069305 (59b0ff6): cuatro jobs fallidos en `check.sh`, registros sin leer hasta que termine.
- Instrumentación del núcleo integrada y subida (`17aa5e1`): operación por acción con correlación en `Controller::dispatch`, 121 nombres de evento contrastados con el catálogo de `docs/OBSERVABILIDAD.md`. `sh scripts/check.sh` correcto en macOS ARM64: 67+4 pruebas del núcleo (una cruzada ignorada), 11 de diagnóstico, 9 del adaptador, 23 UI, 14 Verify, formato, tipos/build, Clippy, intercambio, contraste, RustSec sobre 497 paquetes sin avisos, machete sin sobrantes, npm audit/outdated limpios. Dos eventos duplicados entre capas rebajados a DEBUG (`vault.lock` del controlador y los resultados de `app.rs`).
- `npm run package -- --bundles app` correcto (24,59 MiB). Ensayo manual con ese paquete y `SEALEDLINES_LOG_DIR`: cierre ordenado mediante evento de salida, archivo con `log.initialized`, `app.started`, `session.monitor_ready`, `app.exiting`; directorio 0700; `environment=production`.
- Commit local sin subir: documentación (`docs/OBSERVABILIDAD.md`, decisión 0012, README). Run de CI 51301203086 (17aa5e1) en cola; pendiente leer fallos de Windows/Linux y auditoría final. La compilación cruzada a Windows no funciona desde macOS por OpenSSL integrado: los bloques `cfg(windows)` solo se comprueban en CI.
- Run 51298069305 (59b0ff6) leído: Linux x64, Linux ARM64 y macOS ARM64 superaron toda la etapa funcional (primera evidencia de Ubuntu x64) y fallaron solo en `cargo machete` por `tracing` aún sin usar en el núcleo, resuelto en `17aa5e1`. Windows x64 y ARM64 fallaron en `scripts/package.test.mjs`: `npm` es un `.cmd` y Node no lo ejecuta sin intérprete; corregido en `e3f3f5b` (hipótesis razonada, pendiente de confirmar en CI). Windows nunca ha llegado a compilar ni probar Rust.
- Subidos `c8124f7` (documentación) y `e3f3f5b`. Run 51302398093 en curso. Revisión independiente del cambio completo en curso (cambios de comportamiento en verificación, fugas en eventos, calidad). Auditoría final pendiente de ambos resultados.
- Revisión independiente de `9333e7c..HEAD`: sin cambios de comportamiento en verificación, emisión, almacén ni Verify (comprobación por comprobación). Defectos reales encontrados: (1) los eventos `tracing` de terceros (zbus en Linux) atravesaban la capa con mensajes interpolados; (2) `delivery.incorporated` al solo previsualizar; (3) `request.created`/`consent.decided` aunque se cancele el diálogo; (4) descartes sin aviso `log.suppressed`; (5) `ipc.controller_poisoned` una vez por segundo; (6) un fallo de integridad anotado tres veces; (7) el ejemplo ficticio genera avisos de seguridad con aspecto real; (8) fallos del archivo sin contar; (9) `app.start_failed` sin causa.
- Corregido en local, sin confirmar: capa de diagnóstico (solo acepta destinos `sealedlines*`, aviso de descartes al segundo siguiente desde cualquier punto y al cerrar, `health().dropped_lines`, no se cambian permisos de un directorio existente, valores con forma de UUID/32 hex redactados salvo `correlation_id`, identificadores de hasta 40 caracteres, módulo `testing` tras una feature). 15 pruebas de diagnóstico correctas. En curso por un agente: puntos 2, 3, 5, 6, 7 y 9 en núcleo y adaptador. Documentación por actualizar con estos cambios.
- Run 51302398093 (e3f3f5b): Linux x64/ARM64 y Windows x64/ARM64 fallan en `check.sh`; registros no legibles hasta que termine macOS Intel.
- Run 51302398093 leído (cancelado el job lento de macOS Intel para liberar registros): en Linux x64, Linux ARM64 y macOS ARM64 pasan todas las pruebas y auditorías; el único fallo era `npm --prefix verify outdated` con dependencias MISSING porque el flujo no instalaba `verify/node_modules`. En Windows x64/ARM64 el arreglo de npm funcionó y la compilación llega a OpenSSL, que no se configura con el perl de Git (falta Locale::Maketext::Simple).
- `8055949` (subido): `npm --prefix verify ci` en el flujo y Strawberry Perl vía `OPENSSL_SRC_PERL` en Windows, en check.yml y release.yml; `actionlint` correcto. Ese commit arrastró por error el renombrado de tres ficheros de prueba con contenido antiguo; corregido en `5989bad` (subido) con las correcciones de la capa, verificado antes en clon limpio: `cargo test --workspace --locked` (9 adaptador, 15 diagnóstico, 67+4 núcleo), Clippy, formato y machete correctos. Run 51308118015 en curso.
- Lección operativa: `git mv` deja el renombrado en el índice; un `git add` parcial posterior lo confirma con el contenido anterior. Comprobar `git status` antes de confirmar por partes.
- Documentación de la capa actualizada en local (sin confirmar). Sigue en curso el agente de eventos engañosos del núcleo/adaptador.
- Run 51308118015 (5989bad): jobs completos con éxito en `ubuntu-latest` (x64), `ubuntu-24.04-arm` y `macos-latest` (ARM64): control completo, auditorías y paquete. Primera evidencia de CI en verde para esos tres destinos. macOS Intel cancelado por lentitud (sin resultado). Windows x64/ARM64: superan UI, Verify (14), recetas e inventario (428/427 componentes, 3 declaraciones pendientes de revisión) y llegan por primera vez a compilar Rust; fallan en Clippy por una variable solo usada en Unix (`created`, crates/diagnostics/src/lib.rs). Corregido en `d68816b` (subido); run nuevo en curso.
- `4648aab` subido: correcciones de la revisión en núcleo y adaptador (previsualización sin «incorporada», sin «creada/decidida» al cancelar, un único ERROR por dato guardado dañado con `stored_scope`, `ipc.controller_poisoned` una vez, `app.start_failed` con `error_type`, rechazo de revelación sin tamaño, `exchange.opened` tras comprobar, `case.delete` solo con filas). Nuevo evento `delivery.previewed`; catálogo de 122 nombres contrastado con el código. `sh scripts/check.sh` correcto en macOS ARM64: 75+4 núcleo (una ignorada), 15 diagnóstico, 11 adaptador, 23 UI, 14 Verify, Clippy, formato, intercambio, RustSec (497) y machete limpios.
- Hallazgo de pruebas: con un único registro vivo, tracing-core cachea el interés de un punto de emisión según el hilo que lo estrena, y una prueba paralela sin captura podía desactivarlo (fallo intermitente de `log_256_positions_stay_quiet_at_info`). Se ancla un `NoSubscriber` permanente en `capture_lines` y en `TEST_LOCK`.
- Pendiente: resultado de CI del commit `4648aab` (Windows compila el registro por primera vez; macOS Intel sin resultado todavía) y auditoría final con tabla de dimensiones.

### 2026-12-23 · Inventario puntuado con sbom-tools

- Encargo de Marc: integrar https://github.com/sbom-tool/sbom-tools y alcanzar 100/A. Instalado `sbom-tools` 0.5.0 (publicada ese día; versión contrastada con crates.io). Punto de partida: 55,8/100 (F), no conforme (sin herramienta generadora, número de serie, proveedores, huellas ni grafo de dependencias).
- `scripts/inventory.mjs` reescrito con datos reales: proveedor = primer autor declarado o cuenta del repositorio; huellas = SHA-256 de `Cargo.lock` y SRI de `package-lock.json`; árbol de fuentes para componentes propios; dependencias desde `cargo metadata` y la resolución de `node_modules`; componentes Rust y Node con la huella de su ejecutable; `serialNumber` determinista por commit y destino; `metadata.tools`, `lifecycles`, `manufacturer`, `compositions` (incomplete) y referencias `security-contact`/`advisories`. `Cargo.toml` declara `authors` y `repository` en el workspace. SQLite pasa a la licencia SPDX `blessing`.
- Resultado en macOS ARM64, 446 componentes: 94,9/100 (A) en estándar; A en los siete perfiles (93,2–96,2); NTIA conforme. `npm run sbom` (scripts/sbom.sh) exige NTIA, sin incumplimientos y ≥90; nuevo job `sbom` en check.yml sobre el inventario de cada destino. SECURITY.md añadido. `sh scripts/check.sh` correcto tras el cambio. Commit `9c4ed5a` subido.
- El 100 exacto no es alcanzable con datos reales, comprobado en el código de sbom-tools 0.5.0: licencias con máximo 90 (60 cobertura + 30 SPDX), completitud pondera CPE por componente, procedencia reserva puntos a correo de contacto, firma JSF y citas (CycloneDX 1.7). Pendiente de decisión de Marc: publicar un correo de contacto (+0,6) y activar el informe privado de vulnerabilidades de GitHub, al que enlaza SECURITY.md y que hoy está desactivado.
- CI: run de `4648aab` mostró `windows-latest` fallando en `check.sh` y `ubuntu-24.04-arm` en verde; registros sin leer. Run de `9c4ed5a` en curso con vigilante.
- Decisiones de Marc aplicadas: activado el informe privado de vulnerabilidades de GitHub en el repositorio (comprobado `enabled: true`) y correo de contacto del proyecto `mriverolopez@gmail.com` en `Cargo.toml` (authors), SBOM (`metadata.authors`, `manufacturer.contact`) y SECURITY.md. Inventario macOS ARM64: 95,5/100 (A), NTIA conforme, procedencia 93,4. Commit `c488efd` subido; run de CI en curso. Fallo de `windows-latest` en `check.sh` del run de `4648aab` sin leer todavía.
- Run 51312560692 (cancelado a la fuerza para liberar registros): Windows falla en Clippy por `unused import: fs::File` en `crates/protocol/src/app.rs` (solo se usa fuera de Windows). Corregido en `7d0c82c` (subido): `std::fs::File::open` dentro del bloque `cfg(not(windows))`; formato, Clippy del núcleo y `cargo test -p sealedlines-protocol --lib app::` (6) correctos en macOS. Run de `7d0c82c` en curso con los seis destinos; sin confirmar todavía. Siguen sin resultado: Windows x64/ARM64 en verde, macOS Intel, jobs `cross-platform` y `sbom`, y la auditoría final del registro.

### 2026-12-23 · Funciones nuevas para el concurso

- Encargo de Marc: exportaciones reales de WhatsApp, intercambio por QR animados, borrado de pánico y frase de coacción, formato v2 con menos metadatos, otras fuentes (Telegram, Signal) e interfaz en inglés y en las lenguas cooficiales (catalán, valenciano, euskera, gallego, aranés). Commit y push en cada avance.
- Cuatro agentes en paralelo en worktrees aislados: importador (WhatsApp + Telegram/Signal), QR, pánico/coacción, formato v2. Los idiomas se hacen después de integrar esas ramas, para no traducir pantallas que cambian. `pending.md` (local, ignorado) guarda lo que falta frente a las bases.
- Run de `7d0c82c`: Linux x64, Linux ARM64 y macOS ARM64 en verde. Windows x64/ARM64 compilan y ejecutan las pruebas Rust por primera vez: 45 pasan, 30 fallan. Única causa real leída: `app::tests::log_read_rejections_carry_reason_kind_and_limit` esperaba `reason=not_regular` al leer un directorio y Windows lo rechaza al abrir (`open`); el resto son `PoisonError` de `TEST_LOCK` por arrastre. Corregido en `4a33687` (subido): la prueba acepta el paso propio de cada plataforma; el comportamiento del producto no cambia. Puede haber más fallos reales ocultos tras el arrastre. macOS Intel sin resultado (cancelado por lentitud).
- Integradas en `main` y subidas, con `sh scripts/check.sh` correcto en macOS ARM64 tras cada fusión: formato v2 (relleno señuelo de SD-JWT en cubos 16–256 y desplazamiento aleatorio; emisión por defecto sigue en v1 y el escritorio aún no la ofrece), importador (12 formatos de WhatsApp Android/iOS con muestras sintéticas, pregunta de orden día/mes, Telegram Desktop `result.json`; Signal fuera por no tener exportación oficial por chat), borrado de pánico y frase de coacción (registro de guarda SQLCipher, decisión 0014; no forense, ~30 ms de canal de tiempo medido), intercambio por códigos QR (tramas v1, `qrcode` 0.15.0 y `rqrr` 0.11.0, cámara solo con el lector abierto, decisión 0013). Estado final: 120 pruebas del núcleo (3 ignoradas), 13 del adaptador, 44 de interfaz.
- Sin verificar: cámara real en las tres plataformas, CSP con `getUserMedia`, compilación Linux de `camera::enable`/`webkit2gtk`, todo lo nuevo en Windows y Linux, exportaciones de teléfonos reales. Cada push cancela el run anterior de CI: el run de `4a33687` se canceló sin resultado de Windows.
- Nuevo objetivo de Marc: auditoría de clean code y clean architecture con nota 0–10 y refactorización hasta 10, con commit y push en cada avance. Los idiomas (en, ca, va, eu, gl, aranés) quedan pendientes y se harán sobre la interfaz ya refactorizada.
- Auditoría de clean code y clean architecture sobre `f002db2`: Rust 5 / 5,5; interfaz 3,5 / 5; `verify/` 7; `scripts/` 5. Criterios, estructura final y paquetes en `planning/REFACTOR.md`. Lanzados cuatro agentes en worktrees: interfaz PT0–PT3, `verify/`, `scripts/` y Rust WP0–WP2a.
- Refactor de `verify/` integrado y subido: 13 módulos (máx. 178 líneas, función más larga 31), `checkJs` estricto dentro del control (`npm --prefix verify run typecheck` en `scripts/functional.sh`), 19 pruebas, fuzz diferencial de 5.000 entradas sin discrepancias. Cambió la preparación de la prueba del CLI que copiaba dos archivos (ahora copia todos los módulos), no sus aserciones.
- Run 51324309419 (`f002db2`, con las cuatro funciones): Linux ARM64 en verde; Windows x64 compila todo lo nuevo y pasa 114 de 119 pruebas del núcleo. Único fallo real: `v19_v21_process_cut_encrypted_journal_and_full_database` lee con `std::fs::read` un archivo que el proceso hijo tiene bloqueado (error 33 de Windows); las otras cuatro son `PoisonError` por arrastre. Encargado al agente de Rust: omitir en Windows el archivo bloqueado y hacer que `TEST_LOCK` se recupere del envenenamiento. El resto de jobs se cancelaron por un push posterior.
- Refactor de `scripts/` integrado y subido: cada script con `main()` y un único punto de salida, `scripts/lib/{process,hash,walk}`, inventario en recogida/construcción/escritura sin estado global, 37 pruebas nuevas, SBOM idéntico byte a byte con revisión y fecha fijadas, 95,5/A. Después, corregido un fallo latente: `github:cuenta/repo` se tomaba por URL y el paquete (`assertion-error`) quedaba sin referencia `vcs`.
- Base de la interfaz integrada y subida (PT0–PT3): ESLint 9 + typescript-eslint en `lint/` con lockfile propio y TypeScript 6.0.3 (typescript-eslint no admite TS 7; decisión 0016), `tsconfig` estricto, `ui/src/ipc`, `state/`, `components/`, arnés único; 53 pruebas de interfaz. Quedan 36 avisos en `ui/src` (App.tsx, Codes.tsx y pruebas) y 41 en `verify/` y `scripts/`. Preparar el entorno exige ahora `npm --prefix lint ci`. Texto visible nuevo: «No hay códigos que mostrar.».
- Base Rust integrada y subida (WP0, WP1, WP2a): prueba dorada del JSON de `Action`/`View`, `[workspace.lints]` con C6 en `warn` y `scripts/clippy.sh`, `scripts/architecture.sh` (26 medidas en INCUMPLE), todas las pruebas fuera de producción, `lib.rs` solo con módulos y reexportaciones (`error`, `limits`, `line`, `metrics`, `document/*`). 163 pruebas listadas (157 de base + 6 doradas). Incluye el arreglo de Windows (archivo bloqueado en la prueba de corte) y la recuperación de `TEST_LOCK` envenenado, sin confirmar en CI.
- Lanzada la tanda paralela sobre `42b7016` (nueve agentes en worktrees): Rust WP2b emisor, WP2c visor, WP2d+2e importador y códigos, WP3 almacén, WP5a controlador, WP7 adaptador Tauri y diagnóstico; interfaz PT4+PT5+PT7+PT10 (pantallas, catálogo de textos, pruebas, lint a cero), PT6 estilos, y lint a cero en `verify/` y `scripts/`. Instrucciones comunes de Rust en el scratchpad (`brief/rust.md`). Después, en serie: WP2f, WP4, WP5b, WP6, WP8. Vigilante de CI sobre `42b7016`.
- Los nueve agentes se cortaron por el límite de gasto mensual de la organización (HTTP 429) con trabajo sin confirmar en sus worktrees; reanudados tras restablecerse el límite. Nada perdido.
- Run 51330761293 (`42b7016`): en verde `ubuntu-latest`, `ubuntu-24.04-arm` y `macos-latest`. Windows x64/ARM64 fallan en `npm run lint`: `tsconfigRootDir` salía de `URL.pathname` (`/D:/…`). Corregido con `fileURLToPath` en `lint/eslint.config.js` y subido. macOS Intel cancelado por lentitud, sin resultado. El arreglo de la prueba de corte en Windows sigue sin confirmar (el lint va antes).
- Integrados y subidos: WP2c visor (`viewer/{mod,verify,request,snapshot,stored}`, 0 avisos de Clippy en la zona, queda el `thread_local` aislado y dos `Instant::now`) y PT6 estilos (`ui/src/styles/{tokens,base,components,screens,index}.css`, 58 variables, CSS resultante idéntico con variables resueltas, `accessibility.json` idéntico). `sh scripts/check.sh` correcto en macOS ARM64.
- Integrados y subidos: WP2b emisor (`source/{mod,issue,consent,delivery,snapshot}`, `rand` 0.10.5 en lugar del muestreo propio, variantes `*_at(now)`), WP2d importador y WP2e códigos, WP7 adaptador Tauri (`main` 16 líneas, `setup`, `ipc`; sin `allow(dead_code)`) y diagnóstico, y lint a cero con tipos estrictos en `verify/` y `scripts/` (22 pruebas de Verify, 39 de scripts). `sh scripts/check.sh` correcto en macOS ARM64: 120 núcleo, 15 adaptador, 53 interfaz. `scripts/architecture.sh`: 22 medidas en INCUMPLE. Siguen en curso WP3 almacén, WP5a controlador y las pantallas de la interfaz. Los runs de CI de `6d23dda` se cancelaron por pushes posteriores: Windows sigue sin confirmar.
- Integrado y subido WP5a controlador: `desktop/{action,view,failure,session,controller}` y `handlers/{vault,import,source,viewer,codes,duress,demo}`; `handle` en dos tablas de despacho (40 y 57 líneas), un método por acción; `Controller` de 13 a 6 campos; reloj en una sola lectura (`session::now()`). Pruebas Rust correctas (120 núcleo, 15 adaptador).
- Integrado y subido WP3 almacén (`vault/{mod,error,open,schema,cases,outbox,lockfile}`, `privacy/{mod,unix,windows}`, errores tipados, error separado de su registro). `sh scripts/check.sh` correcto; `scripts/architecture.sh`: 20 medidas en INCUMPLE, un archivo > 400 líneas (`app.rs`), ninguna función de producción > 60. Lanzada la fase en serie (WP2f + WP4 + WP5b).
- Integrada y subida la interfaz (PT4, PT5, PT7, PT10): `screens/` con una pantalla por archivo, `i18n/` con catálogo `es` y los siete idiomas previstos sin traducir, `lib/rules.ts`, prueba de contrato contra la dorada del núcleo, cobertura con umbral 90/85 (real 98,1/93,7), ESLint sin avisos en todo el repositorio; `App.tsx` 53 líneas; 120 pruebas. Dependencias de desarrollo nuevas: `eslint-plugin-react` 7.37.5 (en `lint/`) y `@vitest/coverage-v8` 5.1.2. El flujo de CI deja de cancelar la ejecución en curso al subir (`cancel-in-progress: false`).
- Corregido y subido: `ExposureReport` recibe el nivel de su título (`h2` en el ejemplo ficticio, `h3` en la revisión) con el mismo aspecto (`.exposure-title`); `expectAccessible` ya no admite excepciones; prueba de arranque de `main.tsx`. 122 pruebas de interfaz, lint sin avisos, contraste igual (19 pares).
- Integrada y subida la fase en serie (WP2f, WP4, WP5b): dominio sin `thread_local` ni reloj (cronómetro único en `metrics.rs`, `Origin::{External,Stored}`), `Operation` y versiones de formato definidas una vez, `app/` con puertos `CaseStore`, `StoreGate`, `ExchangeFiles`, `Clock`, `store/` con adaptadores (`VaultGate`, `DiskFiles`, `SystemClock`), `Controller::new(Adapters)` sin reloj ni `std::fs`, seis pruebas nuevas con dobles en memoria. `sh scripts/check.sh` correcto: 126 núcleo (3 ignoradas), 15 adaptador, 122 interfaz. `scripts/architecture.sh`: 8 medidas en INCUMPLE. Lanzado WP6 + WP8.
- **Run 51365580131 (`49bd226`): los seis destinos nativos en verde por primera vez** — `ubuntu-latest`, `ubuntu-24.04-arm`, `windows-latest`, `windows-11-arm`, `macos-latest`, `macos-26-intel` — con control completo, auditorías y paquete, y el job `sbom` en verde sobre los seis inventarios. Incluye las cuatro funciones nuevas y la refactorización hasta WP3/WP5a. Confirmados en Windows el arreglo de la prueba de corte y el de ESLint. El job `cross-platform` (primera vez que se ejecuta) falla en los seis: la prueba `interop_cross_platform` exigía tres emisores y la matriz entrega seis; corregido a seis y subido. Pendiente de confirmar en el siguiente run.
- Integrado y subido WP6 + WP8: crates `sealedlines-app`, `sealedlines-store`, `sealedlines-desktop` extraídos; lints de C6 en `deny`; `#![forbid(unsafe_code)]` en dominio, aplicación y presentación; dos únicos `#[expect]` con razón y prueba; `scripts/clippy.sh` eliminado (Clippy literal); `scripts/architecture.sh --enforce` dentro del control con 0 medidas incumplidas; decisión 0018. `sh scripts/check.sh` correcto en macOS ARM64: 173 pruebas Rust listadas, 122 de interfaz, 22 de Verify, 39 de scripts; SBOM 466 componentes, 95,5/A. Siguiente: ampliar el contrato IPC para quitar las reglas duplicadas de la interfaz y auditoría final independiente.
- Integrado y subido «la proyección decide» (decisión 0019): las once reglas que la interfaz repetía llegan decididas (`has_next`, `rows[].invisible`, `rows[].lines`, `case.can_exchange`, `case.cancellable`/`reactivable`, `case.previous`/`requestable`, `limits`, `case.operation_kinds`, `help`, `demo.authorized`/`proposed`), `ui/src/lib/rules.ts` eliminado, lint y prueba que impiden que vuelvan, `comparison` y otros cinco campos tipados como enum en Rust. Cambios de comportamiento: el dominio exige petición pendiente para cancelar y cancelada para reactivar; el controlador rechaza abrir intercambio o lector con el expediente en discrepancia; «Ver como destinatario» siempre activo y el rechazo del núcleo dice qué revisar (texto nuevo «Revisa la etiqueta del destinatario y elige al menos un mensaje»). `sh scripts/check.sh` correcto: 183 pruebas Rust listadas, 122 de interfaz, arquitectura 0 incumplimientos. Lanzada la auditoría final independiente.
- **Auditoría independiente n.º 2 sobre `d6991ad`**: Rust arquitectura 7,6 y código 8,0; interfaz 8,8 y 9,1; `verify/` 9,4; `scripts/` 9,0. No es un 10. Hallazgos en `planning/AUDITORIA-2-RUST.md` (11 defectos y falsos negativos del script) y `planning/AUDITORIA-2-JS.md` (16 defectos). Lección: `scripts/architecture.sh` con 0 incumplimientos certifica la forma, no la separación de responsabilidades. Lanzada la ronda 2 con tres agentes (Rust; interfaz; `verify/` y `scripts/`). Después, en serie: ampliar la proyección para los hallazgos 2–6 de la interfaz, y auditoría n.º 3.
- CI: run 51375189830 (`4fc18dc`) en verde en Linux x64/ARM64, macOS ARM64/Intel y `sbom`; Windows x64 y ARM64 fallan en pruebas de interfaz distintas en cada runner (1 y 3 de 122: consultas `getBy*` sin esperar al render en máquinas lentas). El run de `d6991ad` repite el fallo en Windows. Encargado al agente de interfaz de la ronda 2: esperar el estado con `findBy*`, arnés que resuelva al pintar y `asyncUtilTimeout` holgado. El ensayo `cross-platform` corregido sigue sin confirmar (se omite cuando falla un nativo).
- Integrado y subido R2-JS: `verify/` y `scripts/` con `noUncheckedIndexedAccess` y `exactOptionalPropertyTypes` (0 errores, pruebas incluidas en la comprobación de tipos), sin `any` declarados, `scripts/lib/{json,platform}.mjs`, `package.mjs` rechaza una plataforma sin paquete habitual, `byCodeUnit` devuelve 0 para iguales, `lint/outdated.mjs` con `main()` y pruebas dentro del control. SBOM y demás salidas idénticas byte a byte; 95,5/A. 74 pruebas de Node. Queda anotado: `JSON.parse` de los archivos de Rust en `scripts/interop.mjs` sigue con `any` implícito.
- Integrado y subido R2-UI: avisos locales que sobreviven al sondeo, estados traducidos por catálogo, plurales y `Intl.ListFormat`, mapa exhaustivo de rutas, foco al `h1` al cambiar de pantalla, un `h1` por pantalla, accesibilidad sobre el documento completo, fronteras de carpetas y globales de red/almacenamiento prohibidos por lint, escucha de `vault-status`. Pruebas de interfaz 122 → 174, cobertura 99,3 % / 96,3 %. Pruebas inestables de Windows: `show()` asíncrono, cambios por `vault-status` en vez de esperar al sondeo, plazos de 5 s/20 s; 30 de 30 ejecuciones ralentizadas en verde en local, sin confirmar en CI. Textos que cambian: plurales («1 de 1 mensaje», «Posición: 02.», «02 y 03», «línea 1»).
- Incidente: el agente de interfaz, al parar su propio bucle de pruebas con `pkill` por patrón, pudo matar un binario de prueba de OTRA sesión (proyecto CipherRun, bucle de 50 ejecuciones `--test-threads=32 http::`); esa medición puede tener un fallo falso y conviene repetirla.
- CI run 51397437976 (`ae9235e`, tras R2-JS): Linux x64/ARM64 en verde; fallan `macos-latest` (primera vez) y `windows-latest`; causa sin leer hasta que termine el run. Pendiente de diagnosticar.
- Integrado y subido R2-Rust (decisión 0020): casos de uso `app::session` y `app::cases`, puertos `Cases` y `Outbox` mínimos y tipados, `Envelope` como único lector del sobre, `app` sin `serde_json` ni `base64`, `Origin::log_rejected`, constantes del formato definidas una vez, enums en lugar de booleanos posicionales, `vault` privado, azar concentrado en `protocol/src/entropy.rs` y `desktop/src/ids.rs`, 18 lints en `deny` (con `missing_docs` e indexado), `scripts/architecture.sh` con 79 medidas (0 incumplen) que ejecuta las pruebas. 202 pruebas Rust; 26 de 46 del controlador en memoria. Cambios observables: tramo sin confirmación da `IMP_REVIEW` (antes `UI_CONFIRMATION`), fallo interno de emisión `PROTO_INTERNAL`, cinco eventos pasan al componente `app`, `case.delete` pierde `confirmed`. `sh scripts/check.sh` correcto en `main`. Lanzado R2-Contrato (hallazgos 2–6 de la interfaz + restos: despacho sin rama muerta, política de frases en `app`, pruebas en memoria, F01 inestable).

### 2026-12-23 — Diagnóstico de la CI 51397437976 (`ae9235e`)

- `macos-latest`: `App.test.tsx` V22 «Unable to find role="checkbox"»; `windows-latest`: `ImportScreen.test.tsx` F01. Ambos son consultas sin espera en pruebas de interfaz, sobre código anterior a R2-UI (122 pruebas).
- V22 ya usa `findBy` en `main` (`3c4a8f6`); F01 está en el paquete R2-Contrato.
- Pendiente: confirmar con la ejecución 51410663936 y con la que siga a la integración de R2-Contrato.

### 2026-12-23 — Paquete «primer premio» lanzado (petición de Marc)

Agentes en paralelo, cada uno en su worktree desde `3c4a8f6`:
- Idiomas: en, ca, ca-valencia, eu, gl, oc-aranes (decisión 0021).
- Verificador HTML autocontenido sobre `verify/` (decisión 0022).
- Verificador Android solo lectura (decisión 0023; si no es sólido, solo decisión).
- Documentación: `docs/CASO.md`, CANDIDATURA, RESULTADOS/REPRODUCIBILITY al día, guion de prueba con usuarios, verificación manual; correo de fase 1 en `candidatura-fase1.md` (ignorado por Git, sin enviar).
- Sigue en curso R2-Contrato. Tras integrarlo: formato v2 por defecto en el escritorio (choca con el contrato IPC, por eso espera).
- Después: pruebas de extremo a extremo hechas por mí en la aplicación real (macOS), primera release por etiqueta con `SHA256SUMS` cuando la CI esté verde, y tercera auditoría de clean code.
- Marc pidió expresamente: correo en .md fuera de GitHub; commit y push en cada avance; que las pruebas las haga yo también.

### 2026-12-23 — R2-Contrato integrado

- Merge en `main` con `sh scripts/check.sh` en 0 (229 pruebas Rust, 182 de interfaz, arquitectura 0 incumplimientos) y push.
- Decisión 0021 (hechos del núcleo y un solo despacho). El agente de idiomas pasa a usar 0024.
- Reservas del agente: `docs/OBSERVABILIDAD.md` no refleja que `vault.create_rejected`/`open_rejected` por política pasan al componente `app`; `BLANK_VIEW` con límites a cero; campos `invisible` y `stage` ya sin lector; `JSON.parse` sin guarda en `scripts/inventory.mjs` y `scripts/rebuild.mjs`. Entran en la tercera auditoría.
- Lanzado: formato v2 por defecto en el escritorio.

### 2026-12-23 — CI Windows: la medida de arquitectura usaba rutas de plataforma

- Ejecución de `3c4a8f6`: Linux, macOS (ARM e Intel) y `sbom` en verde; los dos Windows fallan con «Medidas que incumplen: 3» (C3 azar, C6 unsafe, C10 dorada).
- Causa: `scripts/architecture.sh` construía las listas con `node:path` (barras invertidas en Windows), así que los filtros `^crates/...` quedaban vacíos y casi todas las medidas pasaban en vacío; además cargo imprime `Running tests\ipc_golden.rs`.
- Arreglo (sin subir aún, verificándose en local): `node:path/posix` y patrones `tests[/\\]`.
- Hallazgo: en Windows la medida no medía nada; tras el arreglo puede destapar incumplimientos reales allí.

### 2026-12-23 — Integrados: verificador HTML, siete idiomas y documentación de candidatura

- `main` en `e0f3c0b`, `sh scripts/check.sh` en 0 (248 pruebas de interfaz, 229 Rust, arquitectura 0). Subido.
- Verificador `sealedlines-verify.html` (decisión 0022): `npm run build:verify-html`; sin QR con cámara (necesitaría descodificador incrustado). Sin probar en Safari, Windows, Linux ni móvil real.
- Idiomas (decisión 0024): en, ca, ca-valencia, eu, gl, oc-aranes. La preferencia no se guarda (dura la sesión). Sin revisar por hablantes; euskera y aranés los más dudosos.
- Docs: `docs/CASO.md`, `docs/CANDIDATURA.md` (versión pública nueva; el borrador interno anterior está en `planning/CANDIDATURA-borrador-interno.md`), `RESULTADOS.md`/`REPRODUCIBILITY.md` al día, `docs/PRUEBA-USUARIOS.md`, `docs/VERIFICACION-MANUAL.md`.
- Correo de fase 1: `candidatura-fase1.md` (ignorado por Git, sin enviar). Dirección `contest2027@cryptografree.org` descodificada de la web: comprobar en el navegador antes de enviar.
- Arreglo propio: `scripts/package.mjs` juzgaba «árbol sucio» contando archivos sin seguimiento; en un clon limpio (el repo no publica `.gitignore`) `npm run package` y `release.yml` habrían fallado. Ahora solo cuentan los seguidos.
- Arreglo propio: `scripts/architecture.sh` con rutas POSIX (Windows).
- Pendiente: agentes Android y formato v2; CI en verde en los seis; pruebas mías de extremo a extremo; release; tercera auditoría.

### 2026-12-23 — Formato v2 por defecto en el escritorio, integrado

- Merge en `main`, `sh scripts/check.sh` en 0, subido. Decisión 0025.
- Expedientes nuevos en v2 (cubos 16–256, relleno, desplazamiento aleatorio); los v1 siguen en v1. Sin cambio de esquema. El ejemplo ficticio también pasa a v2 (decisión del agente).
- La fuente ve ahora posiciones del recibo (p. ej. 06, 07, 08). Un lector anterior a v2 rechaza las entregas nuevas.
- Coste: tramo pequeño pasa de 1,4 KiB / 8 códigos QR a 2,7 KiB / 15; tramo de 129–256 mensajes son 155 códigos aunque se revele uno.
- Retraducida `demo.filesNote` en los seis idiomas (mía, sin revisar).
- Pendiente: agente Android; CI; pruebas mías de extremo a extremo; release; tercera auditoría.

### 2026-12-23 — Android integrado y pruebas de extremo a extremo hechas por mí (macOS ARM64)

- `main` con `sh scripts/check.sh` en 0 (249 pruebas de interfaz, arquitectura 0). Subido. Decisión 0023: `crates/mobile` (JNI sobre `sealedlines-protocol`) + `mobile/android` (Java, solo permiso CAMERA). `sh scripts/android.sh`. Verificado en emulador API 35; sin teléfono real.
- **Prueba real** con `npm run package` (exit 0, `SealedLines.app`) lanzado con `HOME` aislado en el scratchpad y manejado con control de pantalla:
  - arranca en el idioma del sistema (inglés), selector con los siete idiomas, cambio a euskera en caliente: bien;
  - crear almacén fuente, importar `examples/whatsapp/android.txt`, tramo 2–4, tres confirmaciones, etiqueta, compartir mensaje 02, vista de destinatario (16 posiciones, posición 11), guardar: bien;
  - el archivo (2,7 KB) lo valida `verify/cli.mjs` como formato 2;
  - modo lector: crear almacén, abrir la entrega, «Save and show messages», firma comprobada: bien;
  - borrado de pánico de ambos almacenes: vuelve al inicio y no queda ningún archivo en el directorio de datos;
  - el registro de la aplicación no contiene texto de mensajes, etiqueta ni frase.
- Hallazgos de la prueba:
  - corregido: porcentaje «66,67%» con coma en inglés;
  - sin corregir: aviso «Almacén bloqueado. Los borradores se han descartado» en el primer arranque sin almacén; los campos del tramo empiezan en 1–1 aunque el registro 1 sea una barrera; en la vista previa la columna «Total tras autorizar» muestra solo el tramo (10–12) y «Solo esta salida» las 16 posiciones; el diálogo de guardar propone la carpeta del archivo importado;
  - no probado: petición y ampliación por la ventana, QR con cámara, frase de coacción, verificador HTML con este archivo en un navegador.
- Había una instancia de SealedLines abierta desde el 22-dic 08:03 (PID 62052) que no lancé yo: no se tocó salvo un clic en «Volver a esta vista».
- Siguiente: esperar la CI completa del último commit; release por etiqueta; tercera auditoría.

### 2026-12-23 — Tercera auditoría independiente (sobre `8acb5ca4`) y ronda 3 lanzada

- Notas: Rust arquitectura 7,5 / código 7,5; interfaz 7; verify 7,5; scripts 6; Android 5,5. Informes en `planning/AUDITORIA-3-RUST.md` y `planning/AUDITORIA-3-JS.md`. Lo nuevo (idiomas, página, Android, v2) bajó las notas respecto a la segunda auditoría.
- Defectos reales destacados: veredicto antiguo bajo archivo nuevo en la página (`verify/web/app.mjs`); fuga de cámara y resultado atrasado en Android; avisos que no cambian de idioma y etiqueta de usuario «traducida»; `accept_delivery` siempre `Applied`; `create` del almacén a medias bloquea el modo; error de E/S del bloqueo presentado como «abierto en otra sesión»; control de `examples/` sin efecto en CI (clon superficial).
- Ronda 3, cinco agentes en worktrees desde `8acb5ca4`: R3-UI (hallazgos JS 1–9 + Rust 5, mensajes como clave + argumentos, decisión 0026, y cuatro defectos de mi prueba real), R3-Verify (10–15, página en siete idiomas), R3-Scripts (16–21, `architecture.sh` a módulos, manifiesto SHA-256), R3-Android (22–28, JUnit, siete idiomas), R3-Rust-A (Rust 1–4, 9, 11, 14, 15, 17–21, 23, 24; decisión 0027).
- Pendiente de lanzar tras integrar R3-UI: R3-Rust-B (Rust 6, 7, 8, 10, 12, 13, 16 resto, 22, 25), todo en `crates/desktop`.
- Después: cuarta auditoría. Release cuando la CI esté verde.

### 2026-12-23 — R3-Verify integrado; `verify/node_modules` fuera de Git

- Merge en `main`, `sh scripts/check.sh` en 0, subido. Hallazgos JS 10–15 resueltos: estado explícito con generación (`verify/web/session.mjs`), `createVerifier(validators)` con núcleo sin Node ni DOM, una sola `diagnosis`, página en siete idiomas (unos 246 KiB), `readDocument`, `npm --prefix verify test` con todo (43 pruebas). Probado en Chrome 159 y Firefox 162 sin interfaz desde `file://`.
- Incidente: `verify/node_modules` (1492 archivos de terceros) entró en el repo público en el commit `7c87681a` (un agente sin `.gitignore` en su worktree). Retirado del índice con un commit normal; sigue en el historial (no se reescribe: regla de no forzar push). Sin secretos ni datos de Marc.
- En curso: R3-UI, R3-Scripts, R3-Android, R3-Rust-A.

### 2026-12-23 — R3-Scripts integrado

- Merge en `main`, `sh scripts/check.sh` en 0, subido. Hallazgos JS 16–21: medida en `scripts/architecture.mjs` + `scripts/architecture/` (78 pruebas con árboles sintéticos), manifiesto `scripts/architecture/contracts.sha256` (49 archivos; `npm run contracts`, `-- --add` para casos nuevos), umbrales sustituidos por invariantes, `npm run check` = `sh scripts/check.sh`, `sh scripts/version.sh <herramienta>` como fuente única, Android bloqueante en `.github/workflows/android.yml` (llamado por check y release).
- Decisión renumerada a 0028 (la 0026 es de R3-UI, la 0027 de R3-Rust-A).
- Sin verificar: ningún workflow ejecutado con estos cambios; Windows real.
- `docs/DESARROLLO.md` es local (no seguido): pendiente de anotar ahí que `npm run check` invoca `scripts/check.sh`.
- En curso: R3-UI, R3-Android, R3-Rust-A. Después R3-Rust-B y cuarta auditoría.

### 2026-12-23 — R3-UI integrado; R3-Rust-A devuelto para fusionar `main` y seguir con desktop

- R3-UI en `main` (`11ea8050`), `sh scripts/check.sh` en 0 (262 pruebas de interfaz, arquitectura 0), subido. Decisión 0026: el núcleo envía `Notice`/`Refusal` como clave + argumentos; `ui/src/screens/coreText.ts` único redactor; catálogos de solo datos; `ui/src/i18n/core.ts` y la prueba que raspaba Rust, borrados. Corregidos los cuatro defectos de mi prueba real (aviso de bloqueo sin almacén, tramo 1–1, columnas de la vista previa, carpeta del diálogo de guardar).
- Cambios de contrato IPC: `View.message` → `View.notice`; `View.error` es `Refusal`; `cases[].label` anulable + `short_id`; `exposure.private_hundredths`; `import.bounds` anulable.
- R3-Rust-A terminó (7 commits, decisión 0027) pero su fusión choca con 0026 en 10 archivos: fusión abortada y agente reanudado para fusionar `main` en su rama, dar clave a `Error::Draft` y `AppError::LabelTaken`, y continuar con los hallazgos de desktop (6, 7, 8, 10, 12, 13, 16, 22, 25 y el cabo del 1). Decisión 0029 si cambia capas.
- En curso además: R3-Android. Sin abrir aún la ventana real tras estos cambios.

### 2026-12-24 — R3-Rust (A y B) integrado

- Merge en `main`, `sh scripts/check.sh` en 0 (304 pruebas Rust, 262 de interfaz, arquitectura 0), subido. Decisiones 0027 y 0029.
- Resueltos Rust 1–24 salvo el 25 parcial: quedan pruebas de varias conductas en importador y almacén (`imp01_imp02…`, `v03_v05_v19…`) y archivos de prueba grandes sin partir (`ipc_golden.rs` 828, `desktop/src/tests/mod.rs` 578, `viewer/tests.rs` 485, `duress/tests.rs` 468, `panic_duress.rs` 446, `diagnostics/flow.rs` ~420).
- Contrato IPC: retirados `exposure.dates_shared`, `exposure.names_shared`, `demo.stage`, `rows[].first_line/last_line/invisible`.
- Pendiente: R3-Android; rematar el 25; abrir la ventana real con todo integrado; cuarta auditoría; CI; release.

### 2026-12-24 — CI: primera ejecución con los seis nativos, sbom y ensayo cruzado en verde

- Ejecución 51442342195 (`6d79dbb`): `native` ×6, `sbom` y `cross-platform` ×6 en verde. Confirma el arreglo de rutas de la medida en Windows y el de los seis emisores.
- Falló solo `android` (entonces no bloqueante): el ejecutor define `ANDROID_NDK_HOME` con el NDK 27 y `scripts/android.sh` lo prefería al 30 recién instalado. Corregido: manda `$sdk/ndk/<versión fijada>` si existe. Probado en local con `ANDROID_NDK_HOME` falso. Falta verlo en CI (ahora el trabajo es bloqueante).

### 2026-12-24 — R3-Android integrado

- Merge en `main`; `sh scripts/check.sh` en 0 y `sh scripts/android.sh --lint` en 0 (99 pruebas JUnit, Lint limpio, solo permiso CAMERA). Subido.
- Hallazgos JS 22–28: `CameraLifecycle`, `Presenter` con identificador de petición, `MainActivity` 179 líneas, 99 JUnit + 21 en dispositivo + 23 Rust en `crates/mobile`, `verification-metadata.xml` (217 componentes), «atrás» por API de plataforma, siete idiomas (`values-b+ca+Latn+valencia`, `values-oc`) y selector propio (API 33+). `crates/mobile` envía códigos, no texto.
- Choque semántico al integrar con R3-Rust: `Error::Draft` no estaba en el contrato del móvil. Añadido `PROTO_DRAFT` a `codes.txt`, `Texts.java` y los siete `strings.xml` (texto de `review_draft` del escritorio). Quitado el `assertEquals(24, …)` de `TextsTest` (recuento fijo).
- Verificado por el agente en emuladores API 33, 35 y 37. Sin teléfono real; Android 10–12 sin ejecutar; `verification-metadata.xml` sin probar en Linux (riesgo para el trabajo `android` de CI, ahora bloqueante).
- En curso: R3-Pruebas (hallazgo Rust 25). Después: ventana real, cuarta auditoría, CI, release.
- 2026-12-24: prueba en ventana real con la ronda 3 NO hecha: no hubo respuesta a la petición de control de pantalla. Paquete compila (npm run package exit 0).

### 2026-12-24 — R3-Pruebas integrado; ronda 3 completa; cuarta auditoría lanzada

- Merge en `main`, `sh scripts/check.sh` en 0 («Pruebas Rust en verde: 850», arquitectura 0), subido. Hallazgo Rust 25: 304 → 850 pruebas de una conducta, archivos por tema, dorada partida en tres, sin perder aserciones (comparación de multiconjunto, 17 retoques textuales explicados).
- Cabo conocido: `crates/diagnostics/tests/sealedlines_burst.rs` conserva un `sleep` de 1100 ms porque `layer.rs` usa `Instant::now()` sin reloj inyectable. Va a la ronda 4.
- Riesgo: las pruebas de corte de proceso del almacén leen ahora de forma bloqueante (sin plazo); solo ejecutadas en macOS.
- Cuarta auditoría lanzada con dos auditores independientes (Rust; interfaz/verify/scripts/Android) → `planning/AUDITORIA-4-*.md`.
- CI pendiente del último commit (Android ya bloqueante).

### 2026-12-24 — Cuarta auditoría (JS/Android, sobre `77c13490`) y ronda 4 lanzada

- Notas: interfaz arquitectura 7,5 / código 7; verify 8,5; scripts y flujos 6,5; Android 8. Informe: `planning/AUDITORIA-4-JS.md`. Falta el informe de Rust.
- Defectos reproducidos: se pierde el error/ayuda de una acción en curso al llegar un `status` (useController/usePrivacy); lo escrito en un expediente aparece en otro (useForms); no se puede vaciar un campo del tramo. Riesgo real: `release.yml` publicaría con una etiqueta sobre un commit en rojo y la página se construye sin `npm --prefix verify ci`. Android: `Report.java` salta líneas ilegibles y sigue `VERIFIED`.
- Ronda 4 (worktrees desde `77c13490`): R4-UI (1–10, decisión 0030), R4-Verify (11–15), R4-Scripts (16–21, decisión 0031, no ejecuta workflows), R4-Android (22–25).
- La release NO debe lanzarse hasta integrar R4-Scripts (hallazgo 16).

### 2026-12-24 — Cuarta auditoría, Rust (sobre `77c13490`)

- Notas: arquitectura 8 / código 7,5 (tercera: 7,5 / 7,5). Informe: `planning/AUDITORIA-4-RUST.md`. Clippy limpio y 850 pruebas en verde.
- Bloquean: ampliación de expediente no guardado → `VAULT_OPEN` en vez de `UnknownReceipt`; borrar sin confirmar → `VAULT_WRITE`; error de coacción con código equivocado; la referencia se recorta en el móvil y no en el escritorio; `Display` en castellano sin uso; política de sesión en la presentación; campo sin lector en `viewer/verify.rs`; reloj, azar y QR dentro del dominio; puertos que mezclan modos; eventos duplicados; `sleep` y reloj real en pruebas.
- Lanzado R4-Rust (hallazgos 1–23, decisión 0032; fusiona `main` antes de terminar). Ronda 4 con cinco agentes en curso.

### 2026-12-24 — R4-Verify integrado

- Merge en `main` (`69c3eb3d`), `sh scripts/check.sh` en 0, subido. Hallazgos JS-4 11–15: `isVerdict` exhaustivo por tipo, mostrar/ocultar en `web/session.mjs`, `lstat` antes de abrir (queda ventana lstat→open en Windows, documentada), paridad de dependencias raíz/verify en `verify/test/dependencies.mjs`, `verify/files.mjs` compartido por CLI y página. Pruebas de verify 43 → 54. CLI idéntica en 24 invocaciones.
- Sin verificar: página en navegador real tras el cambio; Windows.
- En curso: R4-UI, R4-Scripts, R4-Android, R4-Rust.

### 2026-12-24 — R4-Scripts integrado

- Merge en `main`, `sh scripts/check.sh` en 0, subido. Decisión 0031. La medida de arquitectura pasa a 11 filas sobre `cargo metadata` (lista exacta de dependencias por crate en `scripts/architecture/dependencies.mjs`), objetivos de prueba y manifiesto de contratos; sin regex sobre Rust ni umbrales. `release.yml` llama a `check.yml` (`workflow_call`) y `publish` depende de check + build + verify-html; `SHA256SUMS` con 7 archivos. Acciones compuestas `.github/actions/{node,rust}`. `npm run outdated` (`SEALEDLINES_OUTDATED=report` en CI; `dependencies.yml` semanal en estricto). `android.sh` compila `androidTest`; `sealedlines.buildTools=36.0.0`.
- Sin vigilancia automática tras quitar las regex (propuestas pasadas a R4-Rust): `clippy.toml` por crate con `disallowed-*`, `clippy::allow_attributes*` en `deny`, `match` exhaustivo de `Action`/`Screen` en la dorada. A R4-Android: `buildToolsVersion` fijado.
- Ningún workflow ejecutado aún con estos cambios. `docs/RESULTADOS.md` dice «19 pares CSS»: ahora 101 + 29 + 29 (pendiente).

### 2026-12-24 — CI del commit `08e1ea7`

- Linux ×2, macOS ×2, `sbom` y `android` en verde (primera vez con Android bloqueante y el NDK fijado). Windows ×2 fallan en la medida ANTIGUA: «Objetivos de prueba que no ejecutan ninguna prueba: sealedlines_diagnostics (src/lib.rs)». Esa medida ya no existe en `main` (decisión 0031). Pendiente de confirmar con la ejecución de `c80a6f8`.
- Ojo para la ronda siguiente: las pruebas unitarias de `crates/diagnostics` no se ejecutan en Windows (habrá un `cfg`): comprobar si es intencionado.

### 2026-12-24 — R4-UI y R4-Android integrados

- Merge de ambos en `main`; `sh scripts/check.sh` en 0 y `sh scripts/android.sh --lint` en 0. Subido.
- R4-UI (decisión 0030): `ui/src/state/exchanges.ts` (orígenes person/stream/probe; el rechazo y su ayuda sobreviven al sondeo — el defecto era peor de lo descrito: cualquier rechazo desaparecía al segundo), formularios con sujeto, tramo como texto, `import.query` y `preview.authorized` en la proyección, doradas JSON compartidas en `crates/desktop/tests/golden/`, `filter` obligatorio en `import`/`choose_exchange` (la interfaz envía el nombre del filtro traducido), «MiB», accesibilidad. 304 pruebas de interfaz.
- R4-Android: `Fields.java` lectura estricta, `MOBILE_UNREADABLE`, proveedor ajeno que falla, referencia + cotejo en `ViewState`, `PreviewGeometry` con orientación real, 220 JUnit + 58 en dispositivo (API 35 y 37), `buildToolsVersion` fijado.
- Cabo: los literales JSON de las doradas siguen duplicados en las pruebas Rust porque la medida antigua los buscaba ahí; esa medida ya no existe → se pueden quitar (pasar a R4-Rust o a la ronda siguiente).
- Cambio visible: la etiqueta del destinatario y el tramo ya no duran hasta el bloqueo; se vacían al salir de su pantalla.
- En curso: R4-Rust. Después: quinta auditoría.

### 2026-12-24 — R4-Rust integrado; ronda 4 completa

- Merge en `main`; `sh scripts/check.sh` en 0 y `sh scripts/android.sh --lint` en 0. Subido. Decisión 0032. 888 pruebas Rust.
- Resueltos Rust-4 1–23: `UnknownReceipt` para expediente ausente, `UI_CONFIRMATION`, códigos `DURESS_*`, `compare_receipt` normaliza y devuelve `Comparison`, `Display` = código, `crates/app/src/policy.rs` (inactividad y vigencia con `Clock`), `VerifiedInitial`, puerto `Entropy` + `store::SystemEntropy`, crate nuevo `crates/qr` tras `CodeDrawer`/`CodeReader`, `CaseStore` partido (`CaseIndex`, `SourceStore`, `ViewerStore`; `Vault<M: Side>`), un evento por hecho, `DiagnosticsLayer::with_clock` (sin `sleep`).
- Garantías de compilador: `clippy.toml` por capa con `disallowed-*` (negados fuera de pruebas; segunda pasada de clippy `--lib` en `functional.sh`), `allow_attributes*` en `deny`, `match` exhaustivo en doradas con `tests/golden/*.json` como única copia.
- Revisado por mí: la identidad de la sesión de importación es ahora SHA-256 del archivo; es un campo privado comparado solo en memoria (`transcript/range.rs`), no se persiste, registra ni intercambia.
- Contrato: `monitor_unavailable` pasa a motivo de vista (`UI_MONITOR`); nuevo `confirm_delete`; fuera `demo_prepare`.
- Sin verificar: `cfg(windows)`/`cfg(linux)` sin compilar en local (lo dirá la CI); ventana real.
- Siguiente: quinta auditoría.
- 2026-12-24 02:08: quinta auditoría lanzada (dos auditores) sobre `cf2bda5b` → `planning/AUDITORIA-5-*.md`.

### 2026-12-24 — Quinta auditoría (JS/Android, sobre `cf2bda5b`) y ronda 5 lanzada

- Notas: interfaz arquitectura **10**; interfaz código 8,5; verify 9; scripts y flujos 9; Android 9. Informe: `planning/AUDITORIA-5-JS.md`. Falta Rust.
- H1 grave (privacidad, reproducido): `usePrivacy.ts` levanta la cubierta con la ventana sin foco si llega `blur`/`privacy-cover` mientras `refresh()` está pendiente. H2 pila en `verify/document.mjs` (E_INTERNAL en vez de E_JSON). H3 `outdated` sin registro termina en 0. H4 versión solo cotejada con `package.json`. H5 `architecture.sh` redundante. H6 Android conserva texto revelado en vistas ocultas al volver al inicio. H7 pruebas en dispositivo solo compiladas.
- Ronda 5: R5-UI (H1 + opcionales), R5-JS (H2–H5, H7), R5-Android (H6).

### 2026-12-24 — Quinta auditoría, Rust (sobre `cf2bda5b`)

- Notas: arquitectura 9,5 / código 8. Informe: `planning/AUDITORIA-5-RUST.md`. Sin incumplimientos de dependencias ni del dominio.
- Bloquean, los cuatro reproducidos: (1) con el lector QR abierto, si falla la relectura del almacén no se ejecutan Bloquear, Inicio ni Pánico; (2) en macOS no se puede exportar a un volumen exFAT (`persist_noclobber` → `Unsupported`); (3) `set_date_order` asigna antes de validar; (4) `destroy_store` con archivo de bloqueo no regular deja el almacén intacto.
- Lanzado R5-Rust (1–13 + opcionales recomendados). Ronda 5 con cuatro agentes en curso.

### 2026-12-24 — R5-UI integrado

- Merge en `main` (`ceb6f723`), `sh scripts/check.sh` en 0, subido. 321 pruebas de interfaz.
- H1 corregido: la respuesta del núcleo solo descubre si no hubo otra cobertura y `document.hasFocus()`; cubrir y bloquear con `flushSync`. Además: cualquier cobertura cierra los diálogos; el diálogo de pánico se abre con la vista cubierta (antes quedaba inalcanzable si el núcleo no respondía).
- Contrato aditivo: `cases.can_import`, `case.can_share_again`. Etiqueta recortada por puntos de código; cámara `ended`; zoom sin peticiones cruzadas.
- Sin verificar: ventana real (que `document.hasFocus()` sea cierto al llegar `privacy-focus` en WebKit/WebView2/WebKitGTK; si no, el fallo es seguro: sigue cubierta).
- Pendiente menor: `ImportScreen` deduce de `date_order` que no se puede preparar tramo (proyectar `can_prepare`).
- En curso: R5-JS, R5-Android, R5-Rust.
- CI 51475308833 (`6585168`): todo en verde con la medida nueva, Android bloqueante y flujo llamado desde check.

### 2026-12-24 — R5-JS integrado

- Merge en `main`; `sh scripts/check.sh` en 0 y `sh scripts/android.sh --lint` en 0. Subido.
- El agente no confirmó `scripts/versions.mjs` ni su prueba (quedaron sin seguir en su worktree, tapados por el ruido de `node_modules/`); recuperados a mano en un commit aparte. Lección: tras fusionar, mirar `git status` del worktree filtrando el ruido antes de borrarlo.
- H2: Verify acota el anidamiento sin recursión y coincide con Rust (12 se lee, 13 se rechaza; antes JS contaba el escalar). H3: `outdated` sin registro falla (o avisa en `--report`). H4: `npm run versions [-- --tag]` coteja package.json, lockfiles, tauri.conf, 8 Cargo.toml y `versionName`; trabajo `version` en release. H5: `architecture.sh` borrado. H7: `sh scripts/android.sh --device` y trabajo `device` bloqueante en `android.yml` (emulador API 35 x86_64 con cámara emulada) — nunca ejecutado en un ejecutor: riesgo de bloquear la CI.
- Opcionales hechos: soltar archivos en casillas de la página, página sin JS, `test()` en package/rebuild, la release compara el HTML publicado byte a byte.
- En curso: R5-Android, R5-Rust.

### 2026-12-24 — R5-Android y R5-Rust integrados; ronda 5 completa

- Merge de ambos en `main`; `sh scripts/check.sh` en 0 y `sh scripts/android.sh --lint` en 0. Subido. Decisión 0033. 927 pruebas Rust, 224 JUnit, 66 en dispositivo.
- R5-Android: `ReportView.clear()` al salir del veredicto; hallazgo nuevo y más grave: el autorrelleno aumentado del sistema recibía la estructura de la pantalla con el texto revelado → `getSystemService` devuelve `null` para el gestor de autorrelleno + `importantForAutofill="noExcludeDescendants"`; contador de peticiones por sesión del núcleo (un `onDestroy` atrasado vaciaba el núcleo de la actividad siguiente). El veredicto se conserva en segundo plano a propósito (para cotejar por otro canal). 4 fallos de `ScanScreenTest` en API 33 preexistentes, sin investigar. Formateador de Java no añadido (exige JDK 21).
- R5-Rust: el lector guarda la pantalla que tapa (cerrar no lee el almacén); con el candado envenenado solo pasan acciones protectoras; exportación con `create_new` ante `Unsupported` (verificado en imagen exFAT); `set_date_order` valida antes; `destroy_store` solo se detiene por `Locked`; `CLOCK_SLACK` 5 s; claves `no_range` → `no_draft`, fuera `demo_no_request`/`demo_no_delivery`.
- Sin verificar: todo `cfg(windows)` de esta ronda (`TokenUserBuffer`, `LockRefusal::Unrestricted`, rama Windows de `files.rs`) → CI. La interfaz sigue recibiendo `privacy-lock` cada segundo sin monitor de energía (sin comprobar su efecto en `ui/`). `docs/RESULTADOS.md` cita 220 JVM / 58 dispositivo (ahora 224 / 66).
- Siguiente: sexta auditoría.
- 2026-12-24 03:14: sexta auditoría lanzada (dos auditores) sobre `3aef1678` → `planning/AUDITORIA-6-*.md`.

### 2026-12-24 — Sexta auditoría (JS/Android, sobre `3aef1678`) y ronda 6 lanzada

- Notas: interfaz 9,5; **verify 10**; scripts y flujos 9,5; Android 9,5. Informe: `planning/AUDITORIA-6-JS.md`. Falta Rust.
- Bloquean: (1) `exchanges.ts` `holds()` acepta una respuesta `person` anterior tras aplicarse una posterior → contenido repintado tras «Bloquear» (reproducido en el modelo); (2) `functional.sh` construye la página y no la prueba; (3) Android trata un permiso cancelado como denegado. Menores: reentrega de `ACTION_VIEW` desde Recientes; control de pruebas en dispositivo en `sed`/`awk`.
- Ronda 6: R6-UI, R6-JS, R6-Android (incluye investigar los 4 fallos de `ScanScreenTest` en API 33).

### 2026-12-24 — Sexta auditoría, Rust (sobre `3aef1678`)

- Notas: arquitectura 9,5 / código 8,5. Informe: `planning/AUDITORIA-6-RUST.md`. Clippy limpio, 927 pruebas, prueba exFAT real superada.
- Bloquean: (1) «Exportar otra vez» siempre se ofrece y falla tras el diálogo (reproducido); (2) etiqueta repetida detectada tras el diálogo de guardar, y su «cancelar» borra importación y borrador (reproducido); (3) Windows: el `.slines` exportado conserva `FILE_ATTRIBUTE_TEMPORARY` (leído, no ejecutado; OneDrive no sincroniza); (4) Linux: bloquear pantalla en GNOME/KDE no emite `Lock`, solo `LockedHint` → el almacén puede seguir abierto (razonado, no reproducido).
- Lanzado R6-Rust (1–10 + opcionales 11–17: ejemplo ficticio traducido, cancelar vuelve al expediente; decisión 0034). Ronda 6 con cuatro agentes.
- Para Marc: el hallazgo 4 necesita prueba en un Linux real con GNOME.

### 2026-12-24 — R6-UI integrado

- Merge en `main` (`9c1c5a7d`), `sh scripts/check.sh` en 0, subido. 336 pruebas de interfaz.
- `exchanges.ts`: `claim()` atiende en orden de petición; `lock`/`panic`/`home` invalidan lo anterior al pedirse y retiran la vista con `flushSync` (`WITHDRAWN_VIEW`). Propiedad sobre 816 carreras en `ui/src/state/ordering.test.tsx`. `aria-describedby` en botones repetidos por fila. Corregidos además: señal de actividad reenviada con la vista retirada; fallo de copiar anunciado en otra pantalla.
- Decisión 0030 enmendada por mí con la regla nueva.
- En curso: R6-JS, R6-Android, R6-Rust.

### 2026-12-24 — R6-JS integrado

- Merge en `main`; `sh scripts/check.sh` en 0 y `sh scripts/android.sh --lint` en 0. Subido.
- El control prueba la página que construye (`SEALEDLINES_VERIFY_HTML`), una sola vez. `scripts/android/results.mjs` (12 pruebas) sustituye al `sed`/`awk`. `scripts/shellcheck.sh` (0.12.0) + `actionlint` 1.7.12 en trabajo `recipes` de `check.yml`, con huellas en `scripts/tools.properties`. `publish` exige etiqueta en `main` y usa `environment: release` (los revisores se activan en GitHub; ver `BUILD.md`). Verify: `--receipt-id` no toma una opción como valor; la página oculta lo revelado en `pagehide`.
- Sin verificar: ningún workflow ejecutado con estos cambios (trabajo `recipes`, `device`, release).
- En curso: R6-Android, R6-Rust.

### 2026-12-24 — R6-Android integrado

- Merge en `main` (conflicto de `BUILD.md` resuelto a mano), `sh scripts/check.sh` en 0 y `sh scripts/android.sh --lint` en 0. Subido.
- Permiso de cámara interrumpido (0 resultados) ya no cambia nada (orden real comprobado en emulador: `onNewIntent` → resultado vacío → `onResume`); no se reabre `ACTION_VIEW` desde Recientes; filtros de «Abrir con» (ojo: la aplicación aparece ahora para cualquier `application/octet-stream`); `MainActivity.open` solo lee `content:`; `CameraProbe` distingue cámara emulada rota de fallo de la aplicación (los 4 fallos de API 33 eran de `virtualscene` en esa imagen, no de la aplicación). 79 pruebas en dispositivo en API 33 y 35.
- En curso: R6-Rust. Después: séptima auditoría.

### 2026-12-24 — R6-Rust integrado; ronda 6 completa

- Merge en `main`; `sh scripts/check.sh` en 0 y `sh scripts/android.sh --lint` en 0. Subido. Decisión 0034. 957 pruebas Rust. El agente pasó además `sh scripts/linux-container.sh` (Ubuntu en Docker) en 0.
- Hallazgos Rust-6 1–10 y opcionales 11, 14–17: `case.retryable`; etiqueta repetida rechazada en `preview_initial`; regla «rechazar antes de preguntar»; acción `cancel_preview`; Windows `SetFileAttributesW(NORMAL)` antes de mover y lectura sin seguir enlaces; Linux sigue `LockedHint`; Windows no revoca por cargador; controlador envenenado = bloqueo; ejemplo ficticio traducido (acción `demo` exige `label`, `other_label`, `texts`: no aditivo).
- Verificación de plataforma: `files.rs` compilado y probado para Windows en copia aislada y bajo Wine (la prueba del atributo no discrimina en Wine → solo la CI de Windows confirma el hallazgo 3). Linux compilado y probado en contenedor. Sin verificar: GNOME/KDE reales, Windows real.
- No hechos (justificados en 0034): unificar `OpenStore`/`AnyStore`; puerto de códigos por parámetro en el móvil.
- Siguiente: séptima auditoría.
- 2026-12-24 04:12: séptima auditoría lanzada (dos auditores) sobre `9196a1ed` → `planning/AUDITORIA-7-*.md`.

### 2026-12-24 — CI de `3aef167` (ronda 5): fallos sin diagnosticar

- Ejecución 51489550590: fallan `native (windows-latest)`, `native (windows-11-arm)` y `android / device`; macOS Intel aún en curso, así que los registros no están disponibles (ni por `gh run view --log-failed` ni por la API de trabajos).
- Sospecha (sin confirmar): código `cfg(windows)` de la ronda 5 (`TokenUserBuffer`, `LockRefusal::Unrestricted`, rama Windows de `files.rs`) y primera ejecución del emulador en un ejecutor.
- `main` lleva encima los cambios de Windows de la ronda 6: corregir sobre el estado actual. Próximo paso: leer los registros al terminar la ejecución y arreglar; después mirar la ejecución de `9196a1e`.

### 2026-12-24 — Séptima auditoría (sobre `9196a1ed`) y ronda 7 lanzada

- JS/Android: interfaz arquitectura 10 / código 9; verify 10 / 10; scripts y flujos 9; Android 10 / 9. Informe `planning/AUDITORIA-7-JS.md` (cobertura declarada incompleta en algunos módulos).
- Rust: arquitectura 10 / código 8. Informe `planning/AUDITORIA-7-RUST.md`. El auditor NO leyó a fondo `protocol`, `qr`, `diagnostics`, parte de `app`, almacén cifrado de `store`, vistas de `desktop`, `mobile/session`: la octava auditoría de Rust debe repartirse en dos auditores por crates para cubrirlo todo.
- Bloquean: texto revelado con controles bidireccionales pintado en crudo en escritorio y Android (la página y la CLI sí escapan); Perl de Windows sin versión en CI; Linux `GetSessionByPID` puede impedir abrir cualquier almacén en GNOME/KDE (razonado, no reproducido); `delete`/`share_again`/`retry` consultan expediente antes de exigir sesión.
- Ronda 7: R7-Texto (segmentos del núcleo en escritorio y móvil, decisión 0035), R7-Scripts (Perl fijado, huellas, y DIAGNÓSTICO de la CI 51489550590), R7-Rust (hallazgos 1–5 + opcionales, decisión 0036).
- Para Marc: Linux real con GNOME y KDE es imprescindible antes de publicar binarios de Linux.

### 2026-12-24 — R7-Scripts integrado y CI 51489550590 diagnosticada

- Merge en `main`; `sh scripts/check.sh` en 0 y `sh scripts/android.sh --lint` en 0. Subido.
- Diagnóstico de la CI de `3aef167`:
  - Windows ×2: NO era código Rust. Dos pruebas de `scripts/outdated.test.mjs` comparaban stderr exacto y Node 26 añade el aviso DEP0190 al lanzar `npm` con `shell: true` y argumentos aparte. Arreglado con `npmCommand` en `scripts/lib/process.mjs` (sin ejecutar en Windows real).
  - `android / device`: 66 pruebas, 2 fallos por una carrera de la prueba, no de la aplicación: tras una prueba de giro la pantalla sigue en horizontal, la actividad se recrea y `Device.start` espera a la instancia destruida (`mobile/android/app/src/androidTest/.../Device.java`). Pasado al agente R7-Texto.
- Strawberry Perl fijado (5.42.3.2) en `scripts/tools.properties`, aunque los dos ejecutores ya lo traen y hoy se usa el de la imagen (se registra la versión). `linux-container.sh` con huellas de rustup-init y Node. `shellcheck.sh` analiza los `run` de las acciones compuestas. La página de Verify avisa si se sueltan varios archivos.
- Sin vigilancia automática de las versiones de `tools.properties` que no son npm (documentado en 0031).

### 2026-12-24 — R7-Texto: entregado a medias, SIN integrar

- Rama `worktree-agent-ac1a432b3ef5f5a1d` (último commit propio `1e0a2568`): segmentos del núcleo (`crates/protocol/src/shown.rs`, `contracts/shown-text.json`), `Line.alias`/`Line.text` como `Segment[]` en escritorio e informe móvil (cambio incompatible), `Segments.tsx`, `Segment.java`/`Shown.java`, diálogo de coacción, portapapeles sensible, decisión 0035.
- Pendiente antes de fusionar: (1) su subagente `a09d0f8565082a9ed` sigue arreglando la carrera de giro en `mobile/android/app/src/androidTest/**` con emulador en el puerto 5586 — esperar su informe y comprobar que paró y borró el AVD; (2) `git merge main` en la rama; (3) repetir `check.sh` y `android.sh --lint`; (4) comprobar archivos sin seguimiento.
- Sin resolver en esa rama: el código señalado se escribe `U+202E` en escritorio/Android y `\u202e` en Verify (unificar); `ImportRow` sigue pintando el cuerpo en crudo.

### 2026-12-24 — R7-Texto: segunda entrega, aún SIN integrar

- Hecho y confirmado en la rama: forma única `U+202E` en los cuatro verificadores (`verify/display.mjs` → `shown`, `verify/report.mjs`; cambio de salida de la CLI) y revisión de importación por segmentos (`ReviewRow.header/label/text` como `Segment[]`, fuera `.marked` y la clave `review.invisible`). Commits `cd927294`, `cb86cb44`, `4ed02488`, `3aa69a83`.
- Sigue abierto: arreglo de giro sin commit (`Device.java`, `MainActivityTest.java`), subagente `a09d0f8565082a9ed` ejecutando en `emulator-5586` (AVD `sl_giro_ac1a432b`, qemu PID 11069); falta `git merge main`, dos flecos de docs (0022 línea 13 `\uXXXX`; 0035 sección 2) y los controles finales.
- Efecto visible a valorar: cabeceras de exportaciones reales con U+200E/U+200F muestran `[U+200E]` al principio de cada registro (ruido); el núcleo podría recortar esas marcas de la cabecera.
- Plan: esperar a que termine el subagente; si el agente no cierra, cerrarlo yo (confirmar giro, parar emulador por consola, merge, controles).

### 2026-12-24 — R7-Texto integrado (cerrado por mí)

- Merge en `main` (`a62e057f`), `sh scripts/check.sh` en 0 (y `android.sh --lint` en 0 sobre la rama ya fusionada con main). Subido. Decisión 0035.
- Texto y alias revelados por segmentos del núcleo en escritorio, informe móvil y revisión de importación; forma única `U+202E` en los cuatro verificadores (cambio de salida de la CLI de Verify); `contracts/shown-text.json` compartido. Diálogo de coacción con confirmación; portapapeles sensible en Android.
- Pruebas en dispositivo: `Device.start` espera a la `MainActivity` vigente y `close` a que el giro asiente. 7 pasadas seguidas en verde con animaciones a 0 (83 pruebas). Una caída suelta (`signal 9`) coincidió con una ejecución mía en paralelo sobre el mismo emulador: no lanzar pruebas en un emulador que usa un subagente.
- Ruido conocido: cabeceras de exportaciones reales con U+200E/U+200F muestran `[U+200E]` en cada registro; valorar que el núcleo las recorte de la cabecera.
- En curso: R7-Rust. Después: octava auditoría (Rust repartida en dos auditores).

## 2026-12-24 — R7-Rust integrada en local y fallos de CI de `a62e057f`

- CI 51504839087 (`a62e057f`): 9 de 11 en verde (Windows ×2 ya pasan). Fallos:
  - `native (macos-26-intel)`: `ImportScreen.test.tsx` F01 recibía `ficticioo`; la prueba preparaba `state.view` antes de teclear. Corregida (se prepara con el texto ya escrito).
  - `android / device`: 6 de 84 fallan, todas las que necesitan foco de ventana o tecla Atrás (`sendKeyDownUpSync`, `hasWindowFocus`). Hipótesis sin confirmar: diálogo del sistema encima en el emulador lento. `scripts/android.sh --device` ahora emite `CLOSE_SYSTEM_DIALOGS` y escribe `mCurrentFocus` antes de las pruebas y tras un fallo.
- Commit `45ac1c9d` con ambos arreglos; merge `bc395779` de `worktree-agent-a523572a17b7d7a8f` (R7-Rust, decisión 0036). Sin subir todavía.
- En curso: `sh scripts/check.sh` y `sh scripts/android.sh --lint` sobre `main` (tarea en segundo plano). `sh scripts/shellcheck.sh`: sin avisos.
- Próximo paso: si ambos dan 0, push, quitar los worktrees `agent-a523572a17b7d7a8f` y `agent-a7da4ba6f56b798e9` (este último sin commits propios, solo `node_modules`), mirar la CI y lanzar la octava auditoría (Rust entre dos auditores).

## 2026-12-24 — R7-Rust subida y octava auditoría lanzada

- `sh scripts/check.sh`: 1 la primera vez (Vite 8.4.6 publicada); tras `build: Vite 8.4.6`, 0. `sh scripts/android.sh --lint`: 0.
- `main` en `2d45bd52`, subido. Worktrees `agent-a523572a17b7d7a8f` y `agent-a7da4ba6f56b798e9` retirados.
- «Abrir con» para `application/octet-stream` en Android: Marc dejó la decisión a mi criterio; se mantiene (decisión 0023, apartado 11): sin ese filtro no se abre un `.slines` recibido como adjunto sin nombre en la ruta, que es el camino principal en el móvil.
- Octava auditoría en curso: Rust A (protocol, qr, diagnostics, app), Rust B (store, desktop, mobile, src-tauri), y JS/guiones/Android. Informes en `planning/AUDITORIA-8-*.md`.
- Pendiente de confirmar en CI: emulador de Android (foco) y macOS Intel.

## 2026-12-24 — Octava auditoría: notas y primeros arreglos

- Notas (arquitectura / código): Rust A 9/8, Rust B 9/8, interfaz 10/8, Verify 10/9, guiones 10/9, Android 10/10 (sobre lo leído). Informes: `planning/AUDITORIA-8-{RUST-A,RUST-B,JS}.md`.
- Corregido por mí y subido: clase `.code` compartida entre el QR y el carácter señalado (bloque blanco de 544 px; ahora `.qr-code` y `.marked-code`, medido en Chrome sin ventana: 89x21 en línea; prueba `ui/src/styles/classes.test.ts`), Verify web con `unicode-bidi: plaintext`, `linux-container.sh` (función con entrada cerrada, evidencia vaciada, `SHA256SUMS` relativo y comprobado; sin ejecutar en Docker tras el cambio), M1, M3, M4 (APK comprobada con las tres ABI) y M5 (`CameraFeed` falla si el tamaño no cuadra; sin prueba en dispositivo).
- `sh scripts/check.sh`: 0. `sh scripts/android.sh --lint`: 0.
- En curso, en worktrees: agente Rust B (B1–B6 y menores, decisión 0037) y agente Rust A (A1, A2, C2, C3, menores y M2 del conjunto de caracteres señalados, decisión 0038). C1 queda para después de integrar Rust B.
- Sin hacer: iOS (Marc preguntó; no hay soporte).

## 2026-12-24 — iOS en marcha (petición de Marc)

- Marc pidió el verificador para iOS, «que lo compile el usuario o dejarlo casi listo», con agentes en paralelo.
- Contrato común en `/private/tmp/claude-501/s/814819107949/scratchpad/brief/ios.md` (ABI de C `sealedlines_*`, rutas por agente, claves de texto = nombres de `strings.xml` de Android, `sh scripts/ios.sh`).
- Tres agentes en worktrees: Núcleo (ABI de C, xcframework, `scripts/ios.sh`, decisión 0039), Aplicación (Swift, `mobile/ios/SealedLinesVerify*`), Idiomas/CI/documentación (siete idiomas, trabajo `ios` en CI, README/BUILD/GUIA, decisión 0040).
- Entorno comprobado: Xcode 27.3 y simuladores de iPhone 17 disponibles; faltan los destinos de rustup de iOS (los instala el agente del núcleo).
- Sin certificados: se compila y prueba en simulador sin firmar; no habrá IPA en la release.
- Siguen en curso los agentes R8 de Rust A y Rust B.
- Al integrar: orden Núcleo → Aplicación → Idiomas; después `sh scripts/ios.sh` completo, `check.sh`, `android.sh --lint`.

## 2026-12-24 — Núcleo de iOS integrado; Rust A integrada en local

- Núcleo de iOS (decisión 0039): tres crates (`crates/verifier` con la sesión común, `crates/mobile` solo JNI, `crates/ios` `staticlib` con las siete funciones `sealedlines_*`), `mobile/ios/Core/sealedlines.h`, `scripts/ios.sh [--core]`. En `main`: `check.sh` 0, `android.sh --lint` 0, `ios.sh --core` 0. Subido. El tramo de `ios.sh` que compila y prueba la aplicación está sin ejecutar (falta el proyecto de Xcode).
- Rust A (decisión 0038) fusionada en local sin conflictos: A1, A2, C2, C3, menores 1–12 y 14, y M2 (lista cerrada de caracteres señalados en Rust, Verify, Android y `contracts/shown-text.json`; U+FE0E/FE0F no se señalan). Controles en curso (tarea en segundo plano); sin subir.
- Pendiente de Rust A: C1 y menor 13 (partir `ports.rs`/`test_support.rs`), tras integrar Rust B (0037).
- Para el agente de documentación o para mí: textos que aún dicen «pruebas de `crates/mobile`» y son de `crates/verifier` (`Contract.java`, `BUILD.md`, decisiones 0023, 0026, 0029, 0031, 0032, 0035).
- Siguen en curso: Rust B, aplicación iOS, idiomas/CI/docs de iOS.

## 2026-12-24 — iOS: idiomas, CI y documentación terminados (sin integrar)

- Rama `worktree-agent-aaa04ba7ef78d4c0a` (3 commits, decisión 0040): catálogos de siete idiomas derivados de Android, `scripts/ios-strings.mjs`, `.github/workflows/ios.yml` (runner `xcode-27`), README/BUILD/GUIA/VERIFICACION-MANUAL. Su `check.sh`: 0.
- No se integra hasta tener la aplicación: el trabajo `ios` ejecuta `sh scripts/ios.sh` completo y fallaría sin el proyecto de Xcode.
- Enviado al agente de la aplicación: plural del aranés, `ca-ES` en `knownRegions`, `MOBILE_INTERNAL` en `scan_frame`/`compare`, texto de cámara del `Info.plist`, y que confirme iOS 17, selector de idioma y tapado al grabar pantalla.

## 2026-12-24 — Aplicación de iOS terminada; integración en curso

- Rama `worktree-agent-ab4ed1903ee1ab3a0` (incluye `main` y la de idiomas/CI/docs): app Swift, iOS 17+, 179 pruebas con el núcleo real en iPhone 17 (iOS 27.0, 26.5) e iPad Air según el agente; `sh scripts/ios.sh` 0 en su worktree.
- Fusionada en `main` local junto con Rust A; en curso `check.sh`, `ios.sh` completo y `android.sh --lint` (tarea en segundo plano). Sin subir.
- Fallo intermitente detectado: `lifecycle::logind::tests::watch_without_a_session_of_the_user_fails_at_the_session_step` (`src-tauri/src/lifecycle/logind/tests.rs:328`) colgada más de 13 minutos en macOS; maté mi proceso de pruebas (PID 56247). Está en `main` desde R7. Encargado al agente de Rust B, junto con C1 y el menor 13 de Rust A.
- Sin verificar en iOS: cámara real, pulsaciones en la interfaz, tapa de privacidad, VoiceOver, firma, iOS 17 a 25.
- Decisión de Marc pendiente: `ITSAppUsesNonExemptEncryption` (solo si se sube a App Store/TestFlight).
- Después: revisar que la documentación de iOS dice lo que el agente de la aplicación matizó (la tapa también la ve quien graba; las capturas fijas no se impiden) y las menciones a `crates/mobile` que ahora son `crates/verifier`; novena auditoría, con iOS incluido.

## 2026-12-24 — iOS y Rust A en `main`, subidos

- `main` en `fccadee4`: `sh scripts/check.sh` 0, `sh scripts/ios.sh` 0 (179 pruebas en 16 suites, `TEST SUCCEEDED`), `sh scripts/android.sh --lint` 0. Subido.
- Worktrees de Rust A, idiomas y aplicación retirados. Queda el de Rust B (`agent-a5a2a61f07a56a287`).
- Pendiente de ver en CI: trabajo `ios` (runner `xcode-27`), emulador de Android, macOS Intel.
- CI 51537468631 (`2d45bd52`): `android / device` en verde (el cierre de diálogos del sistema resolvió el foco); `native (ubuntu-24.04-arm)` falló y `native (macos-26-intel)` llevaba más de una hora en ejecución; registros no disponibles hasta que termine. Hipótesis sin confirmar: la prueba de logind colgada. CI 51546681809 (`fccadee4`) en cola, primera con el trabajo `ios`.

## 2026-12-24 — Rust B (decisión 0037) fusionada en local

- Rama `worktree-agent-a5a2a61f07a56a287` fusionada sin conflictos (154 archivos): B1 (acciones con diálogo en dos fases, `Controller::begin`/`resume`; revocar no espera al diálogo; `session.revoke_pending`), B2 (nombre de archivo por catálogo, `OutputName`), B3–B6, menores 1–16, C1 y menor 13 de Rust A.
- Prueba de logind colgada: causa real (el logind de pega escuchaba tarde); corregida; 300 ejecuciones seguidas de `lifecycle::` correctas según el agente.
- Contrato IPC cambiado: `preview.output`, `file` en `commit`/`decide`/`request`, `case.requests`/`case.operations` como objetos.
- En curso sobre `main`: `check.sh`, `ios.sh`, `android.sh --lint` (tarea en segundo plano). Sin subir.
- Sin ejecutar: `cfg(windows)` (DACL con `Get-Acl`, ruta de más de 260 caracteres) y `cfg(linux)` de `lifecycle::start`; lo dirá la CI.
- Siguiente: subir, retirar el worktree, repasar docs (menciones a `crates/mobile` que son `crates/verifier`; matices de la tapa de iOS) y lanzar la novena auditoría con iOS.

## 2026-12-24 — Todo integrado en `d59e603a`; novena auditoría lanzada

- `main` con Rust B: `check.sh` 0, `ios.sh` 0 (179 pruebas), `android.sh --lint` 0. Subido (`c23c3ee9`) y, tras corregir un comentario de `Contract.java`, `d59e603a`. Sin worktrees pendientes.
- Novena auditoría en curso, cuatro auditores: Rust A, Rust B (con `verifier`, `ios` y la decisión 0037), JS/guiones/Android, e iOS (primera vez). Informes en `planning/AUDITORIA-9-*.md`. Instrucciones en `/private/tmp/claude-501/s/814819107949/scratchpad/brief/auditor.md`.
- CI de `d59e603a` pendiente: primera con iOS y con las pruebas `cfg(windows)` nuevas.

## 2026-12-24 — Novena auditoría: iOS 7,5 / 8

- `planning/AUDITORIA-9-IOS.md`: arquitectura 7,5, código 8. Bloqueantes B1 (capas cruzadas y sin medida para Swift), B2 (`FileSource` en presentación), B3 (prueba de privacidad que no puede fallar), B4 (vista previa quizá girada en apaisado; sin ejecutar), B5 (tapa sin pruebas), B6 (lógica de pantallas sin pruebas); 13 menores (M1: varios documentos, solo se abre uno y quedan copias).
- Agente de arreglos de iOS lanzado en worktree (medida de capas de Swift incluida). Pendientes los informes de Rust A, Rust B y JS/guiones/Android.

## 2026-12-24 — Novena auditoría: JS, guiones y Android en 10/10

- `planning/AUDITORIA-9-JS.md` (sobre `d59e603a`): interfaz, Verify, guiones y Android 10/10, sin bloqueantes; 10 menores (U1–U5, V1–V3, A1, A2). Agente lanzado en worktree para cerrarlos y repasar pruebas que no pueden fallar.
- Pendiente: informes Rust A y Rust B; agente de arreglos de iOS; CI de `d59e603a`.

## 2026-12-24 — Novena auditoría: Rust B 9/9

- `planning/AUDITORIA-9-RUST-B.md`: 9/9. Bloqueantes: B1 (`Step::Ask` no aplica la revocación llegada durante `begin`, `src-tauri/src/ipc.rs:306-312`), B2 (`privacy-lock` cada segundo sin monitor de energía, `setup.rs:150-160`), B3 (sin pruebas `PowerWatch::attend`, `watch_power`, lista de navegación); 8 menores. Los de la octava, resueltos.
- Agente de arreglos lanzado en worktree (decisión 0041). En curso también: arreglos de iOS y menores de JS/Android. Falta el informe de Rust A.

## 2026-12-24 — Novena auditoría completa

| Área | Arquitectura | Código |
| --- | --- | --- |
| Rust A (protocol, qr, diagnostics, app) | 9,5 | 9 |
| Rust B (store, desktop, verifier, mobile, ios, src-tauri) | 9 | 9 |
| Interfaz, Verify, guiones, Android | 10 | 10 |
| iOS | 7,5 | 8 |

- Rust A (`planning/AUDITORIA-9-RUST-A.md`): un bloqueante (rechazos de seguridad sin prueba en `viewer/verify.rs`, `session.rs:138`, `source/snapshot.rs`, `viewer/snapshot.rs`, `telegram.rs`) y 7 menores.
- Cuatro agentes de arreglos en worktrees: iOS, menores JS/Android, Rust B (0041), Rust A (0038/0042). Al integrar todos: `check.sh`, `ios.sh`, `android.sh --lint`, push y décima auditoría.

## 2026-12-24 — CI 51546681809 (`fccadee4`): tres fallos diagnosticados

- `ios / simulator`: compila; al lanzar las pruebas, «Application "org.sealedlines.verify" is unknown to FrontBoard» (Xcode 27.3, runtime iOS 27.2). Hipótesis sin confirmar: simulador recién creado sin arrancar. Encargado al agente de iOS (`bootstatus`, firma ad hoc si hiciera falta, diagnóstico en la salida).
- `android / device`: 84 pruebas, 1 fallo distinto del anterior: `ScanScreenTest.previewFits…` «La cámara debe estar libre antes de empezar» a los 0,43 s (condición previa leída una vez). El foco ya no falla (era el lanzador antes y después). Encargado al agente de menores JS/Android.
- `native (ubuntu-latest)`: `lifecycle::logind::tests::watch_follows_the_session_found_by_each_route` «vigilancia establecida: Timeout» (`tests.rs:239`), en código anterior a la fusión de Rust B, que reescribió ese arnés; pendiente de ver en la CI de `d59e603a`.
- Ubuntu ARM, Android APK y recetas en verde; macOS y Windows seguían en curso.

## 2026-12-24 — Ronda 9: menores JS/Android y Rust B integrados y subidos

- Menores JS/Android: U1–U5, V1–V3 (Verify pinta el carácter señalado en `<bdi class="marked-code">`), A1, A2 (`LumaFrame`), repaso de pruebas que no podían fallar en interfaz, Verify y Android, y `CameraWatch` para las pruebas de cámara en dispositivo (por lectura; sin emulador).
- Rust B (decisión 0041): `Shared::settle_step` y segunda mirada antes del diálogo; `watchdog::guard_monitor` avisa una vez; decisiones extraídas y probadas (`attend_events`, `navigation_allowed`, `reader_is_shown`, `window_change`); `reason::patience`; regla del pánico en `verifier::answered` (Android recibe `MOBILE_INTERNAL` en vez de excepción).
- `main` con ambas: `check.sh` 0, `android.sh --lint` 0, `ios.sh` 0 (179 pruebas). Subido.
- En curso: arreglos de iOS y de Rust A. Después, décima auditoría.

## 2026-12-24 — Ronda 9 integrada entera; décima auditoría lanzada

- Rust A (decisión 0042): una prueba por rechazo (incluida clave privada de otro expediente en la instantánea), 28 pruebas vacuas corregidas, cobertura de los cuatro crates 95,4 % → 98,6 % de líneas; `component = diagnostics` en seis eventos.
- iOS (decisión 0040 ampliada): cinco capas (`Domain`, `Presentation`, `Platform`, `UI`, `App`), medida de capas de Swift en `scripts/architecture/{layers,swift}.mjs`, 264 pruebas en 29 grupos, `swift format lint --strict`, `ios.sh` arranca y espera al simulador (fallo de CI sin reproducir: no hay runtime 27.2 en local). M1: varios documentos a la vez, no se abre ninguno.
- `main` en `7a80d607`: `check.sh` 0, `ios.sh` 0 (264 pruebas), `android.sh --lint` 0. Subido. Sin worktrees.
- Pendiente fuera de iOS: claves de texto nuevas en Android si se quiere un mensaje propio para «varios archivos a la vez» y «escribe la referencia antes de cotejar» (hoy `file_unreadable` y botón apagado).
- Décima auditoría en curso: Rust A, Rust B, JS/guiones/Android, iOS. Informes en `planning/AUDITORIA-10-*.md`.

## 2026-12-24 — Décima auditoría: iOS 9,5 / 9

- `planning/AUDITORIA-10-IOS.md`: arquitectura 9,5, código 9. B1: la prueba de copia no comprueba `localOnly` (`UI/SensitiveText.swift:125-127`, `PlatformTests.swift:100`). 10 menores (la medida de capas no ve nombres cualificados por módulo ni prohíbe API de sistema en capas interiores; pruebas que faltan en pantalla de lectura, interrupciones y permiso). Novena: resuelta.
- Agente de arreglos de iOS (ronda 10) lanzado en worktree, con verificación por mutación de cada prueba.
- `ui/coverage/` aparece sin seguir (salida de cobertura; no confirmar).

## 2026-12-24 — Décima auditoría: JS 10/10; Rust B 9/7 con Linux roto

- `planning/AUDITORIA-10-JS.md`: interfaz, Verify, guiones y Android 10/10, 6 menores. Corregidos por mí U1, U2, W1 y A1 (`LumaFrame` compara ancho y alto exactos, con tres casos nuevos); G1 y G2 (medida de Swift) pasados al agente de iOS.
- `planning/AUDITORIA-10-RUST-B.md`: arquitectura 9, código 7. Bloqueantes: (1) **no compilaba en Linux**: `src-tauri/src/setup.rs` usaba `MAIN_WINDOW` bajo `cfg(linux)` sin importarlo desde el commit `38db3076` de la ronda 9; (2) `Shared::settle` descarta el error de un borrado de pánico fallido si coincide con un bloqueo, y la interfaz descarta la respuesta; (3) orden de `revoked`/`reader_open` en `enforce_lock`. 9 menores.
- Corregidos por mí (1) y (3), más los menores de JS: commit `029d9ac7`, `check.sh` 0, `android.sh --lint` 0, subido. En curso `sh scripts/linux-container.sh` sobre ese commit para confirmar Linux.
- Agente R10 de Rust B lanzado (decisión 0043): bloqueante 2 de extremo a extremo, 9 menores, repaso manual de todo el código `cfg` de Linux y Windows.
- `ScanScreen.test.tsx` agotó 20 s una vez con carga media del equipo cercana a 500; cinco ejecuciones seguidas correctas. No es del producto.
- Pendiente: informe de Rust A de la décima; agente R10 de iOS.

## 2026-12-24 — Linux confirmado en contenedor; iOS ronda 10 integrada

- `sh scripts/linux-container.sh` sobre `029d9ac7`: salida 0 (etapa funcional completa, `.deb` arm64, `SHA256SUMS` OK). La aplicación compila y pasa sus pruebas en Ubuntu.
- iOS ronda 10 fusionada y subida: portapapeles por puerto con `localOnly` comprobado, medida de capas con nombres cualificados y fila de API del sistema, 282 pruebas en 31 grupos, 18 mutaciones de producto y 10 de la medida verificadas. Fallo de producto encontrado por el agente: cada aviso se anunciaba dos veces a VoiceOver; corregido.
- `check.sh`: la primera pasada dio 1 por tres pruebas de interfaz (`main.test.tsx`, `exchanges`), con carga media del equipo de 600; `npm test` aislado 357/357 y la segunda pasada de `check.sh` 0. `ios.sh` 0.
- Pendiente: informe Rust A de la décima; agente R10 de Rust B; CI.

## 2026-12-24 — Rust B ronda 10 fusionada en local (decisión 0043)

- B2 de extremo a extremo: `Shared::apply_revocation` conserva `error`/`error_code`/`help`; el controlador recuerda el borrado de pánico sin completar y lo dice en toda proyección con el aviso `wipe_unfinished` (clave nueva en `text.json`, `ui/src/ipc/text.ts` y los siete `core.ts`). B3 con prueba de 200 000 cruces. 9 menores; `Shared` pasa a `src-tauri/src/session.rs`; `setup::compose`.
- Nuevo `sh scripts/windows-lint.sh` (Clippy con `x86_64-pc-windows-gnu` y mingw-w64; fuera de `functional.sh`).
- En curso sobre el merge local, antes de subir: `check.sh`, `linux-container.sh`, `ios.sh`, `android.sh --lint` (tarea en segundo plano).
- Traducciones nuevas de `wipe_unfinished` sin revisar por hablantes.
- Falta el informe de Rust A de la décima auditoría.
- Contenedor huérfano `sealedlines-linux-72545` (arrancado 2026-12-24T03:51Z por el agente R7-Rust detenido, revisión `ae7e5e93`, colgado en una prueba desde 03:56Z) parado con `docker stop`. Confirma que el cuelgue de logind ocurría también en Linux. CI 51566027688 (`8320a5fd`) en ejecución.

## 2026-12-24 — Décima auditoría completa

| Área | Arquitectura | Código |
| --- | --- | --- |
| Rust A (protocol, qr, diagnostics, app) | 9,5 | 9 |
| Rust B (store, desktop, verifier, mobile, ios, src-tauri) | 9 | 7 |
| Interfaz, Verify, guiones, Android | 10 | 10 |
| iOS | 9,5 | 9 |

- Rust A (`planning/AUDITORIA-10-RUST-A.md`): bloqueante medido por mutación (23 mutaciones, 19 sobreviven): cláusulas de rechazo que se pueden borrar sin que falle nada en `retry.rs:174`, `viewer/snapshot.rs:103-107`, `source/snapshot.rs:308`, `source/mod.rs:197`, `source/issue.rs:147-151`, `telegram.rs:284-296`. La 0042 afirmaba más de lo que la cobertura por regiones podía ver. 9 menores.
- Agente R10 de Rust A lanzado: cierre por mutación con `cargo-mutants` sobre los cuatro crates, no solo la lista.
- El auditor vio fallar una vez `ipc::tests::open_store::poisoned_controller_still_wipes` (src-tauri) con el equipo cargado y una mutación a medias; sin investigar.

## 2026-12-24 — Primera CI completa; Rust B ronda 10 subida

- CI 51566027688 (`8320a5fd`), primera ejecución completa con todo: en verde `ios / simulator`, `android / device`, `android / apk`, los dos macOS, los dos Ubuntu, `recipes`, `sbom`. Fallan los dos Windows por tres pruebas nuevas de la DACL (`crates/store/src/privacy/windows/tests.rs`): SDDL abrevia al administrador local como `LA` y la prueba esperaba el SID completo. La lista era correcta (una sola entrada, control total, `OICI`); el fallo era de la prueba.
- Corregido: los titulares se leen con `GetAccessRules(…, SecurityIdentifier)`. `sh scripts/windows-lint.sh` 0 (comprueba tipos; no ejecuta). Pendiente de confirmar en la CI de Windows.
- Rust B ronda 10 (0043) sobre el merge local: `check.sh` 0, `linux-container.sh` 0, `ios.sh` 0, `android.sh --lint` 0. Subido junto con el arreglo de la prueba. Sin worktrees salvo el de Rust A R10.

## 2026-12-24 (noche) — CI en verde completa; agente de mutación reanudado

- CI 51578622332 (`1ed8f142`): **success** en todos los trabajos, incluidos los dos Windows (pruebas de la DACL y de ruta larga), iOS en simulador y Android en emulador. Es la primera CI verde con iOS, Rust B ronda 10 y todo lo anterior.
- El agente R10 de Rust A se cortó por límite de uso con ~20 commits confirmados en `worktree-agent-a28202585149412b2` y árbol limpio; reanudado con SendMessage.
- Docker no responde ahora (daemon parado): `linux-container.sh` no se puede ejecutar hasta que vuelva.
- Siguiente: integrar Rust A R10, undécima auditoría de Rust A, Rust B e iOS; release por etiqueta cuando esa integración tenga CI verde.

## 2026-12-24 (noche) — Rust A ronda 10 integrada (decisión 0044); undécima auditoría

- Mutación con `cargo-mutants` 27.1.0 sobre protocol, app, diagnostics y qr: de 163 supervivientes a 8 (6 textos `expecting` de serde, 1 equivalente, 1 defensa inalcanzable en `source/delivery.rs:157`). 27 cláusulas borradas a mano, las 27 hacen fallar una prueba. 9 menores cerrados. Campo `receipt` retirado de `ViewerCase`. `delivery.retry_mismatch` se registra ahora también cuando la fuente no reconoce la salida reservada.
- `main` en `7acae2df`: `check.sh` 0, `android.sh --lint` 0, `ios.sh` 0. Subido. Sin worktrees. Docker parado: sin contenedor de Linux (la rama no toca código `cfg`).
- Undécima auditoría lanzada: Rust A, Rust B, iOS. Informes en `planning/AUDITORIA-11-*.md`.

## 2026-12-24 (noche) — Undécima auditoría: iOS 10/9,5; Rust B 10/9

- `planning/AUDITORIA-11-IOS.md`: arquitectura 10, código 9,5; sin bloqueantes, 7 menores (decisiones de cámara sin prueba, `close()` y petición no vigente, la tapa deja pasar toques y no oculta a VoiceOver, botones que ninguna prueba pulsa, `MainActor.assumeIsolated`, lista de API del sistema de la medida, restos de Android). Agente R11 de iOS lanzado.
- `planning/AUDITORIA-11-RUST-B.md`: arquitectura 10, código 9. B1: una revocación puede perderse y dejar el almacén abierto (`src-tauri/src/session.rs:150-159`, `312-323`; `swap` de la marca antes de `begin`); reproducido con pausa inyectada. 4 menores. Agente R11 de Rust B lanzado con orden de escribir la tabla de estados del protocolo y, si hace falta, rediseñarlo (decisión 0045): tercera carrera seguida en el mismo mecanismo.
- Falta el informe de Rust A. CI de `7acae2df` en curso.

## 2026-12-24 (noche) — CI de `7acae2df`: un fallo, corregido

- CI 51661889001: todo en verde salvo `native (macos-26-intel)`: `ScanScreen.test.tsx` «si la imagen de la cámara deja de poder leerse…» agotó 20 s. Causa: tres tramos de un minuto de reloj ficticio con una captura cada 120 ms (unas 1500 imágenes por prueba). No era solo la carga de mi equipo: la misma prueba ya había agotado el plazo aquí.
- Corregido en `2578d828`: `A_WHILE_MS = 5_000`. El archivo pasa de 11–41 s a ~2 s. `check.sh` 0. Subido. La prueba más lenta que queda es `ordering.test.tsx` (2,5 s).
- Las dos pruebas nuevas con proceso hijo de `diagnostics` pasaron en Linux y Windows en esa CI.
- En curso: agentes R11 de iOS y Rust B; auditor de Rust A.

## 2026-12-24 (noche) — Undécima auditoría completa

| Área | Arquitectura | Código |
| --- | --- | --- |
| Rust A (protocol, qr, diagnostics, app) | 10 | 9 |
| Rust B (store, desktop, verifier, mobile, ios, src-tauri) | 10 | 9 |
| iOS | 10 | 9,5 |
| Interfaz, Verify, guiones, Android | 10 | 10 (décima; no reauditado) |

- Rust A (`planning/AUDITORIA-11-RUST-A.md`): la cifra de la 0044 (8 supervivientes) era optimista. Con 87 mutaciones a mano sobrevivieron 35. `cargo-mutants` dio por muerto un mutante vivo (`source/delivery.rs:157`): el registro mostraba `Fresh`, cargo no recompiló y se ejecutó el binario anterior. Bloqueante: `transcript/range.rs:156`, `app/retry.rs:130` y `:134`, `viewer/request.rs:150-152`. 8 menores.
- Agente R11 de Rust A lanzado: primero arreglar la medición (controles positivo y negativo), después repetir la mutación entera y corregir la 0044.
- En curso: R11 de iOS, R11 de Rust B (0045), R11 de Rust A. CI de `2578d828` en ejecución.

## 2026-12-25 — iOS ronda 11 integrada; segunda prueba lenta partida

- iOS R11 fusionada: los 7 menores cerrados, 302 pruebas en 33 grupos, 28 mutaciones de Swift verificadas, medida de capas con registro, escritura, salidas y red ampliada vetados; hallazgo propio: el teclado seguía escribiendo sobre la tapa durante una captura (corregido con `endEditing`). `ios.sh` 0.
- `ordering.test.tsx` agotaba 20 s con el equipo cargado (más de 700 carreras en una sola prueba): partida en tandas de 60 con `it.each`. `check.sh` 0 con carga media de 425.
- CI de `2578d828`: único fallo `native (macos-26-intel)` por «Failed to CreateArtifact: Unable to make request: ENOTFOUND» al subir un artefacto (red del runner, no del proyecto); las pruebas pasaron.
- Subido. Riesgo anotado por el agente: la prueba del selector de documentos de iOS (hasta 60 s de margen) no se ha visto aún en el runner de GitHub.
- En curso: R11 de Rust B (0045) y R11 de Rust A (medición por mutación).

## 2026-12-25 — Rust B ronda 11 fusionada en local (decisión 0045)

- B1 cerrado con diseño nuevo, no con el parche del auditor: `src-tauri/src/session/hold.rs`, puerta (`Gate`: cuenta de revocaciones que solo crece + permiso de cámara) y `Hold` (controlador tomado + `seen`). El controlador solo se suelta en `Hold::leave` con la cuenta igualada, y solo `catch_up` (que cierra) la iguala. La marca `revoked` desaparece.
- 24 cruces en tabla, 23 con prueba determinista por puntos de pausa (`session/probe.rs`, `cfg(test)`); el 10 (a la vez que `leave`) por razonamiento y estrés de 200 000 cruces. Mutación de `session*`: 75 de `cargo-mutants` (1 superviviente equivalente; 7 cuelgues reales por diseño) + 19 a mano (3 equivalentes justificados).
- 4 menores cerrados (`v21` lee con el propio motor sin clave). Decisiones 0041 y 0043 anotadas.
- `check.sh` 0 (1339 pruebas Rust), `windows-lint.sh` 0. En curso `linux-container.sh` sobre el merge local antes de subir (Docker volvió).
- En curso: R11 de Rust A.
- `linux-container.sh` sobre el merge de Rust B R11: 0 (`.deb` arm64, `SHA256SUMS` OK). Subido.

## 2026-12-25 — Ronda 11 integrada entera; duodécima auditoría

- Rust A R11: causa del fallo de medición = `target` compartido entre copias de `cargo-mutants` (el auditor usó `CARGO_TARGET_DIR` común con `--jobs 2`; las pasadas de la 0044 no lo sufrían). La cifra de 8 era correcta para los operadores de la herramienta; faltaban borrado de cláusulas y sentencias, forzado de condiciones y constantes ±1. Medición nueva con guiones propios (copiados a `planning/mutacion/`, local): 2881 mutantes, 2564 muertos, 19 supervivientes justificados uno a uno en la 0044, 298 no compilan. Bloqueante y 8 menores cerrados; ~60 pruebas nuevas; código sin efecto retirado.
- `main` en `4bffc085`: `check.sh` 0, `android.sh --lint` 0, `ios.sh` 0. Subido. Sin worktrees.
- Duodécima auditoría: Rust A, Rust B, JS/guiones/Android, iOS. Informes en `planning/AUDITORIA-12-*.md`.

## 2026-12-25 — Duodécima auditoría: iOS 10 / 9,5 otra vez

- `planning/AUDITORIA-12-IOS.md`: arquitectura 10, código 9,5; sin bloqueantes, 5 menores nuevos (el más serio: `feed.stop()` se puede quitar sin que falle nada, `Platform/DeviceCamera.swift:63-66,131-140`). Los 7 de la undécima, cerrados.
- Tres auditorías seguidas en 9–9,5 con listas distintas: cerrar la muestra de cada auditor no converge. Agente R12 de iOS lanzado con mutación de TODAS las fuentes Swift (método de la 0044), medida de capas por lista de permitidos donde tenga sentido, y revisión con capturas de los botones `UIButton` (Dynamic Type, alto mínimo, apagado, contraste).
- Pendientes de la duodécima: Rust A, Rust B, JS/guiones/Android.

## 2026-12-25 — Duodécima auditoría completa

| Área | Arquitectura | Código |
| --- | --- | --- |
| Rust A (protocol, qr, diagnostics, app) | 10 | 9 |
| Rust B (store, desktop, verifier, mobile, ios, src-tauri) | 10 | 10 |
| Interfaz, Verify, guiones, Android | 10 | 10 |
| iOS | 10 | 9,5 |

- JS (`AUDITORIA-12-JS.md`): 3 menores; corregidos por mí en `811a2cfc` (local, sin subir aún para no cancelar la CI de `4bffc085`): las tandas de `ordering.test.tsx` se comparan con `RACES`, avisos por su texto, `runs=0` fuera. `check.sh` 0.
- Rust B (`AUDITORIA-12-RUST-B.md`): 10/10, 3 menores (invariante de la 0045 escrita más fuerte de lo que es ante un pánico; cruce del vigilante que falta en la tabla; 8 pruebas de borrado que pasan en vacío como `root` en el contenedor). Agente lanzado.
- Rust A (`AUDITORIA-12-RUST-A.md`): 4 bloqueantes, todos pruebas que faltan: ancla `^` de las cabeceras de WhatsApp (`whatsapp.rs:55,58`: sin ella una cita pasa a ser un mensaje inventado), cuarto segmento de JWS (`compact.rs:36`), tabla de marcadores (`markers.rs`, ~100 de 133 sin prueba), `deny_unknown_fields` de las instantáneas. Los 4 supervivientes de `diagnostics` de la 0044 no eran equivalentes (solo mueren en `--release`). Agente lanzado con ampliación de operadores (regex, tablas, atributos serde, `let-else`).
- CI: `b8a22067` success; `4bffc085` en curso.

## 2026-12-25 — Ronda 12 en integración

- CI de `4bffc085` en verde; `811a2cfc` subido.
- Rust B R12 fusionado en local (`4c039cea`, sin subir): `Hold` con `Drop`, cruce del vigilante, pruebas de borrado sin privilegios en el contenedor. Pendiente antes de subir: `check.sh`, `linux-container.sh`, `windows-lint.sh`.
- Rust A R12: medida con operadores nuevos (regex, list, str, serde, letelse, tail, arm, let, jump) sobre `811a2cfc`: 3209 mutantes, 2223 mueren, 325 sobreviven, 660 no compilan, 1 error. ~308 son reglas sin prueba (cabecera de WhatsApp 71, `markers.rs` 101, campos del registro ~100). Datos en el scratchpad `rustA12/` (volátil: copiar a `planning/mutacion/` al integrar). El agente `ae3085703a6c1e83f` escribe las pruebas y repite la medida.
- iOS R12 (`a1a5f0774496c7ea4`) sigue en marcha.
- Próximo paso: integrar Rust B con controles, luego Rust A e iOS, y lanzar la auditoría 13.
- Rust B R12 subido (`4c039cea`): check.sh 0, windows-lint 0, linux-container 0.
- Rust A R12 fusionado en local (control y contenedor en curso, sin subir): 4 bloqueantes y 8 menores cerrados. Mutación con 14 operadores sobre `a8d8575e`: 6014 mutantes, 5035 mueren, 24 sobreviven (justificados en la 0044), 954 no compilan. `functional.sh` añade `cargo test --release -p sealedlines-diagnostics`. Guiones copiados a `planning/mutacion/rustA12/` (`LEEME.md`).
- A pasar a la auditoría 13: `{0,2}` marcas de dirección ante cabecera de WhatsApp (tres → continuación con aviso); `OWN_TARGET` por prefijo `sealedlines`; nota de la 0042 §6.
- iOS R12 terminado (rama sin fusionar): 334 pruebas, mutación 1522/201 supervivientes (0046); guiones en planning/mutacion/ios/.
- Rust A R12 subido (`31afa2d1`): check.sh 0, linux-container 0. iOS R12 fusionado en local; controles en curso (check, ios, android --lint). Después: auditoría 13.
- iOS R12 y arreglo de `main.test.tsx` subidos (a763a8b0): check 0, ios 0 (334), android --lint 0. Lanzada la auditoría 13.
- Auditoría 13 iOS: arquitectura 10, código 9 (B1: veredicto, tapa y progreso sin prueba dentro de los 61 de vistas declarativas; capturas AX5 en blanco; 7 menores). Informe en planning/AUDITORIA-13-IOS.md. Agente R13 iOS `af273c702d26099f9` lanzado. Resultados de mutación iOS copiados de verdad a planning/mutacion/ios/p1..p3 (la primera copia quedó vacía: en zsh un glob sin coincidencias aborta la orden entera).

## 2026-12-25 — Auditoría 13 (sobre `a763a8b0`)

| Área | Arquitectura | Código | Bloqueantes |
|---|---|---|---|
| Rust A (protocol, app, qr, diagnostics) | 10 | 9 | 3 (9 reglas sin prueba de formas «sin operador»; pruebas sobre estado que la API no produce; rechazos sin decir cuál) + 16 menores |
| Rust B (store, desktop, verifier, mobile, ios, src-tauri) | 9,5 | 8,5 | 8 (8 de 8 mutantes de seguridad sobreviven; pruebas vacías de privacidad y borrado; `disallowed_types` de desktop sin lista) + 24 menores |
| iOS | 10 | 9 | 1 (veredicto, tapa y progreso sin prueba; capturas inválidas) + 7 menores |

- Rust B baja respecto a la 12 (10/10): esa área nunca se midió entera por mutación. La 0045 (invariante de `Hold`) sí se confirma cierta.
- Agentes R13 lanzados: iOS `af273c702d26099f9`, Rust A `a26b005cd183e6cae` (operadores nuevos: quitar llamada de cadena, unidad de medida, límites, starts_with/contains), Rust B `a32ee40ade1aca3fe` (medida entera, decisión 0047).
- Decidido por mí: `{0,2}` → `*` en `suspicious` de WhatsApp (cambio de comportamiento); `OWN_TARGET` exacto/por componente.
- JS/Verify/scripts/Android no se reauditaron (10/10 en la 12, sin cambios salvo `ui/src/main.tsx`).

## 2026-12-26 — Reinicio, memoria y topes

- La máquina se reinició el 25; el scratchpad se borró. Los tres agentes R13 se reanudaron el 26.
- Marc pidió parar por consumo de memoria: el agente de iOS tenía siete simuladores arrancados (~131 GB). Parados los cuatro agentes, borrados los siete simuladores, parados por PID los guiones huérfanos. Memoria libre 85 %.
- Reglas nuevas de Marc: tope de 50 GB por carpeta de compilación; revisar rendimiento y regresiones (informe previsto en `planning/RENDIMIENTO-1.md`, agente parado antes de terminar).
- Ramas R13 sin fusionar: `worktree-agent-a26b005cd183e6cae` (Rust A), `worktree-agent-a32ee40ade1aca3fe` (Rust B), `worktree-agent-af273c702d26099f9` (iOS). Falta en las tres la medida de mutación final y su decisión.
- Marc aprobó reanudar los tres agentes R13 con los límites nuevos (un simulador, una copia de mutación por agente, 4 trabajos, 50 GB). Reanudados junto con la revisión de rendimiento (`a94afced421fe9b05`).
- Revisión de rendimiento y regresiones terminada (`planning/RENDIMIENTO-1.md`, sondas en `planning/rendimiento/perf1-probes/`). Sin regresiones: 1460 pruebas Rust, 375 de interfaz, interop congelado legible. A aplicar tras integrar las ramas R13 (tocan los mismos archivos): D1 (tres cargas por acción y reverificación de todas las ampliaciones: cuadrático, se nota desde ~60–100 ampliaciones), D2 (`races.rs` depende de la carga), M1 (repintado por sondeo idéntico), M2 (`segments()` con `splitn`), guion de presupuesto de `target` (acumulación: 176 unidades de protocol frente a 9 en limpio; `cargo clean --workspace` libera ~25 GB), `CARGO_BUILD_JOBS`/`CARGO_INCREMENTAL=0` en guiones, barrido de simuladores huérfanos y cerrojo en `ios.sh`, prueba de `isSelectable`/`dataDetectorTypes` en iOS.

## 2026-12-26 — Ronda 13, dominio (Rust A) fusionado en local

- Rama `worktree-agent-a26b005cd183e6cae` (15 commits, cabeza `9a84ae58`) fusionada en `main` con `--no-ff`; `sh scripts/check.sh` en curso sobre la fusión; sin subir hasta que salga con 0.
- Cierra los 3 bloqueantes de la auditoría 13 y 15 de 16 menores. Menor 10 parcial: `declared_shape`, `restore_lines`, `Placement::padded`, paso `compare` y parte de `verify/tests.rs` siguen probándose por función privada; quitarlo exige un recibo tipado tras `read_document`.
- Mutación con 18 operadores (nuevos: `chain`, `unit`, `bound`, `affix`): 7773 mutantes, 5307 muertos, 38 supervivientes justificados en la 0044, 2427 no compilan, 1 inviable. 2679 mutantes de archivos sin cambios heredados de la ronda 12. Resultados en `planning/mutacion/rustA13/`.
- Por comprobar antes de la auditoría 14: `.lossy(true)` igual al valor por omisión de `tracing-appender` 0.2.6 (afirmado de memoria por el agente); las dos pruebas del menor 14 sin mutación a mano.
- Cambio de comportamiento: más de dos marcas de dirección ante una cabecera de WhatsApp → `IMP_HEADER` (antes, continuación del mensaje anterior). El registro solo admite el objetivo `sealedlines` o los que siguen con `::` o `_`.
- Pendiente: iOS (medida en serie en curso) y Rust B (esperando su medida).
- Dominio: `check.sh` 0 sobre la fusión; subido a `main` (8c1ed40a); worktree retirado. Falta ver su CI.

## 2026-12-26 — Ronda 14 del dominio en cola (pedido por Marc: «encola y arregla lo que veas»)

- Agente en worktree desde `8c1ed40a`: menor 10 (recibo tipado tras `read_document`, pruebas por API pública), menor 14 con mutación a mano, medida completa de los cuatro crates con 18 operadores sin herencia; resultados en `planning/mutacion/rustA14/`. Límites: una copia, 4 trabajos, 15 GB.
- Comprobado por mí: `tracing-appender` 0.2.6 `src/non_blocking.rs:232` pone `is_lossy: true` por omisión → el superviviente `.lossy(true)` es equivalente.
- Marc vio el cambio de `IMP_HEADER` (más de dos marcas de dirección) en la lista y no lo objetó; se queda.
- CI de `8c1ed40a` falló: en Linux la prueba `sealedlines_process` (afirmación estricta nueva) dependía del instante de creación, que empata; arreglado con pausa de 20 ms entre archivos sembrados (342f4360, subido). Android/device cayó por 429 de Maven (transitorio).

## 2026-12-26 — Ronda 14 del dominio fusionada en local

- Rama `worktree-agent-aac16c421ae2a95b7` (8 commits, cabeza `5ce850c6`) fusionada con `--no-ff`; `check.sh` en curso; subir si sale 0.
- Menor 10 cerrado: documentos con tipo (`Sealed`/`Signed`, `PublicKey`, `Delivery`, `ReceiptShape`); desaparecen `declared_shape`, `restore_lines`, `Placement::padded`, paso `compare`. Menor 14 comprobado con mutación a mano (`planning/mutacion/rustA14/menor14.txt`).
- Medida entera sin herencia, 18 operadores: 7584 mutantes, 5139 muertos, 32 supervivientes equivalentes, 2412 no compilan, 1 inviable. Informe: `planning/mutacion/rustA14/f14.informe.txt`.
- Prueba inestable `sealedlines_burst` corregida (11/200 → 0/600). `ajv` 8.21.0 subido (publicado hoy; el control estricto pasó a rojo).
- Abierto para auditoría 14: `document/tests/shape.rs`, `document/tests/delivery.rs`, `transcript/whatsapp/tests.rs` prueban reglas que el esquema ya impone; cinco pasos sin ejecutar (`key_encoding`, `sd_jwt_issue`, `presentation`, `sign`, `envelope`); `document/altered.rs` con ramas inalcanzables.
- **Defecto de producto sin corregir (decisión de Marc)**: mensaje con >~4000 caracteres de control cabe en `TEXT_LIMIT` pero su revelación no → `PROTO_INTERNAL` en vez de `PROTO_DRAFT`.
- Incidente: a las 18:51 el disco del sistema se llenó por otra sesión (ahora 202 GB libres); el agente repitió los resultados afectados.
- CI `342f4360`: Linux verde; `android / apk` 429 de Maven, relanzado.
- Ronda 14 del dominio: `check.sh` 0; subida (e32fffcc); worktree retirado.
- Corrección: ese `check.sh` salió con 1 solo en el control de dependencias (`node_modules` local con ajv 8.20.0 frente al lockfile 8.21.0); tras `npm ci` en raíz y `verify`, `dependencies.sh` sale 0. La parte funcional había pasado. Lección: encadenar la subida al código de salida real, no a un grep.

## 2026-12-26 — Regla nueva: defectos y seguridad se arreglan sin preguntar

- Marc: «si encuentras un bug o algo de seguridad, no me preguntas, lo arreglas directamente». Anotado en `AGENTS.md` («Defectos y seguridad») y en memoria.
- En marcha (agente en worktree desde `e32fffcc`): el texto con miles de caracteres de control se rechaza como borrador (`PROTO_DRAFT`) y el importador lo marca como barrera; regla única sobre el tamaño del texto escrito como JSON (propuesta: 2 × `TEXT_LIMIT`); medida parcial en `planning/mutacion/rustA15/`.

## 2026-12-26 — Defecto del texto con caracteres de control: fusionado en local

- Rama `worktree-agent-a6aabb01f7aa62017` (3 commits, cabeza `8f590bf7`) fusionada con `--no-ff`; `check.sh` en curso; subir solo con salida 0.
- Regla: `ESCAPED_TEXT_LIMIT = 2 * TEXT_LIMIT`; predicado único `text_fits` (`crates/protocol/src/line.rs`), medido con `serde_json::to_string`; lo usan `line_is_valid` y `Record::is_barrier`. Lector, esquemas y `examples/interop/` sin cambios.
- Cambio de comportamiento: entre 16 385 y 24 519 bytes escritos antes se emitía y ahora es `PROTO_DRAFT` / `IMP_BARRIER`.
- Retirada la prueba de `issuance.self_check_failed` (sin entrada que la alcance); 4 supervivientes nuevos en `source/issue.rs:263,265`, código sin ejecutar, justificados en la 0044. Medida parcial en `planning/mutacion/rustA15/` (total 7600 / 5149 / 36).
- Sin probar: abrir y ampliar un expediente ya guardado con un mensaje en esa franja.
- Arreglo del defecto: `check.sh` con salida real 0; subido (`cb5fa2b6`); worktree retirado.

## 2026-12-26 — Ronda 13 de iOS: fusión local en curso

- Rama `worktree-agent-af273c702d26099f9` (11 commits, cabeza `17baf968`); fusión `--no-ff` + `check.sh` + `ios.sh` en curso; subir solo con las dos salidas en 0.
- Cierra B1 (veredicto, tapa, lectura y selector afirmados sobre la ventana pintada con Vision y píxeles) y los 7 menores. 348 pruebas de iOS (eran 334).
- Mutación p4: 1530 mutantes, 1178 muertos, 130 supervivientes (Platform 51, UI 76, App 2, Presentation 1), 40 sin ejecutar. No fue entera: 969 muertos heredados de p3. Medida en iOS 26.5 en serie. 34 de cámara siguen «sin comprobar»; 28 medidas ±1 de UI sin prueba.
- Defecto encontrado y arreglado: con AX5 el nombre del idioma se partía letra a letra.
- Trampas: tras el reinicio no se pueden crear simuladores de iOS 27.0 («runtime path not found») → `ios.sh` necesita `IOS_SIMULATOR_UDID` con uno de 26.5; la prueba `screenOfTheRealApplicationCopiesToThePasteboardOfTheSystem` se cuelga a veces en 26.5.
- Abierto para la auditoría 14: supervivientes de UI y cámara sin prueba; altos mínimos de 44 sin prueba; pasada entera sin herencia.

## 2026-12-26 — Más agentes en paralelo (pedido por Marc)

- Lanzados: (1) rendimiento D1+M2 en dominio (una carga por acción, `splitn`), resultados en `planning/mutacion/rustA16/`; (2) rendimiento M1 en `ui/` (sin repintado en sondeos idénticos); (3) auditoría 14 de Android + verificador web, solo lectura → `planning/AUDITORIA-14-ANDROID-VERIFY.md`.
- Siguen: Rust B R13 (midiendo). iOS R13 fusionada en local (`16d4925c`), `check.sh` 0; `ios.sh` falló por no poder crear simulador de iOS 27.0 → arreglo en `scripts/ios.sh` (prueba cada sistema con cada modelo), sin confirmar hasta que `ios.sh` salga 0.
- En cola (no en paralelo por conflicto o por el simulador único): guiones (presupuesto de disco, `CARGO_BUILD_JOBS`, cerrojo de `ios.sh`) tras confirmar `ios.sh`; supervivientes de UI/cámara de iOS (necesita el simulador); auditorías 14 de dominio, UI, iOS y Rust B cuando sus arreglos estén integrados.
- M1 (interfaz) entregado: rama `worktree-agent-a037958ba91e5d5ff` (2 commits, cabeza `a0c3956d`, base `cb5fa2b6`): 10 sondeos idénticos → 0 repintados; `sameData` en `ui/src/state/exchanges.ts`; cobertura activada por `npm test`. Pendiente de fusionar tras `ios.sh`. Sin verificar en ventana real.

## 2026-12-26 — iOS R13 subida; M1 fusionado en local; dos agentes más

- iOS R13: `check.sh` 0 y `ios.sh` 0 (348 pruebas, simulador iOS 26.5 creado por el guion); subido con el arreglo de `scripts/ios.sh` (`973f5dd2`: prueba cada sistema con cada modelo). Worktree retirado. No pasé `android.sh --lint` (la rama no toca Android; lo cubre la CI).
- M1 fusionado en local (`da9b49c0`); `check.sh` en curso; subir solo con salida 0.
- Lanzados: (4) iOS R14 — supervivientes de UI/cámara, medida entera sin herencia (`planning/mutacion/ios/p5/`), prueba del portapapeles que se cuelga, prueba de `SensitiveTextView`, AX5 en lectura, cerrojo y barrido de huérfanos en `ios.sh`; único agente con simulador. (5) Guiones — presupuesto de disco (80/50 GB) en los controles, `CARGO_BUILD_JOBS` por omisión, `debug = "line-tables-only"`, orden de limpieza; no toca `ios.sh`.
- En marcha además: Rust B R13, D1+M2 del dominio, auditoría 14 Android+Verify.
- M1: `check.sh` con salida real 0; subido (`da9b49c0`); worktree retirado.

## 2026-12-26 — Auditoría 14 de Android y `verify/` (sobre `da9b49c0`)

| Parte | Clean Code | Clean Architecture | Bloqueantes | Menores |
|---|---|---|---|---|
| Android Verify | 9,5 | 10 | 1 (A-B1: `FLAG_SECURE` sin prueba, `MainActivity.java:36-39`) | 9 |
| `verify/` | 8,5 | 10 | 2 (V-B1: mismo recibo en ampliación `chain.mjs:81-84`; V-B2: cuatro rechazos sin prueba `disclosures.mjs:61-63`, `encoding.mjs:72`) | 9 |

- Informe: `planning/AUDITORIA-14-ANDROID-VERIFY.md`. Mutación a mano: 70 mutantes (Android 30: 2 sobreviven; verify 40: 7 sobreviven). El código de producción hace lo correcto; faltan pruebas que maten.
- La 0023 tiene datos viejos (26 códigos, no 24/25; `crates/mobile` anterior a la 0039). `mobile/android` es Java, no Kotlin.
- Lanzados dos agentes de arreglo (uno por parte), con medida por mutación del área entera con mutador propio y decisión nueva: resultados en `planning/mutacion/verify14/` y `planning/mutacion/android14/`.

## 2026-12-26 — Guiones de disco y trabajos: fusión local en curso

- Rama `worktree-agent-a91a05bfff7e49413` (5 commits, cabeza `7f575766`): `scripts/disk-budget.sh` (80 GiB proyecto, 50 GiB por carpeta de compilación, aviso a 15 GiB por `target`; lo llaman `functional.sh` y `android.sh`), `scripts/lib/cargo-jobs.mjs` + `scripts/cargo-jobs.sh` (4 trabajos fuera de CI), `[profile.dev] debug = "line-tables-only"`, `scripts/target-clean.sh`, sección en `BUILD.md`.
- En curso sobre la fusión: `target-clean.sh` en la raíz, `check.sh`, `windows-lint.sh`, `android.sh --lint`. Subir solo con todo en 0.
- Sin verificar: Windows (las pruebas nuevas lanzan `sh`/`du`/`awk` desde `npm run test:scripts`: primer sitio donde mirar si la CI falla), contenedor Linux, tiempos de CI. No se aplicó `CARGO_INCREMENTAL=0`.
- Guiones: limpieza de la raíz (29 → 9,8 GB), `check.sh` 0, `windows-lint.sh` 0, `android.sh --lint` 0; subido (`db1b3ddd`); worktree retirado. Tras los tres controles `target` queda en 15 GB (macOS + cruce Windows + Android): justo en el umbral de aviso.

## 2026-12-26 — Publicación aplazada por Marc
- «deja lo de la etiqueta y los binarios hasta que yo te diga»: la primera publicación por etiqueta sale de la lista de pendientes hasta instrucción expresa. Prioridad: integrar ramas, auditoría 14 y rondas hasta el 10.

## 2026-12-26 — Tope de tamaño por archivo (pedido por Marc: «evita que este proyecto pueda crear ficheros de 180Gb»)
- Origen no localizado: ahora no hay ningún archivo >1 GiB en el proyecto, el scratchpad ni los temporales; único rastro, un ENOSPC a las 18:51 en `planning/mutacion/rustA14/f14.log`. Sospecha: mutante o prueba en bucle escribiendo hasta el plazo (600 s).
- Hecho: `scripts/file-limit.sh` (`ulimit -f`, 4 GiB, `SEALEDLINES_FILE_LIMIT_KB`), incluido por `functional.sh`, `android.sh`, `windows-lint.sh`, `cargo-tools.sh`; pruebas en `scripts/file-limit.test.mjs` (4); documentado en `BUILD.md` y regla en `AGENTS.md` («Disco»). `check.sh` en curso; subir con salida 0.
- Avisados los cinco agentes en marcha (tope en sus guiones de medida; iOS añade la inclusión en `ios.sh`).
- Pendiente: `linux-container.sh` lo hereda por `functional.sh` (sin verificar); producto: el archivo diario del registro no tiene tope de tamaño (solo rotación y límite de ráfaga) → mirarlo en la auditoría del dominio.
- Tope por archivo: `check.sh` con salida real 0; subido (823c13cf). `android.sh` y `windows-lint.sh` con el tope: sin ejecutar.

## 2026-12-26 22:58 — CI de `db1b3ddd` en rojo solo por `ios / simulator`
- En el runner (Xcode 27.3, iOS 27.2) fallan tres pruebas de la ronda 13 de iOS que aquí pasan en 26.5: `checkedDeliveryIsPaintedWithItsReferenceAndItsPositions` (`PaintedTests.swift:147`), `chosenLanguageIsReadWholeBesideItsLabelOrBelowIt` AX XXXL (`:193`), `coverTakesTheTouchesThatWouldReachWhatItCovers` (`SceneTests.swift:203,208`). Extracto en `planning/ci/ios-db1b3ddd.txt`. El resto de trabajos, verde (incluido Windows con las pruebas nuevas de guiones).
- Encargado al agente de iOS R14 como primera prioridad; integrar aparte en cuanto avise.
- Lección: la subida de iOS R13 se validó solo en 26.5 local; la CI usa 27.2.

## 2026-12-26 23:15 — Android R14 fusionado en local

- Rama `worktree-agent-a50ebfe2e21812342` (11 commits, cabeza `0061b9ad`): A-B1 cerrado (tres pruebas de `FLAG_SECURE` en dispositivo), nueve menores, decisión 0047 (Android), 0023 corregida. Mutación JVM: 1555 mutantes, 1199 muertos, 18 supervivientes equivalentes, 338 no compilan; 12 fuentes de plataforma sin mutar (solo dispositivo; muestra dirigida de 13, mueren 13).
- Defectos arreglados: `BufferUnderflowException` en `CameraFeed` con plano de luminancia corto; hilos de lectura sin tope en actividad exportada (`ReadPool`, 4); `readAllBytes` (API 33) en pruebas.
- `check.sh` y `android.sh --lint` en curso sobre la fusión. Dispositivo: el agente lo pasó (86 pruebas) en un AVD ajeno (`ArmVeilApi35_16k`, solo lectura); yo no lo repito, lo cubre la CI.
- **Incidentes del agente:** (1) `cp -R $(…)/. destino` con sustitución vacía copió `/` hasta ~50 GB antes de pararlo; borrado. Causa probable del tipo de problema que vio Marc. (2) usó la raíz del scratchpad compartido con nombres genéricos y `rm -rf` de carpetas comunes. Reglas nuevas en AGENTS.md.
- La 0047 queda para Android: la rama de Rust B debe usar la 0048.
- Android R14: `check.sh` 0 y `android.sh --lint` 0; subido (d1948508); worktree retirado.

## 2026-12-26 — Rendimiento 1: D1 y M2 corregidos (rama `worktree-agent-a90ffc7d2c47c08bc`, sin fusionar)
- Cinco commits sobre `cb5fa2b6`, cabeza `7a6c1b48`. Decisión 0047; medida parcial en la 0044 y en `planning/mutacion/rustA16/`; sondas y resultados en `planning/rendimiento/d1-medida/`.
- D1: cada paso de una acción restaura el expediente una vez (los casos de uso devuelven lo que guardan y el controlador lo enseña sin recargar) y el recibo se comprueba una vez por entrega y por restauración. M2: `segments()` con `splitn`.
- Medido en tiempo de procesador (máquina muy cargada): restaurar 255 ampliaciones 404 → 155 ms (fuente) y 395 → 150 ms (lector); ronda completa por el controlador con disco real 182 → 72 ms (1–16) y 1005 → 306 ms (33–64); ronda por casos de uso 1823 → 945 ms (129–255).
- Mutación: 1739 mutantes de 14 archivos de `protocol` y `app`, 1012 muertos, 3 supervivientes justificados (uno ya constaba), 724 no compilan. `desktop`: 71 mutantes de las líneas cambiadas, 2 supervivientes, cerrados con prueba y comprobados a mano.
- `sh scripts/check.sh` sobre `7a6c1b48`: salida 0 (`planning/mutacion/rustA16/check-final.log`).
- Sin verificar: Windows, Linux, la aplicación con ventana. Un `VAULT_WRITE` visto una vez en la sonda del controlador sobre el código de antes (rondas 65–128), no reproducido en dos ejecuciones más. `store` solo cambia en `src/tests/compose.rs`.
- Trampa: dos copias del árbol no pueden compartir `CARGO_TARGET_DIR` (se mezclan las unidades de los crates del mismo nombre: una medida «de antes» corrió con código de después). Una carpeta de compilación por copia.

## 2026-12-26 23:35 — D1 + M2 (rendimiento del dominio) fusionado en local

- Rama `worktree-agent-a90ffc7d2c47c08bc` (5 commits, cabeza `7a6c1b48`) fusionada; su decisión renumerada a **0049** (la 0047 es Android; la 0048 queda para Rust B). `check.sh` y `windows-lint.sh` en curso; subir con ambos en 0.
- Una restauración por paso (`begin`/`resume`); el recibo se comprueba una vez por restauración; `segments()` con `splitn`. Ronda por el controlador con disco real: 182→72 ms (1–16 ampliaciones), 1005→306 ms (33–64). Sigue lineal por acción y cuadrático en total: cambia la constante (~2,6×).
- Mutación parcial (`planning/mutacion/rustA16/`): 1739 / 1012 muertos / 3 supervivientes (uno nuevo sin ejecutar: `viewer/verify.rs:336`). En `desktop` solo las líneas cambiadas.
- Toca `desktop`: `handlers/{mod,source,vault,viewer}.rs`, `tests/{mod,stage,restores}.rs`; `store`: solo `tests/compose.rs` → posibles conflictos con la rama de Rust B.
- **Sin resolver:** una de tres ejecuciones largas de la sonda (código de antes) acabó con `VAULT_WRITE` entre las rondas 65 y 128, con la máquina muy cargada; no se repitió. Investigar en `store` (posible defecto intermitente de escritura).
- Trampa: dos copias del árbol no pueden compartir `CARGO_TARGET_DIR`.
- D1+M2: `check.sh` 0 y `windows-lint.sh` 0; subido (ed9d3be6); worktree retirado. Contenedor Ubuntu sin pasar (lo cubre la CI).

## 2026-12-26 23:55 — Arreglo de la CI de iOS: fusión local en curso

- Fusionado `acc0eec4` de la rama de iOS R14 (la rama sigue: medida entera pausada en 177 de 1204). `check.sh` y ShellCheck en curso. `ios.sh` no lo paso yo (simulador único, en uso por el agente): lo pasó él en `acc0eec4` (378 pruebas, iPhone 17 Pro, 26.5; suite verde también en SE 3.ª gen. y 17 Pro Max).
- Causas: (1) Vision lee «у» cirílica U+0443 por «y» → comparación por letra latina de igual trazo (`Painted.letters`); (3) el botón quedaba fuera de una pantalla baja → la prueba desplaza hasta él. (2) `chosenLanguage…` AX XXXL no reproducido en 26.5: lo confirmará la CI (iOS 27.2).
- `scripts/ios.sh`: espera a que `simctl install` funcione (hasta 180 s) y prueba lo compilado; tope por archivo de **64 GiB** porque `xcodebuild build` se cae con menos de 48 GiB (las pruebas sí corren con 4). Trae también el cerrojo y el barrido de huérfanos.
- Arreglo CI de iOS: `check.sh` 0 y ShellCheck 0; subido (158426a1). Falta ver `ios / simulator` en la CI (iOS 27.2).

## 2026-12-27 — verify/ R14 fusionado en local; auditoría 14 de dominio e interfaz lanzada

- Rama `worktree-agent-ae165de33811dc695` (17 commits): V-B1 y V-B2 cerrados, menores 1–9, mutador propio (1808 mutantes, 1753 muertos, 19 equivalentes, 36 que solo mata `tsc`). Límite: 1752 muertos heredados de rondas con el código cambiando; control de 120 al azar remedidos, todos mueren.
- Decisión renumerada por mí de 0047 a **0050** (la 0047 es Android). Guiones de mutación copiados a `planning/mutacion/verify14/`.
- Fusión local hecha; `sh scripts/check.sh` corriendo (`planning/ci/check-verify14.log`). Subir solo con `CHECK_EXIT=0`.
- Sin verificar: Windows/Linux y la página en navegador real. Defecto no corregido que señala el agente: página en blanco si el navegador no puede ejecutar el guion (sin `TextDecoder` o sintaxis posterior).
- Quedan ~190 carpetas `sealedlines-verify-*` pequeñas en `$TMPDIR` de pruebas cortadas.
- Lanzadas auditorías 14 de solo lectura: dominio (`planning/AUDITORIA-14-DOMINIO.md`) e interfaz + guiones (`planning/AUDITORIA-14-UI-GUIONES.md`).
- Rust B sigue midiendo (507 de 981 de la tanda final; decisión 0048); iOS R14 sigue con la medida entera.

- 2026-12-27: verify/ R14 subido como `f7b500d8` con `check.sh` = 0 (`planning/ci/check-verify14.log`). Worktree retirado. Pendiente: aviso en la página cuando el guion no puede ejecutarse; CI de esta subida (incluye iOS 27.2).

## 2026-12-27 — Auditoría 14 de interfaz y guiones: 9 / 8 (arquitectura / código)

- Informe: `planning/AUDITORIA-14-UI-GUIONES.md` sobre `f7b500d8`. Interfaz 9/9 (0 bloqueantes, 7 menores: A1, C1–C5 y 11 mutantes vivos); guiones 10/8 (bloqueante B1: `file-limit.sh` no cubre `dependencies.sh`, `package.mjs`, `rebuild.mjs`, `sbom.sh`, anfitrión de `linux-container.sh` ni dos pasos de cargo de `check.yml`; menores G1–G7 y 8 mutantes vivos).
- Lanzados dos agentes de arreglo en worktrees propios: interfaz (solo `ui/`) y guiones (`scripts/` salvo `verify-html/`, `lint/`, `check.yml`, `BUILD.md`). Un tercero añade el aviso de la página del verificador cuando el guion no arranca.
- Tras integrarlos: repetir auditoría de interfaz y guiones.

- 2026-12-27: aviso de la página de verify/ cuando el guion no arranca (rama `worktree-agent-ac0721d9fb3dd2258`, commits `fc752b64`, `6b3645c7`) fusionado en local; `check.sh` corriendo (`planning/ci/check-aviso.log`), subida condicionada a `CHECK_EXIT=0`. Traducciones de `cannotRun` (ca, va, eu, gl, aranés) sin revisar por nativos. Sin verificar en navegador antiguo real ni lector de pantalla.

## 2026-12-27 — Auditoría 14 del dominio: 9 / 9

- Informe: `planning/AUDITORIA-14-DOMINIO.md` sobre `f7b500d8`. Bloqueante B1: 10 de 44 mutaciones a mano sobreviven (órdenes de comprobación y enteros literales en llamadas, que la medida de la 0044 no genera). Tres menores de arquitectura y nueve de código. Sin defectos funcionales ni de seguridad en producción.
- Punto (a): el archivo diario sin tope no es defecto por sí solo, pero los cierres de operación saltan el límite de ráfaga y `docs/OBSERVABILIDAD.md:133` no se sostiene.
- Lanzado agente R15 del dominio (worktree propio): cierra todo, añade dos operadores (orden de comprobaciones, enteros en llamadas), mide los cuatro crates y pone tope de bytes al archivo diario. Guiones en `planning/mutacion/rustA17/`.
- 2026-12-27: aviso de la página subido como `d178072f` con `check.sh` = 0; worktree retirado.
- 2026-12-27: CI de `158426a1` vuelve a fallar en `ios / simulator` (iOS 27.2); registro aún no disponible (ejecución en curso por macOS Intel). Leerlo al terminar y arreglar.

## 2026-12-27 — Interfaz R14 (arreglos de la auditoría 14) fusionada en local

- Rama `worktree-agent-aa0477a6f8c937da3`, 8 commits, solo `ui/src`. A1, C1–C5 cerrados; los 11 mutantes vivos mueren; 16 mutantes propios mueren. 423 pruebas.
- Cambios visibles: «Revisar tramo continuo» ya no se deshabilita por falta de orden de fecha (responde el núcleo con `import_date_order`); cantidades con separador de millares en todas partes; singular concordado en los siete idiomas (eu «ditu» y aranés «contie» sin revisión nativa).
- `check.sh` corriendo (`planning/ci/check-ui14.log`); subida condicionada a `CHECK_EXIT=0`.
- Abierto: con el almacén bloqueado y la misma pantalla, el panel de coacción queda oculto pero no cerrado en el estado (comportamiento previo); recuperar el botón deshabilitado sin repetir la regla exigiría `can_prepare` en la proyección (Rust).
- 2026-12-27: interfaz R14 subida como `579e3614` con `check.sh` = 0; worktree retirado.
- 2026-12-27: CI de `158426a1` roja solo en iOS 27.2 con 5 fallos: `MeasuresTests.swift:143,202,300` (dan por supuesto el tamaño de pantalla de un modelo) y `PaintedTests.swift:193` (idioma con AX XXXL). Extracto en `planning/ci/ios-158426a1.txt`. Encargado al agente de iOS como prioridad (las pruebas deben fijar su propio tamaño). El resto de trabajos, verde.

## 2026-12-27 — Guiones R14 (arreglos de la auditoría 14) fusionados en local

- Rama `worktree-agent-a1241f2de40f2e7b5`, 12 commits. B1 y G1–G7 cerrados; todas las mutaciones del auditor mueren (una equivalente: mover la inclusión en `check.sh`). Nuevos: `scripts/limited.sh`, `scripts/ignored-test.sh`, `scripts/file-limit-coverage.test.mjs` (falla si un control nuevo queda sin tope), `lint/borders.test.js`.
- `package` y `rebuild` se lanzan ahora con `sh scripts/limited.sh node …` desde `package.json`. Riesgo sin verificar: que npm encuentre `sh` en Windows (cmd.exe); lo dirá la CI.
- Controles tras la fusión corriendo: `check.sh`, `shellcheck.sh`, `windows-lint.sh` (`planning/ci/check-guiones14.log`); subida solo con los tres en 0.
- No lanzados: `linux-container.sh` (tocado: tope en anfitrión y en contenedor), `ios.sh`, `android.sh`, `sbom.sh`. Pasar el contenedor de Ubuntu cuando la carga lo permita.
- 2026-12-27: guiones R14 subidos como `74a72aa3` (check, ShellCheck y cruce a Windows = 0); worktree retirado. Lanzado `linux-container.sh` (`planning/ci/linux-guiones14.log`).
- 2026-12-27: lanzadas reauditorías (auditoría 15, solo lectura) sobre `74a72aa3`: interfaz + guiones (`planning/AUDITORIA-15-UI-GUIONES.md`) y Android + verify (`planning/AUDITORIA-15-ANDROID-VERIFY.md`).
- 2026-12-27: `linux-container.sh` sobre `74a72aa3` = 0 (`planning/ci/linux-guiones14.log`), con el tope dentro del contenedor.
- 2026-12-27: segundo arreglo de la CI de iOS (`1f6a7d94` del agente, solo pruebas Swift: `Mounted.fit` ajusta la ventana a los márgenes del sistema) traído a main y subido. No ejecuté `ios.sh` yo (simulador único ocupado); el agente lo pasó en 0 en dos modelos con 26.5. Lo decide la CI en 27.2. Conocido: con menos de ~330 puntos útiles y la letra mayor, el nombre del idioma se parte en dos líneas.

## 2026-12-27 — Auditoría 15 de interfaz y guiones: 9 / 9, sin bloqueantes

- Informe: `planning/AUDITORIA-15-UI-GUIONES.md` sobre `74a72aa3`. Los hallazgos de la 14 están cerrados salvo G4, G5 y G6 a medias. 126 mutaciones: las 19 antiguas mueren; de 107 nuevas sobreviven 49. Menores nuevos: U1 (panel de coacción oculto sin cerrar), U2 (tres textos de catálogo), U3 (25 ramas sin aserción), U4; G-N1, G-N3–G-N7.
- Causa de fondo: `ui/` y los guiones nunca se han medido enteros por mutación; cada auditor encuentra supervivientes nuevos.
- Lanzados dos agentes R15 en worktrees: interfaz (medida entera con mutador sobre la API de TypeScript, decisión 0051, guiones en `planning/mutacion/ui15/`) y guiones (medida entera de .mjs y .sh, decisión 0052, `planning/mutacion/guiones15/`).
- `AGENTS.md`: añadida la salvedad de `ios.sh` (64 GiB) a la regla del tope de 4 GiB, que el auditor señaló como contradicción.

## 2026-12-27 — Auditoría 15 de Android y verify: Android 9,5 / 10; verify 9,0 / 10 (código / arquitectura)

- Informe: `planning/AUDITORIA-15-ANDROID-VERIFY.md` sobre `74a72aa3`. Lo de la 14 cerrado en las dos partes. Ningún defecto visible hoy; faltan pruebas.
- Android: menor A-N1 (`Presenter.java:260-261`, invalidar/vaciar intercambiables sin que falle nada; no equivalente). La medida no genera intercambio de sentencias.
- verify: bloqueante V-B3 (la política de contenido solo se prueba contra sí misma; una página que no arranca pasaría y `release.yml` la publicaría) y menores V-N1…V-N5. Tres juicios de la 0050 no se sostienen.
- Lanzados dos agentes R15 en worktrees: verify (pasada completa sin herencia, incluye `scripts/verify-html/`; guiones en `planning/mutacion/verify15/`) y Android (operador de intercambio, solo JVM; `planning/mutacion/android15/`). Al agente de guiones se le ha quitado `scripts/verify-html/` del alcance.
- En marcha ahora: dominio R15, interfaz R15, guiones R15, verify R15, Android R15, iOS R14 (medida) y Rust B R13 (medida).

## 2026-12-27 — iOS: lo que dejó abierto la decimotercera auditoría (rama `worktree-agent-a2402a83c648be010`, sin integrar entera)

- **Mutación entera y sin herencia (p5)**: 1438 mutantes, 1195 muertos, 14 supervivientes, 229 no compilan, 0 sin medir; tras dos arreglos quedan 12 (5 equivalentes, 7 que piden un iPhone). Antes: 1530 / 1178 / 130 / 222. Resultados en `planning/mutacion/ios/p5/`; cifras y supervivientes uno a uno en la 0046.
- **Código**: costuras de la cámara (`DeviceCamera.Device`, `Lens`, giro, pregunta del permiso), `FileSource` de una lectura con `Scope`, colores `0xRRGGBB`, `measurableWidth`, campo de la referencia de 44 puntos, lectura con letra de accesibilidad con la imagen arriba.
- **Pruebas**: 378 en 42 grupos. Portapapeles sin cargar el contenido (se colgaba 1 de cada 5); medidas en la ventana (`MeasuresTests`); pruebas pintadas independientes del modelo (`Mounted.fit`, letras de igual trazo).
- **`scripts/ios.sh`**: turno único (`lockf` sobre `/tmp/sealedlines-ios.lock`, `IOS_LOCK_WAIT`), barrido de `SealedLinesVerify-<pid>` huérfanos, espera a que el simulador instale, tope de 64 GiB por archivo (Xcode se cae con 32 o menos).
- **Comandos y resultados**: `sh scripts/ios.sh` → 0 (iPhone 17 Pro e iPhone SE 3.ª gen., iOS 26.5); `sh scripts/check.sh` → ver informe del agente; `sh scripts/shellcheck.sh` → sin avisos; `npm run architecture -- --enforce` → 0; `node --test scripts/architecture/*.test.mjs` → 101.
- **Sin comprobar**: iOS 27.x (solo la CI); nada en un iPhone (sección 10 de `docs/VERIFICACION-MANUAL.md`, sin ejecuciones); capturas AX5 de la lectura sin rehacer; el selector de idioma mide 34 puntos de alto táctil (control del sistema).
- **Próximo paso**: integrar la rama, ver la CI en iOS 27.2, auditoría 14 de iOS.

## 2026-12-27 — CI verde en `df3fe284`; iOS R14 fusionado en local

- CI de `df3fe284`: los 17 trabajos en verde, incluido `ios / simulator` en iOS 27.2 (arreglo de márgenes) y el empaquetado en Windows con `sh scripts/limited.sh`.
- iOS R14 (`worktree-agent-a2402a83c648be010`): medida entera sin herencia (p5): 1438 mutantes, 1195 muertos, 229 no compilan, 14 supervivientes → 12 justificados (5 equivalentes, 7 solo en iPhone real, con casilla en `docs/VERIFICACION-MANUAL.md` §10). AX5 en la lectura arreglado (imagen arriba fija). Campo de referencia a 44 puntos. Pruebas del portapapeles debilitadas (ya no leen el texto real: el servicio del simulador se cuelga).
- Controles tras la fusión corriendo: `check.sh`, `shellcheck.sh`, `ios.sh` (`planning/ci/check-ios14.log`); subida solo con los tres en 0.
- Abierto en iOS: zona táctil del selector de idioma (34 puntos en fila de 44); capturas AX5 sin rehacer; nada ejecutado en iPhone real.
- Siguiente: auditoría de iOS tras la subida.

## 2026-12-27 — Android R15 entregado (pendiente de integrar tras los controles de iOS)

- Rama `worktree-agent-a38f25edddc0efbe1`, 3 commits (`7f04af08`, `46508461`, `5b994daa`), solo pruebas y la 0047. A-N1 cerrado; hueco de `LanguagesTest` cerrado; operadores `swap` y `order`: 192 generados, 78 no compilan, 24 muertos, 90 equivalentes justificados. Dos órdenes no equivalentes nuevos con prueba (`Presenter.show()`, `CameraLifecycle.end()`).
- Controles del agente: `android.sh --lint` 0, `check.sh` 0. Pruebas de dispositivo no ejecutadas; 12 fuentes de plataforma sin mutar (tabla de 24 pares en la 0047, nueve sin prueba).
- Guiones en `planning/mutacion/android15/`.
- Integrar cuando acabe `planning/ci/check-ios14.log`.

- 2026-12-27: iOS R14 subido como `1ee8b85b` (`check.sh`, `shellcheck.sh` e `ios.sh` = 0; `planning/ci/check-ios14.log`); worktree retirado. Android R15 fusionado en local, controles corriendo (`planning/ci/check-android15.log`). Lanzada auditoría 15 de iOS (`planning/AUDITORIA-15-IOS.md`), con un único simulador propio y en serie.

## 2026-12-27 08:30 — Reanudación tras el límite de uso

- Android R15 subido como `9fcf8630` (`check.sh` y `android.sh --lint` = 0; `planning/ci/check-android15.log`); worktree retirado.
- CI de `1ee8b85b`: falló solo `android / device` (una prueba de dispositivo, sin nombre en el registro; en `9fcf8630` el mismo trabajo pasa → inestable bajo carga, pendiente de localizar con el informe del emulador). CI de `9fcf8630`: todo verde salvo `native (macos-26-intel)`, cancelado por plazo de 60 min del ejecutor; relanzado.
- Los agentes cortados por el límite (dominio R15, Rust B R13, guiones R15, verify R15, interfaz R15, auditoría 15 de iOS) se reanudan por mensaje; ramas con trabajo sin confirmar en verify (3), dominio (1) e interfaz (6).
- 2026-12-27 08:40: reanudados por mensaje los seis agentes cortados; a Rust B se le añaden los operadores de intercambio y de enteros en llamadas. Lanzada auditoría 16 de Android (`planning/AUDITORIA-16-ANDROID.md`), solo JVM, que además busca la prueba de dispositivo inestable.
- 2026-12-27: Marc pide dejar el simulador de iOS para el final. Auditoría 15 de iOS: sigue sin simulador (lectura, `crates/ios`, lista de mutaciones Swift pendientes, notas provisionales). `ios.sh` y la mutación de Swift se agrupan al final.

## 2026-12-27 — Auditoría 15 de iOS (provisional): 10 / 9

- Informe: `planning/AUDITORIA-15-IOS.md` sobre `9fcf8630`. Provisional: 5 de 35 mutaciones de Swift ejecutadas antes de parar el simulador (orden de Marc); las 9 de `crates/ios` ejecutadas. Simulador del auditor apagado y borrado; ninguno arrancado.
- B1: ninguna prueba distingue ancho de alto de una imagen de la cámara (todas cuadradas). Siete menores (orden vaciar/`requests.next()` en `Presenter.swift:162-163`, modificadores de vista sin prueba, `lib.rs:48`, `Format.swift:7-8`, `LocalClipboard.swift:14`, cerrojo de `ios.sh`, restos).
- Lanzado agente R15 de iOS en worktree, SIN simulador: arregla, compila con `build-for-testing` y deja las pruebas de Swift sin ejecutar. El cerrojo de `ios.sh` es del agente de guiones.
- PARA EL FINAL (con un solo simulador, en serie): ejecutar `ios.sh` sobre la rama de iOS R15, las 30 mutaciones pendientes M04–M33 y la medida de los operadores nuevos del mutador de iOS.

## 2026-12-27 — Auditoría 16 de Android: 10 / 9,0, sin bloqueantes

- Informe: `planning/AUDITORIA-16-ANDROID.md` sobre `9fcf8630`. A-N1 y el hueco de idiomas cerrados. Cinco menores: A16-N1 (`android.sh` limpia los diálogos antes de compilar → causa del fallo de `android / device` en la CI de `1ee8b85b`; el guion no nombra la prueba fallada), A16-N2 (paso por el hilo del núcleo sin prueba), A16-N3 (excepción de pega más estrecha que la del puente), A16-N4 (defecto real: `Languages.position` con listas de idiomas), A16-N5 (sin casillas manuales de Android). 35 mutantes nuevos: 7 sobreviven.
- Lanzado agente R16 de Android en worktree (solo JVM, sin emulador; operadores nuevos en `planning/mutacion/android16/`). Avisado el agente de guiones del reparto de `android.sh`.

## 2026-12-27 — Dominio: cierre de la auditoría 14 (rama `worktree-agent-a9adc1ae8cda65446`, sin fusionar)

- Cerrados el bloqueante, los tres menores de arquitectura, los nueve de código y las siete afirmaciones. Detalle en `docs/decisions/0044…`, «Cierre de la auditoría 14 del dominio».
- Medida: dos operadores nuevos (`order`, `callint`), guiones en `planning/mutacion/rustA17/`. Sobre `419e6e1c`, entera y sin herencia: 8072 generados, 2668 no compilan, 5309 mueren, 94 sobreviven, 1 inviable, 0 plazos. De los 94: 32 de `order` equivalentes uno a uno, 47 equivalentes o sin ejecutar, 15 cerrados con prueba después (no remedidos enteros; siete comprobados a mano).
- Defectos de prueba encontrados por la medida y cerrados: la ampliación de otro recibo firmada por la misma clave (`viewer/mod.rs`, `same_receipt`) y la segunda entrega inicial en `app` no tenían prueba.
- Cambios observables: ventana de ráfaga deslizante, cierres de operación limitados, tope de 64 MiB por archivo diario (`capped_lines`), `health()` por registro, `request.rejected` sin `document`/`kind`, `import.date_order_rejected` con `reason`.
- Controles tras fusionar `main` (`9fcf8630`): `cargo fmt --check` 0, Clippy 0, `cargo test --workspace --locked` 0, `check.sh` 0, `windows-lint.sh` 0 (`planning/mutacion/rustA17/check-final.log`). Linux y Windows sin ejecutar.
- `crates/desktop` no necesita cambios. Próximo paso: fusionar la rama y auditar.
- 2026-12-27: dominio R15 fusionado en local (`check.sh`, `windows-lint.sh`, `linux-container.sh` corriendo; `planning/ci/check-dominio15.log`; subida solo con los tres en 0). Pendiente tras subir: remedir los 6 mutantes de `diagnostics/config.rs` que el agente no comprobó uno a uno y lanzar la auditoría 16 del dominio.

## 2026-12-27 — Auditoría 16 de Android, primer cierre

- A16-N1 a N4 cerrados: la limpieza de diálogos ocurre justo antes de pruebas instrumentadas y al abrir actividades; Gradle muestra los casos fallidos; `Languages.position` conserva solo la primera preferencia completa; pruebas del paso entre hilos y del tipo de excepción JNI.
- Añadidas casillas manuales para teléfono Android y aclaración en la decisión 0047. El cambio está en `main` (`6826b8ef`) y publicado.
- `PATH="$HOME/.cargo/bin:$PATH" sh scripts/android.sh --lint`: 376 pruebas JVM, Android Lint, núcleo en tres ABI y APKs de app/prueba; correcto. `sh scripts/shellcheck.sh`: correcto. `git diff --check`: correcto.
- En emulador Android API 35, `PATH="$HOME/.cargo/bin:$PATH" ANDROID_SERIAL=emulator-5554 sh scripts/android.sh --lint --device` terminó con código 0: Android Lint correcto, 89 pruebas instrumentadas ejecutadas y una omitida porque el dispositivo no conserva la preferencia de idioma del sistema. APK SHA-256 `6832ae61fda5ac21f8bc28b8d5b9700b77b0152f33322375a71b9325eac3ff88`. Emulador cerrado al terminar.
- Continúa pendiente: teléfono/cámara reales, TalkBack y firma de distribución. El primer intento de compilación eligió Homebrew Rust y falló sin `std` Android; al anteponer el toolchain fijado de rustup, las compilaciones y pruebas pasaron.
- Próximo: completar los trabajos de mutación ya empezados; dejar iOS para el final, como pidió Marc.

## 2026-12-27 — iOS R15 preparado sin simulador

- Commits locales `7d4d965`, `b074c25` y `e18c698` en `worktree-agent-add48b53dd57ad3d5`: selector de idioma UIKit accesible, transición VoiceOver inyectable, limpieza de envoltorios, formato acotado a las conversiones usadas y pruebas actualizadas. La prueba afirma opciones, selección, etiqueta y valor VoiceOver y alto táctil mínimo; guía y lista manual reflejan el botón de 44 puntos.
- `PATH="$HOME/.cargo/bin:$PATH" gtimeout --signal=TERM --kill-after=30s 1800s sh scripts/ios.sh --core`: correcto; núcleo para iPhone ARM64 y simulador ARM64/x86_64, siete exportaciones por segmento.
- `xcrun swift-format lint --strict --recursive mobile/ios`: correcto. `xcodebuild build-for-testing ... -destination 'generic/platform=iOS Simulator' ...`: `TEST BUILD SUCCEEDED`; compiló app y pruebas sin ejecutar ni arrancar simulador. Repetido tras añadir las aserciones del selector, salida 0.
- En `main`, `323a71d` prueba que cambiar de pantalla llama una vez al punto de acceso de VoiceOver. Lint y compilación genérica de app/pruebas correctos. El primer build incremental con `-quiet` informó un error de `SwiftCompile` en `Theme.swift` sin diagnóstico del compilador; el reintento completo terminó `TEST BUILD SUCCEEDED`. Queda pendiente su ejecución en simulador y CI.
- Pendiente al final: `sh scripts/ios.sh` completo con pruebas de simulador y las mutaciones Swift pendientes de R15.
- 2026-12-27: los commits locales de iOS se integraron y publicaron por `main` como `8eb41445` tras la compilación genérica. Actions `52094552596` está pendiente; la ejecución local de simulador y mutaciones Swift sigue para el final.

## 2026-12-27 — Interfaz R15 integrada y publicada

- La rama `worktree-agent-ae87179f827c1d6ed` se integró en `main` como `06c495ba` y se publicó. README, resultados y decisión 0051 describen el cierre por mutación y los límites.
- `sh scripts/check.sh` en el árbol R15: código 0. Pasaron Prettier, ESLint, TypeScript, 480 pruebas Vitest, 70 pruebas de Verify CLI, 60 de la página, 284 pruebas de scripts y 5 de lint, arquitectura, contraste, inventario, interoperabilidad, Clippy, `cargo test --workspace --locked` (con 4 ignoradas) y prueba release; `cargo audit` sin vulnerabilidades, `cargo machete` sin dependencias sin uso y `npm audit` sin vulnerabilidades.
- Mutación: 5.504 generados, 2.781 detenidos por tipos, 2.475 por pruebas, 6 plazos confirmados al repetirlos, 17 detenidos por lint y 225 supervivientes. Repetidos los 30 de `main.tsx` en la rama con la prueba de raíz aislada: dos dejan de sobrevivir; quedan 223 justificados y ninguno pendiente.
- Commit adicional publicado: `fa37ccca` (prueba del elemento raíz ausente aislada). CI del merge `06c495ba` pendiente; lectura de pantalla en navegador real y lectores de pantalla no ejecutada.
- Continúan la mutación de guiones R15, Rust B R13 y las pruebas finales de iOS en simulador; mantener iOS para el final.

## 2026-12-27 — Corrección del control de capas SwiftUI

- La lista arquitectónica de APIs permitidas de UI estaba desfasada respecto al selector de idiomas iOS R15: conservaba cinco permisos sin uso y omitía 15 APIs presentes en Swift. Se sincronizó con las fuentes actuales.
- `node --test scripts/architecture/layers-allowed.test.mjs`: 14/14; `npm run architecture -- --enforce`: cero incumplimientos en Swift, Rust y contratos; `npx prettier --check scripts/architecture/layers-allowed.mjs`: correcto.
- `sh scripts/check.sh`: código 0 en `main`; pasaron formato, lint, tipos, UI, Verify CLI/HTML, scripts, arquitectura, accesibilidad, inventario, interoperabilidad, Clippy, pruebas Rust bloqueadas, release, auditorías Rust/npm y `cargo machete`. Cuatro pruebas Rust siguen ignoradas por sus requisitos declarados.
- Próximo: revisar CI del arreglo y continuar los trabajos de mutación pendientes; simulador y mutaciones iOS quedan para el final.
