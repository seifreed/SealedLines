<p align="center">
  <img src="src-tauri/icons/source.svg" width="120" alt="Logo de SealedLines">
</p>

<h1 align="center">SealedLines</h1>

<p align="center">
  <strong>Comparte un mensaje. Conserva el resto en privado.</strong>
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/licencia-MIT-green?style=flat-square" alt="Licencia: MIT"></a>
  <img src="https://img.shields.io/badge/rust-1.100.1-orange?style=flat-square&logo=rust&logoColor=white" alt="Rust 1.100.1">
  <img src="https://img.shields.io/badge/tauri-2-blue?style=flat-square&logo=tauri&logoColor=white" alt="Tauri 2">
  <img src="https://img.shields.io/badge/node-26.15.1-339933?style=flat-square&logo=nodedotjs&logoColor=white" alt="Node 26.15.1">
</p>

<p align="center">
  <img src="https://img.shields.io/badge/plataformas-macOS%20%7C%20Windows%20%7C%20GNU%2FLinux-lightgrey?style=flat-square" alt="Plataformas: macOS, Windows y GNU/Linux">
  <img src="https://img.shields.io/badge/red-sin%20conexi%C3%B3n-blue?style=flat-square" alt="Funciona sin conexión">
  <a href="docs/GUIA.md"><img src="https://img.shields.io/badge/docs-gu%C3%ADa%20de%20usuario-blue?style=flat-square&logo=readthedocs&logoColor=white" alt="Guía de usuario"></a>
</p>

---

## Descripción

**SealedLines** es una aplicación de escritorio para enseñar solo las líneas necesarias de una conversación y mantener el resto en privado. Una fuente quiere mostrar una amenaza a una periodista sin revelar su conversación. La periodista necesita contexto: ¿a qué se refiere «eso»? SealedLines permite pedir el mensaje anterior y compartirlo únicamente si la fuente lo autoriza, conservando el recibo de la primera entrega.

| Posición | Primera entrega                      | Tras autorizar contexto              |
| -------- | ------------------------------------ | ------------------------------------ |
| 01       | Mensaje privado                      | Mensaje privado                      |
| 02       | Mensaje privado                      | A · Voy a denunciar el vertido.      |
| 03       | B · Si haces eso, no vuelvas mañana. | B · Si haces eso, no vuelvas mañana. |

### Características principales

| Característica                 | Descripción                                                                                                                         |
| ------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------- |
| **Divulgación selectiva**      | La fuente elige qué posiciones de un tramo de hasta 256 entradas puede leer el receptor                                             |
| **Consentimiento por pasos**   | Cada ampliación se revisa antes de autorizarla: lo nuevo, lo ya compartido y lo privado                                             |
| **Recibo conservado**          | Una ampliación válida mantiene literalmente el recibo inicial; nunca se emite uno nuevo                                             |
| **Verificación de firmas**     | El visor comprueba la firma exterior y la interior con bibliotecas JOSE y SD-JWT                                                    |
| **Almacenes cifrados**         | Fuente y visor guardan su estado en almacenes SQLCipher independientes                                                              |
| **Pánico y coacción**          | Borra los almacenes sin frase; una frase de coacción los destruye y abre uno vacío. Borrado razonable, no forense                   |
| **Sin red en ejecución**       | Sin cuentas, telemetría ni sincronización; el intercambio es manual, por archivos o por códigos en pantalla                         |
| **Intercambio sin archivos**   | Entrega, petición y ampliación pasan como códigos QR de una pantalla a la cámara de otro equipo, con la misma verificación          |
| **Diagnóstico sin exposición** | Registro local estructurado que nunca contiene mensajes, rutas ni identificadores; sin archivo salvo petición expresa               |
| **Verificador independiente**  | SealedLines Verify comprueba los archivos con Node, sin Tauri ni Rust                                                               |
| **Compilación reproducible**   | Dos clones limpios se comparan en una ruta fija; MSVC fija fecha y ruta PDB; resultados en [REPRODUCIBILITY.md](REPRODUCIBILITY.md) |
| **Verificador para Android**   | Aplicación Android que solo verifica una entrega, por archivo o por códigos, con el mismo núcleo Rust y sin permiso de red          |
| **Verificador para iPhone**    | La misma aplicación para iOS. Se compila sin firmar: cada persona la instala con su equipo de desarrollo de Apple                   |

