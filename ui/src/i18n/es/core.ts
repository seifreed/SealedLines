// Textos que escribe el núcleo: avisos, fallos y advertencias llegan ya
// redactados en castellano. Aquí se repiten tal cual, con una clave estable,
// para que cada idioma dé la suya; `core.test.ts` los coteja con las fuentes
// Rust. Un hueco `{nombre}` casa con el dato que el núcleo intercala.

/** Avisos de estado: lo que el núcleo cuenta tras una acción. */
const notices = {
  locked: "Almacén bloqueado. Los borradores se han descartado",
  vaultOpen: "Almacén abierto. La frase no tiene recuperación remota",
  caseRemoved:
    "Expediente eliminado solo de este almacén. Las copias compartidas permanecen fuera de tu control",
  exportCancelled: "Cancelado. No se ha creado un archivo",
  requestDenied:
    "Petición denegada solo en este dispositivo. No se ha creado respuesta",
  fileWritten:
    "Archivo creado. Envíalo por un canal privado. Esto no confirma su recepción",
  filePending:
    "El archivo podría haberse guardado. Puedes repetir la exportación desde las salidas",
  deliveryVerified:
    "La firma coincide con la clave incluida. Todavía no has cotejado el recibo con la fuente",
  grantVerified: "El mensaje {position} coincide con el recibo inicial",
  alreadyVerified: "Ya se había comprobado. No se ha modificado el expediente",
  codesShown:
    "Muestra estos códigos a la cámara del otro equipo. No se ha escrito ningún archivo y esto no confirma su recepción",
  codesWithdrawn:
    "Códigos retirados. La salida sigue disponible en este expediente; mostrarla no confirma su recepción",
  scanStarted:
    "Apunta la cámara a los códigos del otro equipo. Las imágenes no se guardan",
  scanCancelled: "Lectura cancelada. La cámara se ha cerrado",
  scanDone: "Códigos leídos. La cámara se ha cerrado",
  duressSaved:
    "Frase de coacción guardada. Si alguien te obliga a abrir este modo, escríbela en lugar de la tuya",
  duressCleared: "Este modo ya no tiene frase de coacción",
  demoStarted: "Conversación ficticia en memoria. No se guarda ni exporta",
  demoOtherReceipt:
    "El verificador rechazó el otro recibo. Se conserva la última lectura válida y su referencia",
  demoTampered:
    "El verificador rechazó la copia modificada. Se conserva la última lectura válida. Los cambios anteriores a la primera firma quedan fuera de esta comprobación",
  demoGranted:
    "La ampliación conserva el mismo recibo inicial. Solo se añade {position}",
  demoDenied:
    "Decisión local de la fuente: no se ha creado ninguna respuesta. El mensaje {position} sigue privado",
} as const;

