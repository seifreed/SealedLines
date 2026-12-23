# Resultados de evaluación

2026-12-22. Revisión de código ejecutada: `8619ed3d3e41a85018864f4c09bcf75593860e78`. Todos los datos son sintéticos. Los informes de esta revisión se conservan en [evidence/](evidence/); los cambios documentales posteriores no se atribuyen a aquellos binarios. No hay publicación de producto ni envío de candidatura.

| Bloque | Evidencia ejecutada | Límite pendiente |
|---|---|---|
| V01, V13 · Formato | Cinco esquemas, muestras fijas, límites, duplicados, tipos y campos rechazados | No equivale a origen auténtico |
| V02–V12 · Recibos y visor | Firmas interior/exterior, selección exacta, huecos, continuidad, conflictos, duplicados, 256 posiciones y casos nuevos | Cotejar la primera referencia corresponde a las personas |
| V14–V18 · Consentimiento | Aceptar/denegar, acumulado, confirmación total, caducidad, cancelar/reactivar, recibo estable y reintento | Ensayo humano en otros sistemas |
| V19–V21 · Persistencia | Dos almacenes SQLCipher, procesos independientes, rollback, migraciones, outbox, cortes de proceso antes/después del commit, diario inspeccionado y SQLITE_FULL por límite de páginas | Corte eléctrico durante fsync y volumen físicamente lleno |
| V22–V23 · Privacidad | Rol comprobado en Rust, proyecciones positivas, vista privada ausente del DOM, bloqueo y caducidad del controlador | Suspensión/bloqueo físico de sesión de los tres sistemas |
| V24 · Accesibilidad | Nueve pruebas UI, axe estructural, foco/diálogo, 19 pares de texto CSS ≥4,5:1 y recorrido nativo macOS con teclado y zoom al 200 % | Lector de pantalla, regreso nativo al 100 % y renderizado completo en otros sistemas |
| V25 · Sin conexión | Núcleo Linux y lectura de archivos en contenedor sin red; recursos locales/CSP; sin TCP/UDP observados durante el ejemplo macOS | Recorrido de instalación y ambos modos desconectados en cada equipo limpio |
| V26–V27 · Ciclo de vida y modos | Eliminación local, referencia recibida conservada, rechazo de acciones de otro modo, bloqueo concurrente y reinicio nativo macOS | No borra copias ni exportaciones de terceros |
| V28, IMP-01–18 · Importación | Cinco TXT sintéticos, perfiles Android/iOS, UTF-8/BOM/CRLF, barreras, búsqueda, tramos y revisión | Exportaciones nuevas de teléfonos reales identificados; no soporte universal de WhatsApp |
| Interoperabilidad de implementación | Rust ↔ Identity Common TS con claves efímeras, recibo literal y 01 privado | No implica todos los perfiles posibles de SD-JWT |
| Herramientas | Formato, tipos, Rust bloqueado, Clippy, cargo-audit 0.23.0, cargo-machete 0.10.1, npm audit/outdated y eol-cli | Revisar también bibliotecas nativas antes de distribuir |

## Recorrido nativo con archivos

Se compiló en modo release la revisión indicada con un sabor de ensayo: nombre, título, identificador y directorio de datos propios, según [BUILD.md](../BUILD.md). El núcleo, la lógica y las capacidades son los del producto; no se abrieron almacenes ordinarios ni documentos reales. El preparador de desarrollo creó dos bases vacías con la frase pública exclusivamente sintética del ejemplo.

1. La fuente desbloqueó su almacén e importó el TXT Android ficticio mediante el selector nativo. Revisó los tres mensajes, confirmó las advertencias y eligió únicamente 03; ninguna posición venía marcada. La previsualización mantuvo 01 y 02 privados. Guardó la entrega inicial mediante el diálogo nativo.
2. El visor abrió esa entrega en su almacén independiente. Antes de incorporarla solo recibió un resumen sin cuerpos. Después mostró 03 y dos huecos, con el cotejo externo pendiente. Generó y guardó una petición local exclusivamente para 02.
3. Se cerró y volvió a abrir la aplicación. La fuente recuperó su expediente, abrió la petición y vio 02 como nuevo, 03 ya autorizado y 01 privado. Guardó la ampliación con el mismo recibo.
4. El visor recuperó su petición tras el reinicio, incorporó la ampliación y resaltó solo 02. Conservó 03 y mantuvo 01 privado. La petición quedó satisfecha; pedir el anterior de 03 pasó a estar desactivado porque ya era visible.
5. Reabrir la misma ampliación mostró «Ya se había comprobado. No se ha modificado el expediente», sin resaltar otra vez el contenido.

