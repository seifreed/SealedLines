// Textos de lo que dice el núcleo, en valenciano. Cada entrada es la de la clave
// que el núcleo envía; los huecos `{nombre}` son los datos de esa clave.
import type { Catalog } from "../messages";

const notices: Catalog["core"]["notices"] = {
  locked: "Magatzem bloquejat. Els esborranys s'han descartat",
  vault_open: "Magatzem obert. La frase no té recuperació remota",
  case_removed:
    "Expedient eliminat només d'este magatzem. Les còpies compartides continuen fora del teu control",
  export_cancelled: "Cancel·lat. No s'ha creat cap fitxer",
  request_denied:
    "Petició denegada només en este dispositiu. No s'ha creat cap resposta",
  file_written:
    "Fitxer creat. Envia'l per un canal privat. Açò no en confirma la recepció",
  file_pending:
    "Pot ser que el fitxer s'haja guardat. Pots repetir l'exportació des de les eixides",
  delivery_verified:
    "La signatura coincidix amb la clau inclosa. Encara no has acarat el rebut amb la font",
  grant_verified: "El missatge {position} coincidix amb el rebut inicial",
  already_verified: "Ja s'havia comprovat. L'expedient no s'ha modificat",
  codes_shown:
    "Mostra estos codis a la càmera de l'altre equip. No s'ha escrit cap fitxer i açò no en confirma la recepció",
  codes_withdrawn:
    "Codis retirats. L'eixida continua disponible en este expedient; mostrar-la no en confirma la recepció",
  scan_started:
    "Apunta la càmera als codis de l'altre equip. Les imatges no es guarden",
  scan_cancelled: "Lectura cancel·lada. La càmera s'ha tancat",
  scan_done: "Codis llegits. La càmera s'ha tancat",
  duress_saved:
    "Frase de coacció guardada. Si algú t'obliga a obrir este mode, escriu-la en lloc de la teua",
  duress_cleared: "Este mode ja no té frase de coacció",
  wipe_unfinished:
    "Hi ha un esborrament de pànic sense completar: el que vas demanar destruir pot continuar en este equip. Repetix l'esborrament",
  demo_started: "Conversa fictícia en memòria. No es guarda ni s'exporta",
  demo_other_receipt:
    "El verificador ha rebutjat l'altre rebut. Es conserva l'última lectura vàlida i la seua referència",
  demo_tampered:
    "El verificador ha rebutjat la còpia modificada. Es conserva l'última lectura vàlida. Els canvis anteriors a la primera signatura queden fora d'esta comprovació",
  demo_granted:
    "L'ampliació conserva el mateix rebut inicial. Només s'hi afegeix el {position}",
  demo_denied:
    "Decisió local de la font: no s'ha creat cap resposta. El missatge {position} continua privat",
};

