# Reconstrucciones y procedencia

## Revisión candidata de código · 51beb26

2026-12-22. Revisión exacta: `51beb269919578778c79985e48f94c2dca4ce3c3`. Los cambios posteriores de documentación y pruebas no se atribuyen a estos binarios. La receta reforzada produjo dos clones por destino con targets separados, revisión inicial/final idéntica y árbol limpio. Los dos informes marcan `valid: true`. Mismo host/SDK por destino, sin comparación de instaladores ni máquinas físicas distintas.

| Artefacto | SHA-256 A = B |
|---|---|
| Ejecutable macOS antes de empaquetar | `0021e690b4e9394ddaa90c5e499bb1231df355e5ef9b36b730cf9055d41f1f80` |
| Ejecutable Linux antes de empaquetar | `b7b762333a8a1b5f5eb8d83327780f84817871ed00b4ca9204ebb2d6ecaf7d61` |

Ambos coinciden también con el ejecutable previo al empaquetado registrado en su paquete local. Los recursos web coinciden en los cuatro clones y en ambos paquetes. Informes de reconstrucción [macOS](docs/evidence/macos-rebuild-51beb26.json) y [Linux](docs/evidence/linux-rebuild-51beb26.json), e informes de paquete [macOS](docs/evidence/macos-package-51beb26.json) y [Linux](docs/evidence/linux-package-51beb26.json).

| Paquete local | SHA-256 de una construcción |
|---|---|
| `SealedLines_0.1.0_aarch64.dmg` | `d1bc0401fb23f38d7eab87fba02c0cc1a34f7694620b82d8549038c33f55ea0d` |
| `SealedLines_0.1.0_arm64.deb` | `12c7ea7738c178344530eb82fb164718c64435080fd94da230f52d205bcddc24` |

Se comprobaron los cuatro avisos/recursos legales y las cuatro dependencias declaradas del deb. Inventarios actuales: 438 componentes macOS y 476 Linux, sin textos/declaraciones faltantes detectados; eso no sustituye revisión de redistribución. La app macOS supera el sello ad hoc completo, sin Developer ID/notarización. No hay publicación ni procedencia autenticada.

La [matriz actual](docs/evidence/interop-51beb26.json) conserva las huellas de emisiones nuevas y cuatro parejas Rust/archivos correctas, con lecturas Linux sin red. Windows y las cinco parejas que lo requieren siguen pendientes. El nuevo recorrido GUI/capturas no pudo verificarse por fallo de la herramienta de interfaz.

## Registro histórico · 8619ed3

Fecha del registro: 2026-12-22. Revisión ejecutada: `8619ed3d3e41a85018864f4c09bcf75593860e78`. Las huellas corresponden a artefactos locales de evaluación, sin publicación. La receta está en [BUILD.md](BUILD.md); la evaluación funcional, en [docs/RESULTADOS.md](docs/RESULTADOS.md).

| Destino | Ejecutable A/B | Recursos web A/B | Paquete local | Estado |
|---|---|---|---|---|
| macOS ARM64 | Coincide | Coincide | App y DMG, sello ad hoc verificado | Ejecutable y web reproducidos |
| Linux ARM64, Ubuntu 26.04 en contenedor | Coincide | Coincide | Deb, dependencias y avisos inspeccionados | Ejecutable y web reproducidos |
| Windows x64 | Sin ejecución nativa | Sin ejecución nativa | NSIS configurado | Bloqueado externamente |

Cada ejecución de `npm run package` produce `artifacts/build.json`. Cada `npm run rebuild` registra dos construcciones en `artifacts/rebuild.json`: clones limpios del mismo commit, `node_modules` y salidas Cargo independientes, mismo host/SDK por destino; solo se comparte la caché de descargas Cargo. Los cuatro informes de construcción indican revisión estable y árbol limpio. No se compararon máquinas físicas diferentes ni dos instaladores.

## Huellas contrastadas

