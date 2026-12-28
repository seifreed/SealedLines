# Reconstrucciones y procedencia

Revisado el 28 de diciembre de 2026. Este documento dice qué se puede afirmar hoy sobre la correspondencia entre el código y los binarios, con qué comando se comprueba y qué falta. No cita revisiones por su huella: las huellas de un ejecutable cambian con cada commit, porque la receta fija la fecha de compilación a la del commit. Lo que se cita son comandos y ejecuciones.

## Estado

| Afirmación                                                                                                    | Estado                                                                                            |
| ------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------- |
| Dos clones limpios de la misma revisión producen el mismo ejecutable y los mismos recursos web en macOS ARM64 | Observado el 28 de diciembre de 2026; el run manual `52187659132` dio informes válidos            |
| Lo mismo en macOS Intel                                                                                       | Observado el 28 de diciembre de 2026; `52238525654` produjo un informe válido                     |
| Lo mismo en Linux                                                                                             | Observado el 28 de diciembre de 2026 en x64 y ARM64 para la revisión indicada abajo               |
| Lo mismo en Windows                                                                                           | Observado el 28 de diciembre de 2026 en x64 y ARM64; `52238525654` produjo informes válidos       |
| Dos instaladores (`dmg`, `deb`, NSIS) idénticos byte a byte                                                   | **No se afirma.** Nunca se ha comparado; la firma y el empaquetador pueden introducir diferencias |
| Un ejecutable compilado en una máquina coincide con el de otra máquina distinta                               | **Pendiente**: las comparaciones se han hecho siempre en el mismo equipo y con el mismo SDK       |
| Existe una descarga pública con huellas que comprobar                                                         | **Pendiente**: no hay ninguna release; el flujo de publicación no se ha ejecutado nunca           |
| Procedencia autenticada (firma de distribución, notarización, atestación)                                     | **No disponible**                                                                                 |

## Cómo comprobarlo

Requisitos y entorno en [BUILD.md](BUILD.md). Desde un clon del repositorio, con los cambios confirmados:

```sh
npm ci
npm run rebuild
```

`rebuild` clona dos veces, en secuencia, la revisión actual en una misma ruta temporal fija. Elimina por completo el checkout entre intentos y reinstala las dependencias y salidas de Cargo; solo comparte la caché de descargas de Cargo. Así cada compilación empieza limpia y las rutas absolutas del enlazador son idénticas. Compara las huellas SHA-256 del ejecutable previo al empaquetado y de cada recurso web. Escribe `artifacts/rebuild-A.json`, `artifacts/rebuild-B.json` y el resumen `artifacts/rebuild.json`, con los campos `executableEqual`, `webEqual` y `valid`.

Qué hace repetible la compilación: resolución de dependencias bloqueada (`Cargo.lock`, `package-lock.json`, `--locked`), toolchain fijado (`rust-toolchain.toml`, `.node-version`), zona horaria UTC, fecha tomada del commit (`SOURCE_DATE_EPOCH`) y remapeo de rutas de Rust para que el directorio de trabajo no entre en el binario.

En Windows MSVC la receta pasa `/Brepro` para fijar los datos del PE y `/PDBALTPATH:%_PDB%` para quitar la ruta local del PDB que el enlazador guarda en el ejecutable. Los dispatch `52205032542` y `52219964103` encontraron ejecutables distintos en x64 y ARM64 con ambas banderas, aunque cada par tenía el mismo commit, árbol limpio y recursos web iguales. El ensayo `52238525654` comprobó después dos reconstrucciones desde una misma ruta limpia y obtuvo informes válidos en Windows x64 y ARM64.

`npm run package` genera el paquete del sistema y `artifacts/build.json`, con la revisión, las herramientas y las huellas del ejecutable, los recursos web y los paquetes. Es un informe local sin firma: sirve para comparar, no acredita procedencia.

## Ejecución del 23 de diciembre de 2026

`npm run rebuild` en macOS 27.3 ARM64 (Apple M5 Max), Rust 1.100.1 con LLVM 23.1.5, npm 11.21.3 y Node 26.15.0 (el fijado es 26.15.1; la diferencia es del equipo de la prueba), sobre la rama principal más cambios solo de documentación.

- `executableEqual: true`. Los dos clones produjeron un ejecutable con la misma huella SHA-256.
- `webEqual: true`. Los tres recursos web (HTML, CSS y JavaScript) coinciden.
- `valid: false`, y el comando terminó con código 1. Los dos informes individuales marcan `dirty: true` («árbol con cambios»).

El motivo del `valid: false` no es una diferencia entre las construcciones. La receta exige que `git status` no liste nada antes ni después de compilar, y en un clon del repositorio público las carpetas que genera la propia compilación (`node_modules/`, `ui/dist/`, `target/`, `artifacts/` y `src-tauri/gen/`) aparecen como archivos sin seguimiento, porque el repositorio no incluye un `.gitignore`. Por la misma razón, en los dos clones el paso `npm run package` terminó con código 1 y el aviso «Cambió el código o la revisión durante la compilación», después de haber compilado y escrito su `build.json` con `dirty: true`: el estado de `git status` cambia al aparecer esas carpetas.

Ese problema histórico se corrigió haciendo que `sourceStatus` distinga los cambios seguidos por Git de las salidas nuevas de la compilación. En el dispatch actual, Linux x64/ARM64, macOS ARM64/Intel y Windows x64/ARM64 reconstruyeron válidamente.

No se publican aquí las huellas de esa ejecución: corresponden a una revisión concreta y dejan de valer con el siguiente commit. Quien repita el comando obtiene las suyas en `artifacts/`.