### Componentes

```text
Aplicación    Tauri 2 + React, interfaz en siete idiomas y guía en castellano
Núcleo        Rust: permisos, consentimiento, persistencia y verificación
Formatos      Perfil SealedLines v1 y v2 sobre JOSE y SD-JWT, contratos JSON Schema
Almacén       SQLCipher, un almacén por modo (fuente y visor)
Verificador   SealedLines Verify, CLI de Node sin dependencia del núcleo
Entrada       TXT de WhatsApp (Android e iOS) o JSON de un chat de Telegram Desktop
```

El núcleo Rust tiene la última palabra en permisos, selección, firma y verificación; React solo presenta proyecciones tipadas.

---

## Instalación

Versión de evaluación 0.1.0. Todavía no hay descargas públicas ni instaladores firmados para distribución, así que la aplicación se compila desde el código.

### Desde el código

Necesitas Rust 1.100.1, Node 26.15.1, npm 11.21.3 y los [requisitos nativos de Tauri](https://v2.tauri.app/start/prerequisites/).

```sh
git clone https://github.com/seifreed/SealedLines.git
cd SealedLines
npm ci
npm run tauri -- dev
```

### Generar un paquete

```sh
npm run package -- --bundles app   # macOS
npm run package -- --bundles nsis  # Windows
npm run package -- --bundles deb   # GNU/Linux
```

Los paquetes se generan en `target/release/bundle/`. Las dependencias se descargan durante el desarrollo, no durante el uso de la aplicación instalada. Consulta la [compilación por destino](BUILD.md).

---

## Inicio rápido

En la aplicación, pulsa **Probar con una conversación ficticia**. Puedes:

1. Pedir la posición 02, y denegarla o autorizarla.
2. Comprobar una copia modificada después de la firma.
3. Intentar continuar con otro recibo.
4. Examinar exactamente los archivos que conoce el destinatario.

El ejemplo utiliza el verificador real, solo en memoria; al salir se descarta su estado.

[Guion de 90 segundos](docs/DEMO.md) · [Guía de usuario](docs/GUIA.md)

## Recorridos visuales

![Entrega inicial, petición de contexto y ampliación autorizada](media/demo-divulgacion-selectiva.gif)

![Una copia modificada se rechaza y se conserva la lectura válida](media/demo-verificacion.gif)

Son recorridos ilustrados con datos ficticios. Muestran el orden y el resultado de cada acción; no son capturas ni sustituyen la comprobación dentro de la aplicación.

---

## Uso

### Cómo funciona

1. La fuente importa una conversación exportada, revisa su interpretación y elige un tramo continuo de hasta 256 entradas. Ninguna posición viene marcada para compartir.
2. Revisa lo que podrá leer el destinatario y el acumulado autorizado. El informe de exposición cuenta mensajes privados; su porcentaje **no mide anonimato**. Los nombres y fechas de cabecera no viajan, pero los datos escritos en los cuerpos se mantienen.
3. Guarda una entrega y la traslada por un canal privado. Quien tenga ese archivo podrá leerlo y reenviarlo.
4. El visor verifica ambas firmas y guarda el recibo. El estado del cotejo externo permanece visible. La periodista puede pedir una posición oculta; la fuente revisa lo nuevo, lo ya autorizado y lo que seguirá privado.
5. Una ampliación válida conserva literalmente el recibo inicial. Una discrepancia no sustituye la lectura válida. Denegar solo guarda la decisión en el dispositivo de la fuente y no genera una respuesta remota.

### Verificador independiente

[SealedLines Verify](verify/README.md) comprueba una entrega sin instalar Tauri ni compilar Rust. Funciona sin red después de preparar sus dependencias.

Quien solo recibe un archivo no necesita Node: `sealedlines-verify.html` es el mismo verificador en una sola página que se abre con doble clic, sin instalar nada y sin red. Se publica con cada versión; para construirlo, `npm run build:verify-html`. Su uso está en la [guía](docs/GUIA.md#comprobar-un-recibo-sin-instalar-nada).

```sh
# Preparar el verificador
npm --prefix verify ci --ignore-scripts

# Comprobar una entrega inicial
node verify/cli.mjs examples/interop/01-inicial.slines

# Comprobar una entrega con su petición y su ampliación
node verify/cli.mjs examples/interop/01-inicial.slines \
  examples/interop/02-pedir-contexto.slines \
  examples/interop/03-ampliacion.slines --show-text
```

| Opción                       | Descripción                                                   |
| ---------------------------- | ------------------------------------------------------------- |
| _(sin opciones)_             | Muestra referencia, estado y posiciones, sin cuerpos ni alias |
| `--show-text`                | Muestra también los cuerpos y alias divulgados, como JSON     |
| `--receipt-id IDENTIFICADOR` | Coteja una referencia recibida por otro canal                 |

Audita el conjunto de archivos indicado; no administra el estado persistente del visor.

---

## Qué protege y qué queda fuera

- La comprobación vincula texto, alias y posición al tramo firmado. **No acredita autenticidad de WhatsApp, autoría, fechas reales, chat completo, veracidad ni valor judicial.** El TXT puede haberse editado antes de la primera firma.
- La primera clave viene de quien envía. Cotejar el identificador íntegro por otro canal compara referencias; no identifica por sí mismo a una persona. Una discrepancia pausa nuevas peticiones y ampliaciones.
- Las entregas nuevas usan el formato v2: el recibo se rellena hasta un tamaño fijo (16, 32, 64, 128 o 256 posiciones) y el tramo se coloca en un punto aleatorio, así que quien recibe no sabe cuántos mensajes hay ni cuántos quedan antes y después de lo revelado. Sigue viendo el cubo de tamaño, las distancias entre mensajes revelados y la longitud de cada texto entregado. Los expedientes creados antes con el formato v1 lo conservan: en ellos los huecos revelan sus posiciones y el número exacto de mensajes del tramo.
- Los cuerpos y su combinación pueden identificar a personas. Una entrega previa no puede revocarse.
- El cifrado protege el almacén cerrado. No impide capturas, reenvíos, copias de seguridad ni un sistema operativo comprometido.
- El importador se prueba solo con muestras sintéticas: trece formas de exportación de WhatsApp (cabecera de Android y de iOS; fechas día/mes, mes/día y año primero con barra, punto o guion; reloj de 12 y de 24 horas; marcadores de multimedia, adjunto, eliminado y editado) y el JSON de un chat de Telegram Desktop. La lista exacta, lo que se rechaza y lo que queda sin verificar están en [docs/IMPORTADOR.md](docs/IMPORTADOR.md). No se anuncia compatibilidad universal ni se ha verificado con exportaciones de teléfonos reales.

[A quién protege y de qué: un caso completo](docs/CASO.md) · [Modelo de amenazas y aceptación](docs/VALIDACION.md) · [Formatos v1 y v2](docs/INTERCAMBIO.md)

---

## Estado por plataforma

Utiliza material ficticio mientras se cierran las verificaciones pendientes.

| Plataforma            | Evidencia disponible                                                                                                          | Pendiente                                                                                                                          |
| --------------------- | ----------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------- |
| macOS ARM64           | Control completo en local y en la integración continua; paquete `app`                                                         | Repetir el recorrido manual con el código actual, cámara real, firma de distribución y notarización                                |
| macOS Intel           | Control completo y paquete `app` en la integración continua                                                                   | Abrir y usar la aplicación                                                                                                         |
| GNU/Linux x64 y ARM64 | Control completo y paquete `deb` en la integración continua (Ubuntu)                                                          | Instalación en un escritorio, portales, sesión y cámara reales                                                                     |
| Windows x64 y ARM64   | Checks y NSIS pasaron; `/Brepro` y `/PDBALTPATH` no igualaron los ejecutables; se prueba checkout secuencial en ruta fija     | Repetir reconstrucciones; instalar y ejecutar ambos modos                                                                          |
| Android 10+           | APK de depuración; 89 pruebas instrumentadas y lectura de archivo y códigos en emulador Android API 35                        | Teléfono y cámara reales, TalkBack, firma de distribución                                                                          |
| iOS 17+               | Compilación sin firmar; el menú de idioma accesible compila para simulador, pero sus pruebas instrumentadas siguen pendientes | Ejecutar pruebas en simulador; iPhone y cámara reales, «Compartir» desde otras aplicaciones, VoiceOver, firma con un equipo propio |

La integración continua compila, prueba y empaqueta, pero no abre la ventana. El recuento de pruebas, las ejecuciones concretas y lo que sigue pendiente (release con huellas, ensayo cruzado entre sistemas, prueba con personas, exportaciones de teléfonos reales) están en [docs/RESULTADOS.md](docs/RESULTADOS.md). La lista para comprobarlo a mano está en [docs/VERIFICACION-MANUAL.md](docs/VERIFICACION-MANUAL.md).

---

## Documentación

- Guía de usuario: [docs/GUIA.md](docs/GUIA.md)
- A quién protege y de qué, con un caso completo: [docs/CASO.md](docs/CASO.md)
- Demostración con datos ficticios: [docs/DEMO.md](docs/DEMO.md)
- Formato de intercambio v1 y v2: [docs/INTERCAMBIO.md](docs/INTERCAMBIO.md)
- Modelo de amenazas y validación: [docs/VALIDACION.md](docs/VALIDACION.md)
- Importación de conversaciones: [docs/IMPORTADOR.md](docs/IMPORTADOR.md)
- Arquitectura y almacenamiento: [docs/ESCRITORIO.md](docs/ESCRITORIO.md)
- Resultados y límites: [docs/RESULTADOS.md](docs/RESULTADOS.md)
- Encaje en #cryptograFREE, categorías y evidencia por criterio: [docs/CANDIDATURA.md](docs/CANDIDATURA.md)
- Verificación manual por sistema: [docs/VERIFICACION-MANUAL.md](docs/VERIFICACION-MANUAL.md)
- Prueba con personas no técnicas: [docs/PRUEBA-USUARIOS.md](docs/PRUEBA-USUARIOS.md)
- Registro y diagnóstico: [docs/OBSERVABILIDAD.md](docs/OBSERVABILIDAD.md)
- Reconstrucciones y huellas: [REPRODUCIBILITY.md](REPRODUCIBILITY.md)
- Política de seguridad: [SECURITY.md](SECURITY.md)
- Registro de decisiones: [docs/decisions/](docs/decisions/)

---

## Requisitos

- Rust 1.100.1, fijado en [rust-toolchain.toml](rust-toolchain.toml)
- Node 26.15.1 y npm 11.21.3
- [Requisitos nativos de Tauri 2](https://v2.tauri.app/start/prerequisites/) para tu sistema
- Consulta [Cargo.toml](Cargo.toml) y [package.json](package.json) para la lista completa de dependencias

---

## Contribuir

Las contribuciones son bienvenidas. Antes de enviar un cambio, ejecuta el control completo:

```sh
sh scripts/check.sh
```

Incluye formato, tipos, pruebas, Clippy, compilación con dependencias bloqueadas, intercambio, contraste, `cargo audit`, `cargo machete` y auditorías npm.

1. Haz un fork del repositorio
2. Crea una rama (`git checkout -b feature/tu-cambio`)
3. Confirma los cambios (`git commit -m "Describe tu cambio"`)
4. Súbela (`git push origin feature/tu-cambio`)
5. Abre una pull request

Usa únicamente material sintético en pruebas, documentación y capturas. Las diferencias nativas de SQLCipher y OpenSSL y la revisión de redistribución siguen abiertas en la [decisión 0005](docs/decisions/0005-motor-sqlcipher.md).

---

## Licencia

Este proyecto se distribuye bajo la licencia MIT; consulta [LICENSE](LICENSE). Los avisos de las bibliotecas de terceros están en [NOTICE](NOTICE) y [docs/third-party/](docs/third-party/).

**Autor**

- Marc Rivero
- Repositorio: [github.com/seifreed/SealedLines](https://github.com/seifreed/SealedLines)

---

<p align="center">
  <sub>Hecho para compartir pruebas sin exponer la conversación entera</sub>
</p>
