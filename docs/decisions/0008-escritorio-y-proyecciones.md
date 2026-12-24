# 0008 · Controlador Rust y escritorio local

Fecha: 2026-12-21. Estado: implementación y ensayo inicial de producción en macOS ARM64.

## Decisión

Un controlador Rust conserva rol, almacén, importación, borrador y una sola vista pendiente identificada por UUID y limitada a dos minutos. Un enum Action deserializable transporta decisiones, nunca rutas ni cuerpos para firmar. Las variantes vacías son objetos estructurados porque serde ignoraba campos extra en variantes unitarias aun con deny_unknown_fields; una prueba lo detectó y la entrada con path arbitrario ahora se rechaza.

El adaptador Tauri expone únicamente dispatch a la ventana main. Los selectores son RFD desde Rust. Las capacidades admiten ese comando, escucha de eventos y zoom; se deniega navegación externa. React recibe proyecciones serializables positivas: un hueco solo tiene posición y tipo. Ni claves privadas, sales del resto, instantáneas de persistencia ni SD-JWT completo tienen ruta IPC.

Se incorporan Tauri 2.13.1 (build 2.8.1), RFD 0.18.0, React 19.3.1, TypeScript 7.1.2 y Vite 8.4.5, versiones estables contrastadas con crates.io/npm. Tauri 3 alpha no se utiliza. Node 26.15.1 (LTS mantenido según eol-cli), npm 11.21.3 y archivos de bloqueo. Prettier y Vitest mantienen formato y pruebas. Los scripts de instalación de dependencias npm están deshabilitados.

## Bloqueo y plataformas

El motor controla inactividad con reloj de pared, verifica de nuevo al regresar de un selector y no renueva el plazo por sondeos de estado. El adaptador escucha sesión/suspensión con rightkit-power 0.2.0 en macOS/Windows y logind vía zbus 6.8.0 en Linux. Una revocación atómica impide confirmar un selector pendiente y cierra el almacén al liberar la sección serializada. Se bloquea conservadoramente ante cualquier cambio notificado de energía/sesión (acotado por la decisión 0034 a los que dicen que la persona deja el equipo). Sin vigilancia disponible no se permite desbloquear.

En Unix se mantienen permisos 0700/0600. En Windows se aplica una DACL protegida con el SID del usuario actual a directorio, base y bloqueo. La publicación usa MoveFileExW sin sustitución y con WRITE_THROUGH; tempfile por sí solo no ofrecía ese último parámetro. Estas ramas Windows están implementadas pero pendientes de ejecución nativa al registrar esta decisión.

La cubierta retira el contenido del DOM, no lo oculta con CSS. Al volver se consulta Rust. El primer ensayo nativo detectó una cubierta que no se retiraba con ciertos eventos de foco: se añaden notificación nativa y acción explícita de regreso. Ninguna de ellas evita el desbloqueo del almacén cuando corresponde.

## Evidencia y límites

37 pruebas Rust previas a integrar el test de monitor, siete pruebas de interfaz (incluida estructura accesible con axe) y compilación macOS de producción. Ensayo nativo del ejemplo: 03, petición de 02, consentimiento y ampliación con 01 privado también en accesibilidad. No se observaron conexiones TCP/UDP del proceso durante el ensayo. La auditoría de axe en jsdom no mide contraste: faltan lector de pantalla, zoom y pruebas completas de producción por plataforma.

Un caso nuevo emitido en Rust también se verificó con jose 6.3.1 y @sd-jwt/core 0.25.2 del repositorio mantenido Identity Common TS. No se utiliza el antiguo repositorio archivado. Esta evidencia acredita interoperabilidad del perfil probado, no conformidad universal con todos los perfiles SD-JWT.

Se mantiene la biblioteca de núcleo en módulos, sin añadir crates vacíos. Las pruebas del controlador simulan selectores y ejecutan el recorrido completo con almacenes reales. Los paquetes locales no son una publicación de producto ni una candidatura. Faltan resultados de la matriz nativa, caídas exhaustivas, reconstrucciones, inventario final y participantes. Las diferencias de versiones nativas de la decisión 0005 siguen abiertas.
