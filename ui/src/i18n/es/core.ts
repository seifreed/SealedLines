// Textos de lo que dice el núcleo. El núcleo no redacta: envía una clave
// estable con sus datos (`ipc/text.ts`) y aquí está el texto de cada una.
// `components/coreText.ts` comprueba al compilar que hay una entrada por clave,
// ni una más ni una menos, y que sus huecos `{nombre}` son los datos de esa
// clave.

/** Avisos de estado: lo que el núcleo cuenta tras una acción. */
const notices = {
  locked: "Almacén bloqueado. Los borradores se han descartado",
  vault_open: "Almacén abierto. La frase no tiene recuperación remota",
  case_removed:
    "Expediente eliminado solo de este almacén. Las copias compartidas permanecen fuera de tu control",
  export_cancelled: "Cancelado. No se ha creado un archivo",
  request_denied:
    "Petición denegada solo en este dispositivo. No se ha creado respuesta",
  file_written:
    "Archivo creado. Envíalo por un canal privado. Esto no confirma su recepción",
  file_pending:
    "El archivo podría haberse guardado. Puedes repetir la exportación desde las salidas",
  delivery_verified:
    "La firma coincide con la clave incluida. Todavía no has cotejado el recibo con la fuente",
  grant_verified: "El mensaje {position} coincide con el recibo inicial",
  already_verified: "Ya se había comprobado. No se ha modificado el expediente",
  codes_shown:
    "Muestra estos códigos a la cámara del otro equipo. No se ha escrito ningún archivo y esto no confirma su recepción",
  codes_withdrawn:
    "Códigos retirados. La salida sigue disponible en este expediente; mostrarla no confirma su recepción",
  scan_started:
    "Apunta la cámara a los códigos del otro equipo. Las imágenes no se guardan",
  scan_cancelled: "Lectura cancelada. La cámara se ha cerrado",
  scan_done: "Códigos leídos. La cámara se ha cerrado",
  duress_saved:
    "Frase de coacción guardada. Si alguien te obliga a abrir este modo, escríbela en lugar de la tuya",
  duress_cleared: "Este modo ya no tiene frase de coacción",
  wipe_unfinished:
    "Hay un borrado de pánico sin completar: lo que pediste destruir puede seguir en este equipo. Repite el borrado",
  demo_started: "Conversación ficticia en memoria. No se guarda ni exporta",
  demo_other_receipt:
    "El verificador rechazó el otro recibo. Se conserva la última lectura válida y su referencia",
  demo_tampered:
    "El verificador rechazó la copia modificada. Se conserva la última lectura válida. Los cambios anteriores a la primera firma quedan fuera de esta comprobación",
  demo_granted:
    "La ampliación conserva el mismo recibo inicial. Solo se añade {position}",
  demo_denied:
    "Decisión local de la fuente: no se ha creado ninguna respuesta. El mensaje {position} sigue privado",
} as const;

