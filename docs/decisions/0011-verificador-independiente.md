# 0011 · Verificación independiente sin instalar el escritorio

2026-12-22. Se crea SealedLines Verify como comando Node de lectura, con código y bibliotecas de verificación independientes del núcleo Rust. Se reutilizan JOSE/SD-JWT mantenidos y los esquemas públicos; no se escriben primitivas. AJV 8.20.0 y jsonc-parser 3.3.1 son las últimas versiones publicadas consultadas en el registro oficial npm. El primero aplica JSON Schema 2020-12; el segundo permite rechazar duplicados y representaciones numéricas que JSON.parse normalizaría.

Se descarta un segundo almacén persistente o copiar el visor completo: el comando verifica una inicial y, si se aportan, un par petición/respuesta. Comprueba su correspondencia, pero nunca afirma que aquella petición proceda de una instalación local ni administra cancelaciones. Esta diferencia de alcance aparece en la salida y en la guía. No cambia el formato v1.

Los límites por bytes, Unicode, profundidad, campos, números y base64url se aplican antes del procesamiento JOSE/SD-JWT. Los archivos se abren mediante un descriptor regular acotado y no se escriben. Las rutas y errores recibidos no se imprimen. Por defecto no se muestran cuerpos/alias; la opción explícita los presenta como JSON, escapando controles del terminal. El cotejo opcional solo confirma igualdad de identificadores.

Pruebas: muestras fijas intactas, emisiones nuevas, ambas firmas, perfil incorrecto con firmas nuevas válidas, referencia/petición incompatibles, salida de error sin contenido y ejecución en Linux con --network none. La comprobación de emisiones Rust nuevas se incorpora al intercambio existente. Esto constituye una segunda implementación local, no una revisión humana externa ni la matriz nativa Windows.
