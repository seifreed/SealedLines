// Textos de lo que dice el núcleo, en gallego. Cada entrada es la de la clave
// que el núcleo envía; los huecos `{nombre}` son los datos de esa clave.
import type { Catalog } from "../messages";

const notices: Catalog["core"]["notices"] = {
  locked: "Almacén bloqueado. Descartáronse os borradores",
  vault_open: "Almacén aberto. A frase non ten recuperación remota",
  case_removed:
    "Expediente eliminado só deste almacén. As copias compartidas permanecen fóra do teu control",
  export_cancelled: "Cancelado. Non se creou ningún ficheiro",
  request_denied:
    "Petición denegada só neste dispositivo. Non se creou ningunha resposta",
  file_written:
    "Ficheiro creado. Envíao por unha canle privada. Isto non confirma a súa recepción",
  file_pending:
    "O ficheiro podería terse gardado. Podes repetir a exportación desde as saídas",
  delivery_verified:
    "A sinatura coincide coa clave incluída. Aínda non cotexaches o recibo coa fonte",
  grant_verified: "A mensaxe {position} coincide co recibo inicial",
  already_verified: "Xa se comprobara. Non se modificou o expediente",
  codes_shown:
    "Amosa estes códigos á cámara do outro equipo. Non se escribiu ningún ficheiro e isto non confirma a súa recepción",
  codes_withdrawn:
    "Códigos retirados. A saída segue dispoñible neste expediente; amosala non confirma a súa recepción",
  scan_started:
    "Apunta a cámara aos códigos do outro equipo. As imaxes non se gardan",
  scan_cancelled: "Lectura cancelada. Pechouse a cámara",
  scan_done: "Códigos lidos. Pechouse a cámara",
  duress_saved:
    "Frase de coacción gardada. Se alguén te obriga a abrir este modo, escríbea en lugar da túa",
  duress_cleared: "Este modo xa non ten frase de coacción",
  wipe_unfinished:
    "Hai un borrado de pánico sen completar: o que pediches destruír pode seguir neste equipo. Repite o borrado",
  demo_started: "Conversa ficticia en memoria. Non se garda nin se exporta",
  demo_other_receipt:
    "O verificador rexeitou o outro recibo. Consérvase a última lectura válida e a súa referencia",
  demo_tampered:
    "O verificador rexeitou a copia modificada. Consérvase a última lectura válida. Os cambios anteriores á primeira sinatura quedan fóra desta comprobación",
  demo_granted:
    "A ampliación conserva o mesmo recibo inicial. Só se engade a {position}",
  demo_denied:
    "Decisión local da fonte: non se creou ningunha resposta. A mensaxe {position} segue privada",
};

