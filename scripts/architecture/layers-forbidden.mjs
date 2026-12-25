// Las API del sistema que la aplicación de iOS tiene prohibidas por su nombre (decisión 0040):
// las que se sabe que guardan, registran o sacan el contenido, y el dispositivo fuera de los
// adaptadores. Valen aunque la aplicación declare algo que se llame igual. Lo que nadie pensó en
// prohibir lo veta la otra mitad de la medida, la lista de lo permitido (`layers-allowed.mjs`).

// Las API del sistema no las declara ninguna fuente de la aplicación: estas listas sí están
// escritas a mano, y son nombres del SDK de Apple, no de este proyecto.

/**
 * La red y la sincronización con otros equipos, también por las vistas que cargan una dirección.
 * La aplicación no las usa en ninguna capa.
 */
const NETWORK = [
  "URLSession*",
  "NSURLSession*",
  "URLRequest",
  "NSURLConnection",
  "NSUbiquitousKeyValueStore",
  "NWConnection",
  "AsyncImage",
  "WKWebView",
  "SFSafariViewController",
];

/**
 * Lo que guarda el estado de la pantalla sin que nadie lo pida: ajustes y restauración desde
 * una vista de SwiftUI, y archivado de objetos. Nada del contenido se guarda, en ninguna capa.
 */
const KEPT_STATE = [
  "AppStorage",
  "SceneStorage",
  "NSKeyedArchiver",
  "NSKeyedUnarchiver",
  "SecItem*",
  "CFPreferences*",
];

/**
 * El registro y la salida estándar. Todas las capas tienen contenido en las manos (el dominio
 * lo lee del núcleo, la presentación lo guarda en el estado, los adaptadores leen el archivo y
 * la imagen, las vistas lo pintan y la raíz recibe las direcciones de lo entregado), así que
 * un registro en cualquiera puede llevárselo: ninguna registra nada.
 */
const LOGGING = [
  "print",
  "debugPrint",
  "dump",
  "NSLog",
  "NSLogv",
  "os_log",
  "os_signpost",
  "Logger",
  "OSLog",
  "OSSignposter",
];

/**
 * Escribir un archivo. La aplicación no escribe ninguno, tampoco desde un adaptador: `write` es
 * `write(to:)` y `write(toFile:)` de `Data` y `String`, y lo que escribe `FileHandle`.
 */
const WRITING = [
  "write",
  "OutputStream",
  "createFile",
  "fopen",
  "fwrite",
  "fputs",
  "puts",
  "fileExporter",
  "fileMover",
  "UIImageWriteToSavedPhotosAlbum",
  "UISaveVideoAtPathToSavedPhotosAlbum",
];

/**
 * Por donde el contenido sale de la aplicación sin pasar por `LocalClipboard`: compartirlo,
 * abrir un enlace, arrastrarlo, imprimirlo, dejar que SwiftUI lo copie (`textSelection`) o
 * anunciar al sistema lo que se está haciendo (`userActivity`). En ninguna capa.
 */
const LEAVING = [
  "ShareLink",
  "Link",
  "UIActivityViewController",
  "UIDocumentInteractionController",
  "openURL",
  "OpenURLAction",
  "textSelection",
  "draggable",
  "onDrag",
  "UIDragInteraction",
  "NSItemProvider",
  "copyable",
  "cuttable",
  "UIPrint*",
  "userActivity",
];

/**
 * Leer una dirección que puede ser remota: `Data(contentsOf:)` y `String(contentsOfFile:)` leen
 * también de la red. Los archivos se leen con `FileHandle`, que solo abre los del dispositivo.
 */
const READING_ADDRESSES = ["contentsOf", "contentsOfFile"];

/**
 * La actividad que el sistema guarda para restaurar o continuar en otro equipo. Solo la nombra
 * la raíz de composición, y solo porque el delegado de la escena tiene que contestar al sistema
 * que no hay ninguna (`stateRestorationActivity`).
 */
export const ACTIVITY = ["NSUserActivity"];

/**
 * El dispositivo: archivos, ajustes, recursos de la aplicación, avisos del sistema, el proceso,
 * el portapapeles y la cámara. Solo lo toca un adaptador. `resourceBytes` es la lectura
 * asíncrona de una dirección.
 */
export const DEVICE = [
  "FileManager",
  "FileHandle",
  "NSFileCoordinator",
  "InputStream",
  "UserDefaults",
  "Bundle",
  "NotificationCenter",
  "ProcessInfo",
  "UIPasteboard",
  "AVCapture*",
  "resourceBytes",
];

/** Lo que no hace ninguna capa. */
export const NOWHERE = [
  ...NETWORK,
  ...KEPT_STATE,
  ...LOGGING,
  ...WRITING,
  ...LEAVING,
  ...READING_ADDRESSES,
];
export const NOT_AN_ADAPTER = [...NOWHERE, ...ACTIVITY, ...DEVICE];
