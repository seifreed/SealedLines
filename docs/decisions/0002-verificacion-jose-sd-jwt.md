# 0002 · Verificación JOSE y SD-JWT

Fecha: 2026-12-21. Estado: aceptada para lectura; emisión pendiente.

## Motivo y decisión

Separar la estructura sin verificar de las proyecciones incorporadas. Integrar jsonwebtoken 12.0.0 (MIT, proveedor RustCrypto) y affinidi-sd-jwt 0.2.4 (Apache-2.0), versiones publicadas contrastadas mediante `cargo info`. La biblioteca JOSE fija ES256; la política local omite la exigencia de `exp` porque el perfil prohíbe tiempos. Los dos tipos protegidos son obligatorios y distintos. No se resuelven claves mediante red.

La implementación SD-JWT permite marcos anidados, `typ` personalizado, selección y verificación mediante adaptadores JOSE. Se han ejecutado sus funciones de lectura y verificación con los vectores públicos. Se conservan literalmente ambos JWS y se aplica el lector estricto antes de pasar JSON a las bibliotecas. El perfil exige coincidencia entre las posiciones firmadas, las revelaciones resueltas y los nombres interiores de cada casilla.

## Alternativas y consecuencias

No reimplementar firma, hashes de divulgación ni resolución SD-JWT. No se ha necesitado otra candidata para la lectura. La primera clave solo demuestra coherencia interna: el cotejo empieza pendiente y una referencia distinta bloquea ampliaciones. El resumen verificado no ofrece cuerpos hasta la incorporación. No se deriva persistencia de un estado en memoria.

## Evidencia y límites

Ocho pruebas Rust en macOS ARM64: ambas firmas de 01, 03 y 05, enlace con petición 02 inyectada solo bajo `cfg(test)`, huecos, ampliación, duplicados, discrepancia de cotejo y selección alterada tras la firma sin cambio de estado. Falta emisión nueva con claves efímeras, ensayo de selección incorrecta con firma válida, pruebas completas V12 y segunda implementación independiente para los casos nuevos. La persistencia y el reinicio real permanecen pendientes.