Node 26.15.1, npm 11.21.3, Rust 1.100.1/LLVM 23.1.5. En cada fila el SHA-256 de A coincide con B:

| Artefacto | SHA-256 A = B |
|---|---|
| Ejecutable macOS anterior a empaquetado | `3c113fcc74bf71da163bf76b5f8de698d1b9bdad5f84a833d769af48449d7e5c` |
| Ejecutable Linux anterior a empaquetado | `9ba29b701266327a43e469550fbab6aa81cda63344bbba5bd3a1d1b1f0feea63` |
| JavaScript, ambos destinos | `d33ec209deedefd6f7715e7b325c3a1d6d765c567df5d9d934c3707277ca42af` |
| CSS, ambos destinos | `80d6a6db6bb7524910b65e23a21c96d8b531a8252f1d29aedc1ff609b25da414` |
| HTML, ambos destinos | `e780edec13076a438cfeb69afe5551f6a8620320c4751e3ea2239cab40c712ca` |

Informes completos: [macOS](docs/evidence/macos-rebuild-8619ed3.json) y [Linux](docs/evidence/linux-rebuild-8619ed3.json). La evidencia anterior de b803f94 se conserva como registro histórico; no se usa para acreditar el código posterior.

## Paquetes de evaluación

Una construcción de paquete por destino, de la misma revisión. No se afirma reproducibilidad de instaladores:

| Paquete | SHA-256 |
|---|---|
| `SealedLines_0.1.0_aarch64.dmg` | `a209bbd323c42107c5c888cb9007767d7a064da4a0abb5ee5ef7b85815e59b60` |
| `SealedLines_0.1.0_arm64.deb` | `869dcd2ff80bfc1c0a66e141444062f8cd0c6ee7ba96b81f00a603fa2f835cc8` |

Informes de [paquete macOS](docs/evidence/macos-package-8619ed3.json) y [paquete Linux](docs/evidence/linux-package-8619ed3.json), con huellas de sus recursos y avisos. El binario previo a empaquetado coincide con el de las reconstrucciones; los binarios dentro del paquete pueden cambiar por firma, strip o ajustes del empaquetador. El [campo Depends real del deb](docs/evidence/linux-dependencies-8619ed3.txt) conserva GTK/WebKit y añade los dos portales del selector.

## Entornos y límites

El equipo macOS disponible ejecuta macOS 27.3 (26C62), Xcode 27.3 (27C47), SDK 27.3 y clang de Homebrew 23.1.7 sobre Apple M5 Max. No acredita macOS 15 ni otro modelo. El contenedor Linux no acredita Ubuntu 24.04 x64 ni una sesión de escritorio real. CI configura macOS 26, Windows 2025 y Ubuntu 24.04; la ejecución remota permanece bloqueada por la facturación de GitHub. La ejecución manual del workflow añade dos reconstrucciones por destino y conserva sus informes, sin publicar paquetes.

Un informe JSON y una lista de huellas no son una constancia autenticada de procedencia. No existe una descarga pública que verificar. Antes de publicar, la persona responsable debe revisar inventario/licencias, fijar un commit o etiqueta revisados, cerrar la matriz nativa, registrar hashes de los paquetes y disponer de una vía autenticada para comprobar procedencia. La firma ad hoc local macOS sella recursos, pero no es Developer ID ni notarización. Firma de distribución y notarización quedan fuera de esta ejecución.

## Refuerzo de la receta posterior a esos informes

La receta fija explícitamente el commit previsto en ambos clones, exige revisión final idéntica y árbol limpio, y asigna un target absoluto propio aunque haya CARGO_TARGET_DIR heredado. Conserva informes individuales y resumen ante diferencias, fallos de proceso e informes ausentes. Cinco escenarios automatizados con compilador ficticio comprueban estas propiedades; no se confunden con reconstrucciones de producto. Las huellas de arriba siguen correspondiendo a 8619ed3.
