# 0014 · Borrado de pánico y frase de coacción

2026-12-23. Una fuente a la que retienen el equipo o a la que obligan a abrir la aplicación solo podía bloquear el almacén. El cifrado protege mientras nadie consiga la frase; bajo coacción, la frase se consigue. Se añaden dos salidas: destruir los almacenes sin necesidad de la frase y una segunda frase que los destruye al escribirla en el desbloqueo.

**Decisión.**

1. _Borrado de pánico._ Disponible en la cabecera con el almacén abierto, en la pantalla de bloqueo y en la inicial; no pide la frase. El núcleo exige `confirmed: true` y un alcance: el almacén del modo actual o los dos. Cierra la conexión y vacía borradores, vistas y sesiones; después, por cada almacén, toma su bloqueo de sesión, sobrescribe con ceros y sincroniza cada archivo (primero el almacén, cuya cabecera contiene la sal de SQLCipher; luego diario, WAL, memoria compartida, registro de guarda, temporales y bloqueo) y los elimina. Si se borran los dos, retira la carpeta de datos si queda vacía. Al terminar la aplicación muestra la pantalla inicial sin ningún mensaje, igual que al arrancar por primera vez.
2. _Registro de guarda._ Junto a cada almacén hay siempre un archivo `<almacén>.guard`: una base SQLCipher mínima, del mismo tamaño en todos los casos (8192 bytes con la configuración actual). Sin frase de coacción está cifrada con una clave aleatoria de 256 bits que se descarta; con ella, con la frase de coacción. Comprobar una frase es intentar abrir ese registro en solo lectura. Se crea con el almacén, o en el primer desbloqueo de uno anterior a esta versión.
3. _Frase de coacción._ Opcional y por modo. Se guarda con el almacén abierto y exige volver a escribir la frase real, que se comprueba abriendo el almacén con una segunda conexión de solo lectura: así se garantiza que ambas son distintas sin conservar nunca la frase real. Cumple la misma política (15 caracteres a 512 bytes). Quitarla vuelve a cifrar el registro con una clave aleatoria.
4. _Desbloqueo._ Con un almacén existente, primero se intenta abrir el registro de guarda con la frase introducida, siempre. Si abre, se destruyen los almacenes de **los dos modos** como en el borrado de pánico, se crea uno nuevo y vacío con esa frase y se deja un registro de guarda nuevo sin frase: la frase de coacción pasa a ser la frase corriente del almacén nuevo. Si no abre, el desbloqueo sigue como antes.

**Sin primitivas propias ni dependencias nuevas.** El verificador es el propio SQLCipher (`rusqlite` 0.44.0 con `bundled-sqlcipher-vendored-openssl`, ya presente): PBKDF2-HMAC-SHA512 con sal aleatoria por archivo y páginas autenticadas. El coste de comprobar la frase de coacción es, por construcción, el mismo que el de la frase real, y el archivo tiene el mismo aspecto que cualquier base SQLCipher. La clave aleatoria sale de `uuid` 1.29.3 (generador del sistema), también presente. No se añade ningún crate.

**Registro de diagnóstico.** El borrado de pánico voluntario deja `vault.wiped`, `vault.wipe_failed` (paso y tipo de error) o `vault.wipe_refused`, sin datos. La frase de coacción no deja nada que la distinga:

- Guardarla o quitarla no abre una operación: no hay `operation.completed` ni ningún evento, tampoco si falla.
- Usarla emite exactamente los eventos de un desbloqueo corriente (`vault.unlock_requested`, `vault.open`, `case.list`, `operation.completed` con `operation=unlock`). La destrucción y la creación se ejecutan con un registro mudo; al terminar se anota `vault.open` con la versión de esquema vigente.
- Si la destrucción no puede completarse, se anota `vault.key_rejected` y la persona ve «No se puede abrir el almacén», como con cualquier frase que no abre.

