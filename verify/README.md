# SealedLines Verify

Verificador técnico independiente de SealedLines v1, sin Rust, Tauri, almacenes ni claves privadas. Lee archivos locales mediante JOSE (`jose`) y SD-JWT de Identity Common TS (`@sd-jwt/core`). Comparte únicamente los contratos JSON Schema públicos de `schemas/`, no el código del verificador Rust. La licencia del código es [MIT](../LICENSE).

## Preparar y usar

Necesita Node 26.15.1. Desde la raíz de este repositorio:

```sh
npm --prefix verify ci --ignore-scripts
node verify/cli.mjs examples/interop/01-inicial.slines
node verify/cli.mjs examples/interop/01-inicial.slines examples/interop/02-pedir-contexto.slines examples/interop/03-ampliacion.slines --show-text
```

La instalación descarga las diez dependencias de este verificador; no instala ni compila la aplicación. Después funciona sin conexión. Conserva juntos `verify/` y `schemas/`; `examples/` solo hace falta para repetir las muestras y pruebas. Si ya preparaste el entorno completo, también puedes usar `npm run verify -- ARCHIVO`.

Por defecto muestra referencia, estado y posiciones, sin cuerpos ni alias. `--show-text` autoriza mostrarlos como JSON, con caracteres de control escapados. `--receipt-id IDENTIFICADOR` coteja localmente una referencia recibida por otro canal: su igualdad no acredita una identidad humana. Las claves y los esquemas no se buscan en Internet. No escribe archivos ni incorpora datos a un almacén.

Comprueba la firma exterior, la interior, el perfil completo, las revelaciones exactas, las posiciones y la continuidad literal del recibo. Para una ampliación exige los tres archivos en orden inicial/petición/ampliación, con la misma referencia, identificador y posición solicitada. Es una auditoría de ese conjunto explícito: **no convierte una petición aportada en una petición local pendiente del visor**, no administra cancelaciones y no sustituye su estado persistente. Cada ejecución comprueba una inicial y, opcionalmente, un único par petición/ampliación.

Salida 0: comprobación completada; 1: datos inválidos, lectura fallida o contexto incompatible, sin contenido por stdout; 2: número incorrecto de archivos. Una clave inicial aportada por quien envía solo permite comprobar coherencia interna hasta cotejar la referencia. No acredita WhatsApp, autoría, fechas reales, chat completo, veracidad ni valor judicial. Los archivos son legibles y reenviables.

## Comprobar la herramienta

```sh
npm --prefix verify test
npm --prefix verify audit
npm --prefix verify outdated
```

Ocho pruebas cubren los cinco contratos originales, casos nuevos con claves efímeras, firmas interior/exterior, perfil con firmas nuevas válidas, discrepancias de contexto, JSON estricto y salida del CLI. El intercambio de desarrollo también comprueba emisiones Rust nuevas con este módulo. La ejecución sin red se ha contrastado en contenedor Linux ARM64; no es una auditoría externa ni una prueba nativa de Windows.
