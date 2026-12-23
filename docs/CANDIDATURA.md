# SealedLines en #cryptograFREE

Este documento sitúa SealedLines frente a las [bases del reto](https://www.cryptografree.org/bases/es/), leídas el 23 de diciembre de 2026: qué categorías cubre, qué requisitos cumple y dónde está en el repositorio la evidencia de cada criterio del jurado. Lo que falta se dice como pendiente. El detalle de lo ejecutado está en [RESULTADOS](RESULTADOS.md).

## La idea en un párrafo

SealedLines permite enseñar solo las líneas necesarias de una conversación y mantener el resto en privado. Quien aporta la prueba elige mensajes concretos de un tramo; quien la recibe puede comprobar que pertenecen a ese tramo, fijado y firmado en la primera entrega, y pedir el mensaje anterior, que solo llega si la fuente lo autoriza. Funciona sin conexión, guarda los expedientes en almacenes locales cifrados, intercambia por archivo o por códigos QR de pantalla a cámara, y ofrece borrado de pánico y frase de coacción. No certifica que un mensaje sea auténtico ni da anonimato de red. El caso completo, con lo que protege y lo que no, está en [CASO](CASO.md).

## Categorías

Las bases enumeran once categorías: arranque, equipo local, navegador, red, redes distribuidas, Internet, evasión y ocultación, identidad, anonimato, cifrado y esteganografía.

| Categoría                | Cobertura | Por qué                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| ------------------------ | --------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Equipo local**         | Sí        | Todo ocurre en el equipo de la persona: importación, selección, consentimiento, firma y verificación. Sin cuentas, servidores ni telemetría. Almacenes cifrados por modo, bloqueo por inactividad y por eventos de sesión, vistas que se retiran al perder el foco. [ESCRITORIO](ESCRITORIO.md), [GUIA](GUIA.md).                                                                                                                             |
| **Cifrado**              | Sí        | Divulgación selectiva con SD-JWT (RFC 9901) y dos niveles de firma ES256 sobre JOSE; almacenes SQLCipher. Solo bibliotecas mantenidas, sin primitivas propias. Verificador independiente en otra implementación. Matiz: el archivo de intercambio va firmado, no cifrado. [INTERCAMBIO](INTERCAMBIO.md), [decisión 0002](decisions/0002-verificacion-jose-sd-jwt.md), [0005](decisions/0005-motor-sqlcipher.md).                              |
| **Evasión y ocultación** | Parcial   | Borrado de pánico sin frase y frase de coacción que destruye los almacenes y abre uno vacío, indistinguible de una instalación nueva salvo por los límites documentados. El formato v2 oculta con posiciones señuelo cuántos mensajes hay y cuánto contexto se retiene. No oculta tráfico ni la existencia de la aplicación. [Decisión 0014](decisions/0014-borrado-de-panico-y-coaccion.md), [0015](decisions/0015-formato-v2-metadatos.md). |

Dos de las ideas orientativas que publica el reto están implementadas como parte del producto: «modo de coacción y borrado de pánico» y «transferencia sin conexión mediante códigos animados» ([decisión 0013](decisions/0013-intercambio-por-codigos.md)).

Categorías que **no** se declaran:

- **Identidad.** Cada expediente usa un par de claves nuevo, de modo que dos destinatarios no pueden relacionar sus entregas por la clave. Pero la aplicación no gestiona identidades ni acredita a ninguna persona: el cotejo compara referencias.
- **Anonimato.** Los alias sustituyen a los nombres de cabecera, pero el contenido revelado puede identificar a alguien y el canal de entrega lo elige la persona.
- **Red, redes distribuidas, Internet, navegador, arranque y esteganografía.** La aplicación no usa la red y no interviene en ninguna de ellas.

## Requisitos obligatorios (regla cuarta)

| Requisito                                       | Estado                                                                                                                                                                                                                                                                                                                                                                                | Dónde                                                                      |
| ----------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------- |
| Código abierto con licencia permisiva y público | Cumplido: licencia MIT y repositorio público.                                                                                                                                                                                                                                                                                                                                         | [LICENSE](../LICENSE), [NOTICE](../NOTICE), [third-party/](third-party/)   |
| Windows, macOS y GNU/Linux                      | Compilado, probado y empaquetado en la integración continua en seis destinos (x64 y ARM64 de cada sistema) en una ejecución; en las posteriores falla un control en Windows. **Pendiente:** corregirlo, e instalar y usar la aplicación a mano en Windows y en un escritorio Linux.                                                                                                   | [RESULTADOS](RESULTADOS.md), [VERIFICACION-MANUAL](VERIFICACION-MANUAL.md) |
| Binarios verificables y compilación documentada | Receta documentada; dos clones limpios produjeron el mismo ejecutable y los mismos recursos web en macOS ARM64. **Pendiente:** la receta termina con error sobre un clon del repositorio público aunque los binarios coincidan; primera release con instaladores y `SHA256SUMS`; reconstrucción en Linux y Windows. Los instaladores no llevan firma de distribución ni notarización. | [BUILD](../BUILD.md), [REPRODUCIBILITY](../REPRODUCIBILITY.md)             |
| Pensada para personas no técnicas               | Interfaz y guía en castellano, ejemplo guiado con datos ficticios, teclado y contraste comprobados con pruebas automáticas. **Pendiente:** prueba con personas no técnicas (ninguna sesión hecha) y lector de pantalla.                                                                                                                                                               | [GUIA](GUIA.md), [DEMO](DEMO.md), [PRUEBA-USUARIOS](PRUEBA-USUARIOS.md)    |
| Legal                                           | No explota vulnerabilidades ni sistemas de terceros. Trabaja sobre la exportación que la propia persona obtiene de su aplicación de mensajería con la función prevista para ello.                                                                                                                                                                                                     | [IMPORTADOR](IMPORTADOR.md)                                                |
| Android, iOS y otros dispositivos (se valora)   | No hay versión móvil.                                                                                                                                                                                                                                                                                                                                                                 | —                                                                          |

## Criterios del jurado y evidencia

Los cinco criterios de la base séptima, en su orden.

### 1. Impacto en la preservación del anonimato y la privacidad

- A quién protege y de qué, con un caso de principio a fin y la lista de lo que no protege: [CASO](CASO.md).
- Modelo de amenazas e inventario de qué dato vive en cada sitio: [VALIDACION §1](VALIDACION.md).
- Qué aprende el receptor en cada formato: [INTERCAMBIO §7](INTERCAMBIO.md#7-versión-2-menos-metadatos-en-los-huecos).
- Sin red en ejecución, sin telemetría; registro de diagnóstico que no contiene mensajes, rutas ni identificadores: [OBSERVABILIDAD](OBSERVABILIDAD.md).
- Límite declarado: el impacto es estrecho y concreto. Reduce lo que una persona tiene que entregar para probar algo; no oculta quién es ni con quién habla.

### 2. Facilidad de uso para público no técnico

- Guía paso a paso, incluido cómo exportar el chat en cada teléfono: [GUIA](GUIA.md).
- Ejemplo dentro de la aplicación que no exige importar nada ni crear almacenes: [DEMO](DEMO.md).
- Accesibilidad comprobada automáticamente (contraste, foco, estructura): `npm run accessibility` y las pruebas de interfaz.
- **Pendiente:** el guion de prueba con tres o cuatro personas está escrito y sin ejecutar: [PRUEBA-USUARIOS](PRUEBA-USUARIOS.md). Tampoco hay recorrido con lector de pantalla.

### 3. Calidad técnica y del código

- Un solo comando reproduce todos los controles: `sh scripts/check.sh` (formato, ESLint estricto, tipos, pruebas de interfaz, Clippy con avisos como errores, pruebas Rust con dependencias bloqueadas, medida de arquitectura, interoperabilidad, `cargo audit`, `cargo machete` y auditorías npm). Recuento de la última ejecución en [RESULTADOS](RESULTADOS.md).
- El núcleo Rust decide permisos, selección, firma y verificación; la interfaz solo presenta proyecciones tipadas. Capas y regla de dependencias medidas en cada control: decisiones [0018](decisions/0018-capas-y-crates.md), [0019](decisions/0019-la-proyeccion-decide.md) y [0020](decisions/0020-casos-de-uso-y-medida.md).
- Sin criptografía propia: [decisión 0002](decisions/0002-verificacion-jose-sd-jwt.md). Segunda implementación del verificador en Node, que comprueba los mismos archivos: [verify/](../verify/README.md).
- Contratos de formato congelados con ejemplos públicos y esquemas: [examples/](../examples/README.md), [schemas/](../schemas/).
- Veinte decisiones de diseño registradas con alternativas descartadas: [decisions/](decisions/).

### 4. Cobertura de categorías y carácter extremo a extremo

- Categorías: la tabla de arriba.
- Extremo a extremo dentro de su ámbito: de la exportación del teléfono a la comprobación por el destinatario, pasando por selección, consentimiento, firma, intercambio (archivo o códigos), petición de contexto, ampliación, bloqueo y destrucción de emergencia, todo en la misma aplicación y sin servicios externos.

### 5. Calidad de la documentación y verificabilidad de los binarios

- Documentación de usuario: [GUIA](GUIA.md). Técnica: [INTERCAMBIO](INTERCAMBIO.md), [ESCRITORIO](ESCRITORIO.md), [IMPORTADOR](IMPORTADOR.md), [VALIDACION](VALIDACION.md).
- Compilación por destino: [BUILD](../BUILD.md). Reconstrucción con dos clones limpios y comparación de huellas: `npm run rebuild`, [REPRODUCIBILITY](../REPRODUCIBILITY.md).
- Inventario de componentes (CycloneDX 1.6) validado y puntuado en la integración continua: `npm run inventory` y `npm run sbom`.
- Publicación por etiqueta con `SHA256SUMS`: [release.yml](../.github/workflows/release.yml). **Pendiente:** el flujo no se ha ejecutado nunca; no hay ninguna release.
- Política de seguridad: [SECURITY](../SECURITY.md).

## Pendiente antes de la entrega del MVP

Por orden de peso para el jurado:

1. Primera release con instaladores de los seis destinos y `SHA256SUMS`, y la receta de reconstrucción sin error sobre un clon público.
2. Prueba con personas no técnicas, con sus resultados en [PRUEBA-USUARIOS](PRUEBA-USUARIOS.md).
3. Uso real en Windows, Linux y macOS con cámara, registrado en [VERIFICACION-MANUAL](VERIFICACION-MANUAL.md).
4. Ensayo cruzado de archivos entre los seis destinos en verde en la integración continua.
5. Importación de exportaciones de teléfonos reales con contenido ficticio.