**Canal de tiempo.** La comprobación del registro de guarda se hace en todo desbloqueo, haya o no frase de coacción. Los tres desenlaces hacen dos derivaciones de clave: guarda y almacén (frase real o incorrecta) o guarda y creación del almacén nuevo (coacción). La coacción añade la destrucción y la creación de archivos. Medido en macOS ARM64 (Apple M5 Max, compilación optimizada, mediana de 7 por tanda, 4 tandas): frase real 126–140 ms, incorrecta 121–142 ms, coacción 153–172 ms. La diferencia, unos 30 ms, es menor que la variación entre tandas con la máquina ocupada (hasta 480 ms) y no se percibe mirando la pantalla, pero no es tiempo constante: quien pueda instrumentar el equipo la mide, y crece con el tamaño del almacén que se sobrescribe. Comando: `cargo test --release -p sealedlines-protocol --lib measure_unlock -- --ignored --nocapture`.

**Qué ve quien inspecciona el disco.**

- _Sin copia previa._ Un almacén, su bloqueo y su registro de guarda, con los mismos nombres y tamaños que una instalación nueva (comprobado en pruebas). El registro de guarda existe siempre y no indica si hay frase de coacción. La fecha de modificación del registro se renueva en cada desbloqueo para que no señale cuándo se configuró.
- _Fechas._ El almacén nuevo tiene como fecha de creación el momento de la coacción. Quien examine las fechas de los archivos verá un almacén recién creado; no se falsean porque solo podría hacerse a medias. La indistinguibilidad es la de una instalación nueva **creada en ese momento**.
- _Con una copia previa del disco._ Tiene el almacén real: la coacción no lo protege y solo le falta la frase real. Además ve que el almacén se sustituyó (otra sal, otro tamaño) y, comparando copias, si el registro de guarda cambió entre ambas.
- _Ataque al registro de guarda._ Es un verificador que se puede probar sin conexión con el coste de SQLCipher. Una frase de coacción débil puede adivinarse, lo que revela que existe y cuál es. No debilita la frase real (sal y clave independientes), salvo que ambas se parezcan: deben ser frases sin relación.
- _Restos físicos._ Ver límites.

**Los dos modos.** Cada modo tiene su registro y su frase de coacción. Una frase global no permitía comprobar que fuese distinta de la frase real del otro modo, cerrado en ese momento, y escribir esa frase real habría destruido todo. La frase de coacción solo actúa en el modo donde se guardó; en el otro se comporta como una frase incorrecta. Conviene guardarla en los dos (puede ser la misma). Al actuar destruye ambos almacenes: el otro modo queda como si nunca se hubiera creado.

**Fallos parciales.** El orden es sobrescribir y sincronizar, y solo después eliminar. El resultado distingue tres casos y nunca se presenta como borrado lo que no lo está:

- Todo eliminado: pantalla inicial.
- `VAULT_WIPE_RESIDUE`: todo lo que queda se sobrescribió, pero algún archivo no pudo eliminarse. El contenido ya no se abre; se avisa de que quedan archivos.
- `VAULT_WIPE`: algún archivo no pudo sobrescribirse ni eliminarse y puede seguir abriéndose con su frase.
- `VAULT_LOCKED`: otra sesión tiene abierto ese almacén; no se toca.

En todos se intenta el resto de archivos y almacenes, el borrado puede repetirse desde la pantalla de bloqueo y la memoria ya se vació. Bajo coacción, un fallo deja destruido lo que se pudo y la pantalla de frase incorrecta (salvo que solo queden restos ya sobrescritos, que no impiden entregar el almacén vacío: decisión 0034); si el registro de guarda ya se sobrescribió, la frase de coacción deja de actuar y queda el borrado de pánico.

**Límites.**