Las huellas y tamaños de los tres archivos están en [native-files-8619ed3.json](evidence/native-files-8619ed3.json). Esos mismos archivos pasaron el lector de interoperabilidad Rust en macOS y en Linux ARM64 con `--network none`. Los archivos no se publican como nuevos contratos de formato ni sustituyen las muestras fijas.

En un ensayo nativo anterior de `70b2fd2`, el botón de zoom produjo un aumento observable al 200 % y se completó el ejemplo con Tab/espacio. La herramienta de UI dejó de localizar la ventana en las comprobaciones complementarias (`cgWindowNotFound`): no se acreditan por ello el regreso nativo al 100 %, una nueva denegación/cotejo por GUI o el bloqueo físico. Las transiciones del controlador y las llamadas de zoom sí tienen pruebas automatizadas. No se atribuye una causa al fallo de la herramienta.

## Plataformas, paquetes y reconstrucciones

| Destino | Pruebas y ejecución | Paquetes y reconstrucciones | Cobertura pendiente |
|---|---|---|---|
| macOS 27.3 ARM64 | 39 pruebas Rust correctas, nueve UI, Clippy, tipos, compilación y recorrido nativo descrito | App/DMG, sello ad hoc completo verificado; dos clones limpios coinciden en ejecutable y web | macOS 15, otros equipos, lector y suspensión física |
| Ubuntu 26.04 ARM64 en Docker | 38 pruebas Rust correctas, nueve UI, Clippy, tipos, compilación e intercambio; núcleo también sin red | Deb con cuatro dependencias nativas comprobadas; dos clones limpios coinciden en ejecutable y web | Escritorio instalado, Ubuntu 24.04 x64 y eventos reales de logind |
| Windows x64 | Tipo de las ramas DACL/MoveFileExW comprobado con destino MSVC en módulo aislado | NSIS offline configurado | Enlazado, instalador y ejecución nativa; no se declaran superados |

La prueba cruzada está ignorada en la suite por defecto y se ejecutó expresamente para las cuatro parejas disponibles: macOS→macOS, macOS→Linux ARM64, Linux ARM64→macOS y Linux ARM64→Linux ARM64. Las cinco parejas que necesitan Windows permanecen pendientes. Esta matriz de núcleo/archivos no equivale a nueve recorridos GUI de instalaciones limpias.

Los informes y las huellas de paquetes están en [REPRODUCIBILITY.md](../REPRODUCIBILITY.md). La igualdad comprobada comprende ejecutable previo al empaquetado y manifiesto web, en directorios independientes con el mismo host/SDK por destino; no instaladores ni máquinas físicas distintas. Inventario automático: 432 componentes macOS y 470 Linux, cero declaraciones o textos faltantes detectados; esquema CycloneDX 1.6 validado. Los paquetes incluyen LICENSE, NOTICE, SBOM y avisos. Eso no sustituye la revisión de redistribución.

## Rendimiento

Diez muestras en memoria, Apple M5 Max con 128 GiB: importación de 10 MiB/40.960 registros, mediana 78,18 ms y máximo 85,52 ms; verificación de 256 mensajes cortos, mediana 2,18 ms y máximo 2,40 ms. Receta: `cargo run --release --locked -p sealedlines-protocol --example measure`. No acredita tiempos de interfaz, E/S, desbloqueo ni el equipo de referencia de cuatro núcleos y 8 GiB. El monitor de energía macOS inicia en una prueba nativa; no se suspendió el equipo físicamente.

## Puertas de candidatura

- GitHub Actions no inicia jobs por pagos fallidos o límite de gasto de la cuenta. Confirmado en el run 50914718946; el run de la revisión candidata 50919896922 también falló antes de ejecutar pasos. No se ha modificado la facturación. Windows y la matriz remota siguen sin resultados.
- Faltan instalaciones limpias Windows/Linux, mínimos de sistema, suspensión real, lector de pantalla y teléfonos con exportaciones ficticias nuevas.
- No hay cinco participantes disponibles ni un resultado de usabilidad inventado. Objetivo de cuatro de cinco en cinco minutos pendiente. El guion de 90 segundos está en [VALIDACION.md](VALIDACION.md); no hay grabación ni candidatura enviada.
- SQLCipher/OpenSSL integrados no alcanzan los dos parches nativos más recientes según [decisión 0005](decisions/0005-motor-sqlcipher.md). Los wrappers publicados son los últimos estables verificados; la diferencia sigue abierta.
- Inventario y avisos automáticos no sustituyen revisión de redistribución, fuentes MPL, términos de SDK y runtime WebView2 de un instalador Windows real. Sin certificados de distribución ni notarización disponibles.

No se recomienda usar conversaciones reales ni distribuir una candidata antes de cerrar estas puertas. Las instrucciones para continuar están en [BUILD.md](../BUILD.md) y [REPRODUCIBILITY.md](../REPRODUCIBILITY.md).