## Integración continua

- En cada subida, [check.yml](.github/workflows/check.yml) compila y empaqueta en los seis ejecutores (Ubuntu, Windows y macOS, x64 y ARM64) y conserva siete días `build.json`, el inventario CycloneDX y el informe de licencias de cada uno. No conserva los instaladores. Estado de esas ejecuciones: [docs/RESULTADOS.md](docs/RESULTADOS.md#integración-continua).
- El paso «Dos reconstrucciones de la revisión candidata» (`npm run rebuild`) se ejecuta al lanzar el flujo a mano (`workflow_dispatch`). La ejecución `52219964103` sobre `6f5303bc` pasó en Linux x64/ARM64 y macOS ARM64. Windows x64/ARM64 dieron hashes distintos pese a `/Brepro` y `/PDBALTPATH:%_PDB%`; los recursos web coincidían y las fuentes estaban limpias. En `52238525654`, con ambas compilaciones desde la misma ruta, los dos destinos Windows pasaron.
- [release.yml](.github/workflows/release.yml) publica los instaladores de los seis destinos con `SHA256SUMS` al subir una etiqueta `vX.Y.Z`. **No se ha ejecutado nunca**; no se afirma que la publicación funcione, ni que haya firma o notarización disponibles.

## Cómo se comprobará una descarga

Cuando exista una release:

```sh
sha256sum --check SHA256SUMS            # GNU/Linux
shasum -a 256 --check SHA256SUMS        # macOS
```

En Windows, `Get-FileHash NOMBRE_DEL_INSTALADOR -Algorithm SHA256` y comparar con la línea correspondiente de `SHA256SUMS`.

Eso comprueba que el archivo descargado es el que publicó el flujo. No comprueba que corresponda al código: para eso hay que compilar la etiqueta con [BUILD.md](BUILD.md) y comparar el ejecutable previo al empaquetado, que es lo que la receta hace reproducible. Los instaladores no llevan firma de distribución ni notarización, y `SHA256SUMS` se publica sin firmar junto a ellos.

## Límites

- La igualdad se ha comprobado entre dos clones en el mismo equipo, con el mismo sistema y el mismo SDK. No hay comparación entre máquinas, versiones de sistema ni versiones de Xcode o del SDK de Windows.
- El ejecutable dentro del paquete puede diferir del ejecutable previo al empaquetado por el sellado, el `strip` o los ajustes del empaquetador.
- En macOS la receta sella la aplicación con una identidad ad hoc y lo verifica con `codesign`. No es Developer ID ni notarización.
- El inventario de componentes se declara incompleto: no enumera las bibliotecas del sistema ni la vista web de la plataforma. No sustituye una revisión de redistribución.
- Un informe JSON y una lista de huellas no son una constancia autenticada de procedencia.

## Ensayo actual

El dispatch `52238525654`, sobre `73222d6a`, repitió dos compilaciones limpias y secuenciales por destino usando la misma ruta de checkout. Los seis informes muestran igualdad de ejecutable y recursos web dentro de cada destino. Es evidencia del mismo runner; no demuestra igualdad entre equipos.

| Destino       | Resultado                       | Informe                                                         |
| ------------- | ------------------------------- | --------------------------------------------------------------- |
| Linux x64     | Igualdad y validación correctas | [informe](docs/evidence/rebuild-52238525654-linux-x64.json)     |
| Linux ARM64   | Igualdad y validación correctas | [informe](docs/evidence/rebuild-52238525654-linux-arm64.json)   |
| macOS ARM64   | Igualdad y validación correctas | [informe](docs/evidence/rebuild-52238525654-macos-arm64.json)   |
| macOS Intel   | Igualdad y validación correctas | [informe](docs/evidence/rebuild-52238525654-macos-intel.json)   |
| Windows ARM64 | Igualdad y validación correctas | [informe](docs/evidence/rebuild-52238525654-windows-arm64.json) |
| Windows x64   | Igualdad y validación correctas | [informe](docs/evidence/rebuild-52238525654-windows-x64.json)   |

El dispatch se canceló después de subir los informes de los seis destinos. Los pasos de empaquetado y ensayo cruzado de esa ejecución no terminaron; la ejecución `52230981222` ya había pasado esos controles, 17/17, sobre la misma revisión.

## Registro histórico

Los ensayos hechos sobre revisiones anteriores a la publicación del repositorio no se pueden repetir desde el historial público y no se atribuyen al código actual. Sus registros de trabajo se conservan fuera del árbol público.

| Destino                                 | Qué se observó entonces                                                                                          | Informes                                                                                                                                                                      |
| --------------------------------------- | ---------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS ARM64                             | Dos clones con ejecutable y recursos web iguales, informe válido; aplicación y `dmg` con sello ad hoc verificado | [reconstrucción](docs/evidence/macos-rebuild-51beb26.json), [paquete](docs/evidence/macos-package-51beb26.json)                                                               |
| Linux ARM64, Ubuntu 26.04 en contenedor | Dos clones con ejecutable y recursos web iguales, informe válido; `deb` con sus dependencias declaradas          | [reconstrucción](docs/evidence/linux-rebuild-51beb26.json), [paquete](docs/evidence/linux-package-51beb26.json), [dependencias](docs/evidence/linux-dependencies-51beb26.txt) |
| Windows                                 | Sin comparación en las revisiones históricas de 21 y 22 de diciembre                                             | —                                                                                                                                                                             |

Entonces la receta sí daba informes válidos porque el árbol de trabajo tenía reglas de exclusión que hoy no están en el repositorio.