const refusals: Catalog["core"]["refusals"] = {
  no_mode: "Elixe un modo",
  other_mode: "Esta operación pertence ao outro modo",
  unlock_first: "Desbloquea o almacén",
  lock_first: "Bloquea o almacén antes de abrir outro",
  no_import: "Importa unha conversa",
  no_demo: "Abre o exemplo ficticio",
  no_case: "Abre un expediente",
  no_draft: "Prepara un tramo",
  no_codes: "Non hai códigos na pantalla",
  review_range: "Revisa o tramo",
  review_selection: "Volve revisar a selección",
  review_draft:
    "Revisa a etiqueta do destinatario e elixe polo menos unha mensaxe",
  label_taken:
    "Xa hai un expediente con esa etiqueta. Usa outra para este destinatario",
  review_request: "Revisa a petición",
  review_delivery: "Revisa a entrega",
  wrong_preview: "A vista non corresponde a esta decisión",
  reopen_scanner: "Abre de novo o lector de códigos",
  page_out_of_range: "Páxina fóra dos límites",
  unreadable_file: "Ficheiro incompatible ou ilexible",
  only_requests: "Neste modo só se abren peticións",
  only_deliveries: "Neste modo só se abren entregas ou ampliacións",
  repeat_phrase: "Repite a frase para crear o almacén",
  confirm_wipe: "Confirma o borrado para continuar",
  confirm_delete: "Confirma que queres borrar este expediente",
  monitor_unavailable: "Non está dispoñible o control de bloqueo do sistema",
  directory: "Non se pode preparar o directorio privado",
  phrase_policy:
    "Revisa a frase e a súa confirmación ({min_chars} caracteres a {max_bytes} bytes)",
  demo_not_granted: "Autoriza primeiro o contexto ficticio",
  demo_verifier: "O ensaio non conservou a lectura válida",
  format: "Non se pode ler esta entrega",
  version: "Formato doutra versión",
  limit: "O ficheiro supera o límite admitido",
  profile: "Non se puido comprobar o perfil",
  internal: "Non se puido xerar a entrega. Non se creou nada",
  signature: "Non se puido comprobar a entrega",
  unknown_receipt: "Falta a entrega inicial deste caso",
  receipt_conflict: "A referencia difire da que conservas",
  compare_mismatch: "Os identificadores non coinciden. Confírmao coa fonte",
  request_mismatch:
    "Non hai ningunha petición pendente que corresponda a esta mensaxe",
  already_exposed: "Esa posición xa está autorizada neste expediente",
  consent_required: "Confirma que todo o tramo quedará visible",
  filler: "Esa posición é de recheo: non hai ningunha mensaxe que compartir",
  import_input:
    "Non se puido abrir ese ficheiro. Elixe un ficheiro de conversa",
  import_size:
    "O ficheiro supera o tamaño máximo de {max_mebibytes} MiB. Non se leu ningunha parte",
  import_encoding: "O ficheiro non é texto UTF-8 lexible",
  import_header: "O ficheiro non ten o formato dunha conversa exportada",
  import_count: "O ficheiro ten máis de {max_records} rexistros",
  import_range:
    "Elixe un tramo continuo de 1 a {max_messages} mensaxes dentro do ficheiro",
  import_barrier:
    "O tramo cruza un evento, un anexo ou unha mensaxe non apta. Elixe outros extremos",
  import_participants:
    "O tramo ten máis de {max_participants} participantes. Elixe un menor",
  import_review: "A revisión cambiou. Volve revisar o tramo",
  import_date_order:
    "Indica antes se as datas do ficheiro comezan polo día ou polo mes",
  import_json: "O ficheiro non é a exportación dun chat de Telegram",
  codes_empty: "Non hai nada que amosar como códigos",
  codes_too_large:
    "Esta saída é demasiado grande para amosala como códigos. Gárdaa como ficheiro",
  codes_frame: "Ese código non pertence a un intercambio de SealedLines",
  codes_version:
    "Os códigos usan un formato doutra versión. Usa o intercambio por ficheiro",
  codes_foreign:
    "Ese código pertence a outro envío. Cancela a lectura e volve comezar",
  codes_digest:
    "Os códigos lidos non forman un envío íntegro. A lectura comeza de novo",
  codes_image: "Non se puido ler a imaxe da cámara",
  vault_exists: "O almacén xa existe. Non se substituíu",
  vault_unopenable: "Non se pode abrir o almacén",
  vault_engine: "O cifrado local non está dispoñible",
  vault_mode: "O almacén pertence a outro modo",
  vault_busy: "O almacén está aberto noutra sesión",
  vault_write: "Non se puido gardar a operación",
  vault_wipe:
    "Non se puido completar o borrado. O almacén pode seguir neste equipo. Téntao de novo",
  vault_wipe_residue:
    "O almacén xa non se pode abrir, pero quedan ficheiros sen eliminar no cartafol de datos. Téntao de novo ou elimínaos á man",
  duress_current: "A frase actual do almacén non é correcta",
  duress_same: "A frase de coacción debe ser distinta da frase do almacén",
  duress_write: "Non se puido gardar o cambio. Non se modificou nada",
  finish_draft:
    "Hai unha conversa ou un borrador a medias. Remátao ou descártao antes de continuar",
  destination_taken:
    "Xa existe un ficheiro con ese nome e non se substitúe. Gárdao con outro nome ou noutro cartafol. Non se gardou nada",
};

const rejections: Catalog["core"]["rejections"] = {
  unauthorized_window: "Xanela non autorizada",
  task_failed: "Non se puido completar a operación",
  controller_poisoned: "Reinicia a aplicación",
};

const warnings: Catalog["core"]["warnings"] = {
  continuation: "Mensaxe con continuacións: revisa os seus límites",
  ambiguous_date: "Data ambigua: a orde de día e mes indicáchela ti",
  clock_backwards: "A hora retrocede: consérvase a orde do TXT",
  delimiters: "Varios delimitadores: confirma onde comeza o corpo",
  invisible: "Hai caracteres invisibles ou bidireccionais",
  similar_labels: "Hai etiquetas parecidas: non se fusionan participantes",
  edited: "Mensaxe editada: consérvase o texto exportado, coa súa marca",
  forwarded: "Mensaxe reenviada: o alias é de quen a reenviou",
};

const labels: Catalog["core"]["labels"] = {
  receipt: "Recibo {short_id}…",
};

export const core: Catalog["core"] = {
  notices,
  refusals,
  rejections,
  warnings,
  labels,
};
