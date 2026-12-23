# 0005 · Motor cifrado y exclusión de instancias

Fecha: 2026-12-21. Estado: motor probado en macOS ARM64; integración pendiente.

## Motivo y decisión

Rusqlite 0.44.0 con `bundled-sqlcipher-vendored-openssl`, sin características predeterminadas. Versiones consultadas con `cargo info` en crates.io. SQLCipher real, sin sustitución por SQLite ordinario. La única llamada insegura aplica `sqlite3_key` a la conexión viva y un búfer con longitud validada, antes de leer el esquema. Las frases entran en `Zeroizing<String>` (zeroize 1.9.2), no se recortan ni se interpolan en SQL y se descartan al retornar. Tempfile 3.27.0 solo para pruebas.

Cada base tiene marcador, versión de esquema 1 y modo persistidos en una transacción. Se usan temporales en memoria, foreign keys, diario DELETE, FULL, secure_delete y cipher_memory_security; no se reducen parámetros KDF. La creación es exclusiva. Desbloquear no crea archivos ausentes ni sustituye una base con frase incorrecta.

## Alternativas, incidencia y consecuencias

Bloquear el propio archivo de base con `File::try_lock` impidió a SQLCipher leer su esquema (`database is locked`) en macOS. Se usa un `.lock` vacío y privado separado, mantenido abierto durante la conexión. No se borra al salir para evitar dos inodes bloqueados en paralelo. Se cierra la conexión antes de soltar ese bloqueo. En Unix se exige directorio sin permisos de grupo/otros y base 0600. No se han implementado ni medido ACL de Windows.

El wrapper más reciente fija SQLCipher-src 421.0.0, SQLCipher 4.21.0, aunque existe 422.0.0. OpenSSL-src 400.1.0 es el último wrapper publicado y contiene 4.1.0; el catálogo EOL indica 4.1.1 como último parche del ciclo 4.1 mantenido. Se conserva la combinación publicada compatible y se registra la diferencia, sin inventar una actualización de crate ni parchear fuentes nativas. La diferencia debe revisarse antes de distribuir.

## Evidencia y límites

27 pruebas totales. Base real cerrada/reabierta, frase incorrecta, ausencia de cabecera SQLite y marcador privado en bytes de base, rechazo de lectura con SQLite ordinario del sistema, no sobrescritura, instancia concurrente bloqueada, modo incompatible, transacción revertida, frase/confirmación inválidas, archivo ausente y symlink rechazados. El primer fallo detectó los permisos predeterminados demasiado abiertos de los directorios de prueba; ahora las pruebas crean directorios privados, manteniendo la validación del producto.

Faltan persistencia de expedientes/solicitudes/salidas, continuidad del recibo al reiniciar procesos, pruebas de corte de escritura/migración, escaneo de auxiliares durante transacciones, bloqueo por inactividad/suspensión, eliminación y otras plataformas. Un fallo de creación puede dejar una base incompleta privada que no se abre como almacén válido; no se elimina ni se sobrescribe automáticamente.
