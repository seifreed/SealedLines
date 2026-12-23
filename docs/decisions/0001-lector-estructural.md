# 0001 · Lector estructural y dependencias sin resolución externa

Fecha: 2026-12-21. Estado: aceptada para SL-00.

## Motivo

Los cinco esquemas no detectan claves JSON repetidas ni la representación léxica de un entero. El límite de confianza debe aplicarse antes de convertir documentos a objetos o mostrar mensajes.

## Decisión y alternativas

Workspace Rust 2024 con una biblioteca de protocolo, sin capas vacías. Serde 1.0.230 y serde_json 1.0.157 mediante un visitante que rechaza duplicados, flotantes y más de doce contenedores anidados. JSON Schema 2020-12 mediante jsonschema 0.67.0, sin características predeterminadas de resolución HTTP o archivos. Base64 0.23.1 para formas canónicas. Versiones consultadas con `cargo search` y documentación oficial; toolchain 1.100.1 mantenido según `eol-cli`. `Cargo.lock` fija también las dependencias transitivas.

Deserializar directamente a `serde_json::Value` perdería duplicados. Reimplementar JSON o JSON Schema añadiría código innecesario. Los esquemas originales quedan integrados y sin cambios; sus errores no se propagan con contenido privado. Los bytes de los TXT se conservan con atributos Git binarios para mantener BOM y CRLF.

## Consecuencias y pruebas

Los resultados son explícitamente no verificados. No se guarda ni se representa texto; faltan los adaptadores JOSE y SD-JWT. Se consultaron las candidatas affinidi-sd-jwt 0.2.4 y jsonwebtoken 12.0.0 con `cargo info`, pero no se declaran compatibles hasta ejecutar SL-01/02.

`sh scripts/check.sh`: cinco pruebas, formato, Clippy y compilación correctos en macOS ARM64. RustSec sin avisos y machete sin dependencias sobrantes. Pruebas V01/V13 estructurales y controles parciales V12 de posiciones y cuerpos. No se ha comprobado Windows, Linux ni ninguna garantía criptográfica o de persistencia.