## Cambios de candidatura · 2026-12-22

La cabecera del visor distingue pendiente/cotejado/discrepancia sin desplegar detalles y mantiene cerca el límite sobre autoría y completitud. Tres pruebas nuevas recorren el formulario con teclado y comprueban el bloqueo visual de ampliaciones. Doce pruebas UI, tipos, producción web y 19 pares de contraste correctos; npm audit sin vulnerabilidades y npm outdated sin actualizaciones. Lector de pantalla nativo pendiente. Los informes de binarios anteriores siguen ligados a sus revisiones originales.

Demo y exposición: 41 pruebas Rust y 16 UI correctas en macOS. El controlador ensaya denegación sin respuesta, autorización, dos discrepancias con el verificador real, snapshot/referencia intactos, archivos del destinatario y reinicio/salida sin persistencia. El cálculo Rust cubre 256/3 (98,83 % privados), cero y extremos. La interfaz comprueba decisiones con teclado, acciones del motor y retorno de foco. Suite completa, Clippy, audit, machete e intercambio correctos. La nueva GUI instalada queda pendiente de compilar/ejecutar; no se atribuye a los binarios antiguos.

Receta reforzada: cinco escenarios aislados comprueban target heredado, revisión prevista, ejecutables diferentes, proceso fallido e informe ausente. El fallo conserva evidencia y devuelve código distinto de cero. Las pruebas funcionales y las consultas de dependencias quedan separadas, con check.sh como agregador. No se modifican Actions ni su bloqueo externo en este avance.

SealedLines Verify: ocho pruebas Node superadas en macOS y en Linux ARM64 con red de contenedor deshabilitada. Admite casos fijos y emisiones Rust nuevas, comprueba los dos niveles de firma con una implementación independiente y conserva los contratos originales. Instalación aislada: diez dependencias npm, sin Rust/Tauri. Suite completa correcta: 41 Rust, 16 UI, ocho del verificador, recetas, intercambio, contraste y auditorías; inventario macOS actual 438 componentes sin declaraciones/textos faltantes detectados. La herramienta es una auditoría sin persistencia de archivos explícitos, no una importación de solicitudes al estado local del visor ni una auditoría humana externa.

## Presentación y evaluación de la revisión 51beb26

App/DMG macOS reconstruidos desde árbol limpio; codesign completo correcto. La nueva receta de dos clones reales confirma ejecutable y manifiesto web iguales, sin target compartido. Informes [paquete](evidence/macos-package-51beb26.json) y [reconstrucción](evidence/macos-rebuild-51beb26.json). Los informes 8619ed3 de las secciones anteriores se mantienen como históricos y no se atribuyen al código nuevo.

La nueva demo instalada no se acredita: el controlador de UI falló con elementHasNoFrame, una lectura AX agotó el tiempo y otra captura devolvió cgWindowNotFound. Se prepara la lista de dos capturas sin inventar imágenes; la portada enlaza esa cobertura pendiente. Los recorridos nativos previos siguen limitados a sus revisiones.

Preparados el guion de 90 segundos, protocolo de piloto de cinco y ronda de 15–20, plantilla vacía, referencia SUS castellana y estructura de artículo. Participantes actuales: cero; sin invitaciones, grabación, publicación académica ni envío. EOL reconfirmado: Rust 1.100.1 y Node 26.15.1 mantenidos; OpenSSL del catálogo 4.1.1 frente al integrado 4.1.0, y rusqlite 0.44 sigue siendo el wrapper publicado. SQLCipher-src 4.22 existe; la excepción nativa no se cierra.

### Cierre de evidencia disponible · código 51beb26

Ubuntu 26.04 ARM64: 40 pruebas Rust y 16 UI correctas, Clippy, tipos, producción web, intercambio y deb ejecutados. Verify pasó sus ocho pruebas también en Linux sin red. Dos clones Linux nuevos coinciden en ejecutable/web y con el ejecutable anterior a empaquetar, igual que macOS. Los informes actuales están enlazados en [REPRODUCIBILITY](../REPRODUCIBILITY.md).

Se repitieron las cuatro parejas Rust/archivos con emisiones nuevas del código candidato. Las dos lecturas Linux pasaron con --network none y Cargo offline; las cinco parejas con Windows continúan pendientes. El primer intento Linux de esta repetición perdió la variable de ruta al expandirse el here-doc en el host y falló; el script con delimitador protegido se ejecutó después y pasó ambas parejas. No se convierte el intento fallido en evidencia correcta.

La nueva demo tiene cobertura de motor/UI; sus capturas y recorrido instalado, lector nativo completo, vídeo y estudio humano permanecen pendientes. Actions y publicación siguen pospuestos por Marc. No se ha publicado una candidata ni enviado candidatura o artículo.