- No es un borrado forense. En SSD con nivelación de desgaste, en APFS, Btrfs o ZFS (copia al escribir) y en sistemas con diario, sobrescribir un archivo no garantiza sobrescribir los bloques físicos anteriores. Instantáneas locales, Time Machine, Historial de archivos, copias de seguridad y sincronización de carpetas conservan versiones previas. El intercambio y la hibernación pueden conservar memoria.
- No toca nada fuera de la carpeta de datos: los archivos `.slines` exportados, el TXT original, las copias en manos de otras personas ni el registro en archivo si se activó `SEALEDLINES_LOG_DIR` (que conserva el historial anterior y contradice a un almacén vacío). Tampoco los datos que el sistema o el motor web guarden por su cuenta; la aplicación no usa almacenamiento web.
- No protege frente a quien conoce la frase real, frente a quien ya copió el almacén ni frente a quien vigila el equipo (capturas, registro de teclas).
- Escribir la frase de coacción por error lo destruye todo sin aviso. Es deliberado: un aviso la delataría.
- Cualquiera con acceso a la sesión del sistema puede lanzar el borrado de pánico. Ya podía eliminar los archivos; el riesgo es de disponibilidad, no de confidencialidad.
- La aplicación no indica si hay una frase de coacción guardada. Para estar seguro hay que volver a guardarla.

**Alternativas descartadas.**

- _Verificador propio (Argon2id o PBKDF2 en un archivo de formato propio)._ Añade una dependencia y un formato que mantener y comparar en tiempo constante; SQLCipher ya da coste idéntico y un archivo indistinguible.
- _Guardar el verificador dentro del almacén._ Hay que comprobarlo antes de abrir.
- _Varias claves para un mismo almacén (ranuras)._ Exige envolver claves a mano, que es criptografía propia, y no destruye nada.
- _Almacén señuelo con contenido verosímil o volumen oculto._ El producto no inventa mensajes; un volumen oculto exige contenedores de tamaño fijo y un diseño aparte.
- _Probar primero la frase real y después la de coacción._ Evita la colisión entre modos, pero la coacción haría una derivación más (tiempo ×1,5).
- _Un solo registro para los dos modos._ Colisión con la frase real del otro modo, ya descrita.
- _Varias pasadas o datos aleatorios al sobrescribir._ No aportan nada en SSD ni en sistemas de copia al escribir.
- _Eliminar sin sobrescribir._ En sistemas que escriben en el sitio deja la sal recuperable con herramientas corrientes.
- _Pedir una palabra escrita para confirmar el pánico._ Demasiado lento con prisa: casilla y botón, y el núcleo exige la confirmación.
- _Anotar la coacción en el registro, aunque sea cifrada o diferida._ Cualquier rastro es el que se quiere evitar.

**Consecuencias.** `VaultError` gana `Wipe` y `WipeResidue`. Tres acciones nuevas (`panic`, `set_duress`, `clear_duress`); las dos últimas son las únicas que no abren operación en el registro. El desbloqueo de un almacén existente hace una derivación de clave más (en torno a la mitad del tiempo de desbloqueo medido). Cada modo tiene un archivo más en la carpeta de datos. `Controller::path` y el borrado comparten los nombres de archivo.

**Pruebas** (sin ventana, macOS ARM64). `crates/store/src/duress.rs`: tras el pánico no queda ningún archivo, la frase antigua no abre y el otro modo sigue intacto; tamaño fijo del registro y solo la frase de coacción lo abre; requisitos al guardarla; la coacción destruye ambos modos, abre uno vacío y deja de actuar; frase real e incorrecta como antes; almacén anterior sin registro; almacén abierto en otra sesión; fallo de E/S con archivos que no se pueden eliminar o sobrescribir; eventos del borrado y silencio de la configuración. `crates/protocol/src/desktop.rs`: la vista, los eventos (uno a uno, sin marcas de tiempo) y el contenido de la carpeta tras la coacción son iguales a los de un desbloqueo corriente de una instalación nueva; frase incorrecta con y sin frase de coacción produce los mismos eventos; coacción que no puede terminar igual a frase incorrecta; pánico con y sin confirmación, por modo y total, y repetición tras fallo. `ui/src/Protection.test.tsx`: confirmación, teclado, foco, estructura accesible y campos que no retienen frases.

No comprobado: Windows y Linux (permisos, archivos abiertos por otros procesos, sincronización de carpeta), la aplicación instalada, lectores de pantalla reales y ninguna recuperación forense real en SSD o APFS.