/** Fallos de una acción: el texto que acompaña a cada rechazo del núcleo. */
const failures = {
  noMode: "Elige un modo",
  otherMode: "Esta operación pertenece al otro modo",
  unlockFirst: "Desbloquea el almacén",
  lockFirst: "Bloquea el almacén antes de abrir otro",
  noImport: "Importa una conversación",
  noDemo: "Abre el ejemplo ficticio",
  noCase: "Abre un expediente",
  noRange: "Prepara un tramo",
  noCodes: "No hay códigos en pantalla",
  reviewRange: "Revisa el tramo",
  reviewSelection: "Vuelve a revisar la selección",
  reviewDraft:
    "Revisa la etiqueta del destinatario y elige al menos un mensaje",
  labelTaken:
    "Ya hay un expediente con esa etiqueta. Usa otra para este destinatario",
  reviewRequest: "Revisa la petición",
  reviewDelivery: "Revisa la entrega",
  wrongPreview: "La vista no corresponde a esta decisión",
  reopenScanner: "Abre de nuevo el lector de códigos",
  pageOutOfRange: "Página fuera de límites",
  unreadableFile: "Archivo incompatible o ilegible",
  onlyRequests: "En este modo solo se abren peticiones",
  onlyDeliveries: "En este modo solo se abren entregas o ampliaciones",
  repeatPhrase: "Repite la frase para crear el almacén",
  confirmWipe: "Confirma el borrado para continuar",
  directory: "No se puede preparar el directorio privado",
  phrasePolicy:
    "Revisa la frase y su confirmación ({min} caracteres a {max} bytes)",
  demoNoRequest: "Petición ausente",
  demoNoDelivery: "Entrega ausente",
  demoPrepare: "El ejemplo no se pudo preparar",
  demoNotGranted: "Autoriza primero el contexto ficticio",
  demoVerifier: "El ensayo no ha conservado la lectura válida",
  format: "No se puede leer esta entrega",
  version: "Formato de otra versión",
  limit: "El archivo supera el límite admitido",
  profile: "No se pudo comprobar el perfil",
  internal: "No se pudo generar la entrega. No se ha creado nada",
  signature: "No se pudo comprobar la entrega",
  unknownReceipt: "Falta la entrega inicial de este caso",
  receiptConflict: "La referencia difiere de la que conservas",
  compareMismatch: "Los identificadores no coinciden. Confírmalo con la fuente",
  requestMismatch:
    "No hay una petición pendiente que corresponda a este mensaje",
  alreadyExposed: "Esa posición ya está autorizada en este expediente",
  consentRequired: "Confirma que todo el tramo quedará visible",
  filler: "Esa posición es de relleno: no hay ningún mensaje que compartir",
  importInput:
    "No se ha podido abrir ese archivo. Elige un archivo de conversación",
  importSize:
    "El archivo supera el tamaño máximo de {size} MiB. No se ha leído una parte",
  importEncoding: "El archivo no es texto UTF-8 legible",
  importHeader: "El archivo no tiene el formato de una conversación exportada",
  importCount: "El archivo tiene más de {count} registros",
  importRange:
    "Elige un tramo continuo de {min} a {max} mensajes dentro del archivo",
  importBarrier:
    "El tramo cruza un evento, un adjunto o un mensaje no apto. Elige otros extremos",
  importParticipants:
    "El tramo tiene más de {count} participantes. Elige uno menor",
  importReview: "La revisión ha cambiado. Vuelve a revisar el tramo",
  importDateOrder:
    "Indica antes si las fechas del archivo empiezan por el día o el mes",
  importJson: "El archivo no es la exportación de un chat de Telegram",
  codesEmpty: "No hay nada que mostrar como códigos",
  codesTooLarge:
    "Esta salida es demasiado grande para mostrarla como códigos. Guárdala como archivo",
  codesFrame: "Ese código no pertenece a un intercambio de SealedLines",
  codesVersion:
    "Los códigos usan un formato de otra versión. Usa el intercambio por archivo",
  codesForeign:
    "Ese código pertenece a otro envío. Cancela la lectura y vuelve a empezar",
  codesDigest:
    "Los códigos leídos no forman un envío íntegro. La lectura empieza de nuevo",
  codesImage: "No se pudo leer la imagen de la cámara",
  vaultExists: "El almacén ya existe. No se ha sustituido",
  vaultUnopenable: "No se puede abrir el almacén",
  vaultEngine: "El cifrado local no está disponible",
  vaultMode: "El almacén pertenece a otro modo",
  vaultBusy: "El almacén está abierto en otra sesión",
  vaultWrite: "No se pudo guardar la operación",
  vaultWipe:
    "No se pudo completar el borrado. El almacén puede seguir en este equipo. Vuelve a intentarlo",
  vaultWipeResidue:
    "El almacén ya no se puede abrir, pero quedan archivos sin eliminar en la carpeta de datos. Vuelve a intentarlo o elimínalos a mano",
  duressCurrent: "La frase actual del almacén no es correcta",
  duressSame: "La frase de coacción debe ser distinta de la frase del almacén",
  duressWrite: "No se pudo guardar el cambio. No se ha modificado nada",
  bridgeWindow: "Ventana no autorizada",
  bridgeTask: "No se pudo completar la operación",
  bridgeRestart: "Reinicia la aplicación",
  bridgeMonitor: "No está disponible el control de bloqueo del sistema",
} as const;

/** Advertencias del importador sobre un registro o un tramo. */
const warnings = {
  continuation: "Mensaje con continuaciones: revisa sus límites",
  ambiguousDate: "Fecha ambigua: el orden de día y mes lo has indicado tú",
  clockBackwards: "La hora retrocede: se conserva el orden del TXT",
  delimiters: "Varios delimitadores: confirma dónde comienza el cuerpo",
  invisible: "Hay caracteres invisibles o bidireccionales",
  similarLabels: "Hay etiquetas parecidas: no se fusionan participantes",
  edited: "Mensaje editado: se conserva el texto exportado, con su marca",
  forwarded: "Mensaje reenviado: el alias es de quien lo reenvió",
} as const;

/** Nombres que el núcleo pone a lo que la persona no ha nombrado. */
const labels = {
  receipt: "Recibo {short}…",
} as const;

export const core = { notices, failures, warnings, labels } as const;