/** Motivos de fallo: el texto de cada rechazo de una acción. */
const refusals = {
  no_mode: "Elige un modo",
  other_mode: "Esta operación pertenece al otro modo",
  unlock_first: "Desbloquea el almacén",
  lock_first: "Bloquea el almacén antes de abrir otro",
  no_import: "Importa una conversación",
  no_demo: "Abre el ejemplo ficticio",
  no_case: "Abre un expediente",
  no_draft: "Prepara un tramo",
  no_codes: "No hay códigos en pantalla",
  review_range: "Revisa el tramo",
  review_selection: "Vuelve a revisar la selección",
  review_draft:
    "Revisa la etiqueta del destinatario y elige al menos un mensaje",
  label_taken:
    "Ya hay un expediente con esa etiqueta. Usa otra para este destinatario",
  review_request: "Revisa la petición",
  review_delivery: "Revisa la entrega",
  wrong_preview: "La vista no corresponde a esta decisión",
  reopen_scanner: "Abre de nuevo el lector de códigos",
  page_out_of_range: "Página fuera de límites",
  unreadable_file: "Archivo incompatible o ilegible",
  only_requests: "En este modo solo se abren peticiones",
  only_deliveries: "En este modo solo se abren entregas o ampliaciones",
  repeat_phrase: "Repite la frase para crear el almacén",
  confirm_wipe: "Confirma el borrado para continuar",
  confirm_delete: "Confirma que quieres borrar este expediente",
  monitor_unavailable: "No está disponible el control de bloqueo del sistema",
  directory: "No se puede preparar el directorio privado",
  phrase_policy:
    "Revisa la frase y su confirmación ({min_chars} caracteres a {max_bytes} bytes)",
  demo_not_granted: "Autoriza primero el contexto ficticio",
  demo_verifier: "El ensayo no ha conservado la lectura válida",
  format: "No se puede leer esta entrega",
  version: "Formato de otra versión",
  limit: "El archivo supera el límite admitido",
  profile: "No se pudo comprobar el perfil",
  internal: "No se pudo generar la entrega. No se ha creado nada",
  signature: "No se pudo comprobar la entrega",
  unknown_receipt: "Falta la entrega inicial de este caso",
  receipt_conflict: "La referencia difiere de la que conservas",
  compare_mismatch:
    "Los identificadores no coinciden. Confírmalo con la fuente",
  request_mismatch:
    "No hay una petición pendiente que corresponda a este mensaje",
  already_exposed: "Esa posición ya está autorizada en este expediente",
  consent_required: "Confirma que todo el tramo quedará visible",
  filler: "Esa posición es de relleno: no hay ningún mensaje que compartir",
  import_input:
    "No se ha podido abrir ese archivo. Elige un archivo de conversación",
  import_size:
    "El archivo supera el tamaño máximo de {max_mebibytes} MiB. No se ha leído una parte",
  import_encoding: "El archivo no es texto UTF-8 legible",
  import_header: "El archivo no tiene el formato de una conversación exportada",
  import_count: "El archivo tiene más de {max_records} registros",
  import_range:
    "Elige un tramo continuo de 1 a {max_messages} mensajes dentro del archivo",
  import_barrier:
    "El tramo cruza un evento, un adjunto o un mensaje no apto. Elige otros extremos",
  import_participants:
    "El tramo tiene más de {max_participants} participantes. Elige uno menor",
  import_review: "La revisión ha cambiado. Vuelve a revisar el tramo",
  import_date_order:
    "Indica antes si las fechas del archivo empiezan por el día o el mes",
  import_json: "El archivo no es la exportación de un chat de Telegram",
  codes_empty: "No hay nada que mostrar como códigos",
  codes_too_large:
    "Esta salida es demasiado grande para mostrarla como códigos. Guárdala como archivo",
  codes_frame: "Ese código no pertenece a un intercambio de SealedLines",
  codes_version:
    "Los códigos usan un formato de otra versión. Usa el intercambio por archivo",
  codes_foreign:
    "Ese código pertenece a otro envío. Cancela la lectura y vuelve a empezar",
  codes_digest:
    "Los códigos leídos no forman un envío íntegro. La lectura empieza de nuevo",
  codes_image: "No se pudo leer la imagen de la cámara",
  vault_exists: "El almacén ya existe. No se ha sustituido",
  vault_unopenable: "No se puede abrir el almacén",
  vault_engine: "El cifrado local no está disponible",
  vault_mode: "El almacén pertenece a otro modo",
  vault_busy: "El almacén está abierto en otra sesión",
  vault_write: "No se pudo guardar la operación",
  vault_wipe:
    "No se pudo completar el borrado. El almacén puede seguir en este equipo. Vuelve a intentarlo",
  vault_wipe_residue:
    "El almacén ya no se puede abrir, pero quedan archivos sin eliminar en la carpeta de datos. Vuelve a intentarlo o elimínalos a mano",
  duress_current: "La frase actual del almacén no es correcta",
  duress_same: "La frase de coacción debe ser distinta de la frase del almacén",
  duress_write: "No se pudo guardar el cambio. No se ha modificado nada",
  finish_draft:
    "Hay una conversación o un borrador a medias. Termínalo o descártalo antes de continuar",
  destination_taken:
    "Ya existe un archivo con ese nombre y no se sustituye. Guárdalo con otro nombre o en otra carpeta. No se ha guardado nada",
} as const;

/** Rechazos del adaptador: la llamada no llegó al controlador. */
const rejections = {
  unauthorized_window: "Ventana no autorizada",
  task_failed: "No se pudo completar la operación",
  controller_poisoned: "Reinicia la aplicación",
} as const;

/** Advertencias del importador sobre un registro o un tramo. */
const warnings = {
  continuation: "Mensaje con continuaciones: revisa sus límites",
  ambiguous_date: "Fecha ambigua: el orden de día y mes lo has indicado tú",
  clock_backwards: "La hora retrocede: se conserva el orden del TXT",
  delimiters: "Varios delimitadores: confirma dónde comienza el cuerpo",
  invisible: "Hay caracteres invisibles o bidireccionales",
  similar_labels: "Hay etiquetas parecidas: no se fusionan participantes",
  edited: "Mensaje editado: se conserva el texto exportado, con su marca",
  forwarded: "Mensaje reenviado: el alias es de quien lo reenvió",
} as const;

/** Nombres que la interfaz da a lo que la persona no ha nombrado. */
const labels = {
  receipt: "Recibo {short_id}…",
} as const;

export const core = {
  notices,
  refusals,
  rejections,
  warnings,
  labels,
} as const;