const refusals: Catalog["core"]["refusals"] = {
  no_mode: "Tria un mode",
  other_mode: "Esta operació pertany a l'altre mode",
  unlock_first: "Desbloqueja el magatzem",
  lock_first: "Bloqueja el magatzem abans d'obrir-ne un altre",
  no_import: "Importa una conversa",
  no_demo: "Obri l'exemple fictici",
  no_case: "Obri un expedient",
  no_draft: "Prepara un tram",
  no_codes: "No hi ha codis en pantalla",
  review_range: "Revisa el tram",
  review_selection: "Torna a revisar la selecció",
  review_draft: "Revisa l'etiqueta del destinatari i tria almenys un missatge",
  label_taken:
    "Ja hi ha un expedient amb eixa etiqueta. Utilitza'n una altra per a este destinatari",
  review_request: "Revisa la petició",
  review_delivery: "Revisa el lliurament",
  wrong_preview: "La vista no correspon a esta decisió",
  reopen_scanner: "Torna a obrir el lector de codis",
  page_out_of_range: "Pàgina fora de límits",
  unreadable_file: "Fitxer incompatible o il·legible",
  only_requests: "En este mode només s'obren peticions",
  only_deliveries: "En este mode només s'obren lliuraments o ampliacions",
  repeat_phrase: "Repetix la frase per a crear el magatzem",
  confirm_wipe: "Confirma l'esborrament per a continuar",
  confirm_delete: "Confirma que vols esborrar este expedient",
  monitor_unavailable: "No està disponible el control de bloqueig del sistema",
  directory: "No es pot preparar el directori privat",
  phrase_policy:
    "Revisa la frase i la seua confirmació ({min_chars} caràcters a {max_bytes} bytes)",
  demo_not_granted: "Autoritza primer el context fictici",
  demo_verifier: "L'assaig no ha conservat la lectura vàlida",
  format: "No es pot llegir este lliurament",
  version: "Format d'una altra versió",
  limit: "El fitxer supera el límit admés",
  profile: "No s'ha pogut comprovar el perfil",
  internal: "No s'ha pogut generar el lliurament. No s'ha creat res",
  signature: "No s'ha pogut comprovar el lliurament",
  unknown_receipt: "Falta el lliurament inicial d'este cas",
  receipt_conflict: "La referència diferix de la que conserves",
  compare_mismatch:
    "Els identificadors no coincidixen. Confirma-ho amb la font",
  request_mismatch:
    "No hi ha cap petició pendent que corresponga a este missatge",
  already_exposed: "Eixa posició ja està autoritzada en este expedient",
  consent_required: "Confirma que tot el tram quedarà visible",
  filler: "Eixa posició és de farciment: no hi ha cap missatge per a compartir",
  import_input: "No s'ha pogut obrir eixe fitxer. Tria un fitxer de conversa",
  import_size:
    "El fitxer supera la grandària màxima de {max_mebibytes} MiB. No se n'ha llegit cap part",
  import_encoding: "El fitxer no és text UTF-8 llegible",
  import_header: "El fitxer no té el format d'una conversa exportada",
  import_count: "El fitxer té més de {max_records} registres",
  import_range:
    "Tria un tram continu de 1 a {max_messages} missatges dins del fitxer",
  import_barrier:
    "El tram travessa un esdeveniment, un adjunt o un missatge no apte. Tria uns altres extrems",
  import_participants:
    "El tram té més de {max_participants} participants. Tria'n un de més xicotet",
  import_review: "La revisió ha canviat. Torna a revisar el tram",
  import_date_order:
    "Indica abans si les dates del fitxer comencen pel dia o pel mes",
  import_json: "El fitxer no és l'exportació d'un xat de Telegram",
  codes_empty: "No hi ha res per a mostrar com a codis",
  codes_too_large:
    "Esta eixida és massa gran per a mostrar-la com a codis. Guarda-la com a fitxer",
  codes_frame: "Eixe codi no pertany a un intercanvi de SealedLines",
  codes_version:
    "Els codis utilitzen un format d'una altra versió. Utilitza l'intercanvi per fitxer",
  codes_foreign:
    "Eixe codi pertany a un altre enviament. Cancel·la la lectura i torna a començar",
  codes_digest:
    "Els codis llegits no formen un enviament íntegre. La lectura torna a començar",
  codes_image: "No s'ha pogut llegir la imatge de la càmera",
  vault_exists: "El magatzem ja existix. No s'ha substituït",
  vault_unopenable: "No es pot obrir el magatzem",
  vault_engine: "El xifratge local no està disponible",
  vault_mode: "El magatzem pertany a un altre mode",
  vault_busy: "El magatzem està obert en una altra sessió",
  vault_write: "No s'ha pogut guardar l'operació",
  vault_wipe:
    "No s'ha pogut completar l'esborrament. El magatzem pot continuar en este equip. Torna-ho a provar",
  vault_wipe_residue:
    "El magatzem ja no es pot obrir, però queden fitxers sense eliminar a la carpeta de dades. Torna-ho a provar o elimina'ls a mà",
  duress_current: "La frase actual del magatzem no és correcta",
  duress_same:
    "La frase de coacció ha de ser diferent de la frase del magatzem",
  duress_write: "No s'ha pogut guardar el canvi. No s'ha modificat res",
  finish_draft:
    "Hi ha una conversa o un esborrany a mitges. Acaba'l o descarta'l abans de continuar",
  destination_taken:
    "Ja existix un fitxer amb eixe nom i no se substituïx. Guarda'l amb un altre nom o en una altra carpeta. No s'ha guardat res",
};

const rejections: Catalog["core"]["rejections"] = {
  unauthorized_window: "Finestra no autoritzada",
  task_failed: "No s'ha pogut completar l'operació",
  controller_poisoned: "Reinicia l'aplicació",
};

const warnings: Catalog["core"]["warnings"] = {
  continuation: "Missatge amb continuacions: revisa'n els límits",
  ambiguous_date: "Data ambigua: l'ordre de dia i mes l'has indicat tu",
  clock_backwards: "L'hora retrocedix: es conserva l'ordre del TXT",
  delimiters: "Diversos delimitadors: confirma on comença el cos",
  invisible: "Hi ha caràcters invisibles o bidireccionals",
  similar_labels: "Hi ha etiquetes semblants: no es fusionen participants",
  edited: "Missatge editat: es conserva el text exportat, amb la seua marca",
  forwarded: "Missatge reenviat: l'àlies és de qui el va reenviar",
};

const labels: Catalog["core"]["labels"] = {
  receipt: "Rebut {short_id}…",
};

export const core: Catalog["core"] = {
  notices,
  refusals,
  rejections,
  warnings,
  labels,
};
