// Textos de lo que dice el núcleo, en catalán. Cada entrada es la de la clave
// que el núcleo envía; los huecos `{nombre}` son los datos de esa clave.
import type { Catalog } from "../messages";

const notices: Catalog["core"]["notices"] = {
  locked: "Magatzem bloquejat. Els esborranys s'han descartat",
  vault_open: "Magatzem obert. La frase no té recuperació remota",
  case_removed:
    "Expedient eliminat només d'aquest magatzem. Les còpies compartides continuen fora del teu control",
  export_cancelled: "Cancel·lat. No s'ha creat cap fitxer",
  request_denied:
    "Petició denegada només en aquest dispositiu. No s'ha creat cap resposta",
  file_written:
    "Fitxer creat. Envia'l per un canal privat. Això no en confirma la recepció",
  file_pending:
    "Pot ser que el fitxer s'hagi desat. Pots repetir l'exportació des de les sortides",
  delivery_verified:
    "La signatura coincideix amb la clau inclosa. Encara no has acarat el rebut amb la font",
  grant_verified: "El missatge {position} coincideix amb el rebut inicial",
  already_verified: "Ja s'havia comprovat. L'expedient no s'ha modificat",
  codes_shown:
    "Mostra aquests codis a la càmera de l'altre equip. No s'ha escrit cap fitxer i això no en confirma la recepció",
  codes_withdrawn:
    "Codis retirats. La sortida continua disponible en aquest expedient; mostrar-la no en confirma la recepció",
  scan_started:
    "Apunta la càmera als codis de l'altre equip. Les imatges no es desen",
  scan_cancelled: "Lectura cancel·lada. La càmera s'ha tancat",
  scan_done: "Codis llegits. La càmera s'ha tancat",
  duress_saved:
    "Frase de coacció desada. Si algú t'obliga a obrir aquest mode, escriu-la en lloc de la teva",
  duress_cleared: "Aquest mode ja no té frase de coacció",
  wipe_unfinished:
    "Hi ha un esborrament de pànic sense completar: el que vas demanar destruir pot continuar en aquest equip. Repeteix l'esborrament",
  demo_started: "Conversa fictícia en memòria. No es desa ni s'exporta",
  demo_other_receipt:
    "El verificador ha rebutjat l'altre rebut. Es conserva l'última lectura vàlida i la seva referència",
  demo_tampered:
    "El verificador ha rebutjat la còpia modificada. Es conserva l'última lectura vàlida. Els canvis anteriors a la primera signatura queden fora d'aquesta comprovació",
  demo_granted:
    "L'ampliació conserva el mateix rebut inicial. Només s'hi afegeix el {position}",
  demo_denied:
    "Decisió local de la font: no s'ha creat cap resposta. El missatge {position} continua privat",
};

const refusals: Catalog["core"]["refusals"] = {
  no_mode: "Tria un mode",
  other_mode: "Aquesta operació pertany a l'altre mode",
  unlock_first: "Desbloqueja el magatzem",
  lock_first: "Bloqueja el magatzem abans d'obrir-ne un altre",
  no_import: "Importa una conversa",
  no_demo: "Obre l'exemple fictici",
  no_case: "Obre un expedient",
  no_draft: "Prepara un tram",
  no_codes: "No hi ha codis en pantalla",
  review_range: "Revisa el tram",
  review_selection: "Torna a revisar la selecció",
  review_draft: "Revisa l'etiqueta del destinatari i tria almenys un missatge",
  label_taken:
    "Ja hi ha un expedient amb aquesta etiqueta. Fes-ne servir una altra per a aquest destinatari",
  review_request: "Revisa la petició",
  review_delivery: "Revisa el lliurament",
  wrong_preview: "La vista no correspon a aquesta decisió",
  reopen_scanner: "Torna a obrir el lector de codis",
  page_out_of_range: "Pàgina fora de límits",
  unreadable_file: "Fitxer incompatible o il·legible",
  only_requests: "En aquest mode només s'obren peticions",
  only_deliveries: "En aquest mode només s'obren lliuraments o ampliacions",
  repeat_phrase: "Repeteix la frase per crear el magatzem",
  confirm_wipe: "Confirma l'esborrament per continuar",
  confirm_delete: "Confirma que vols esborrar aquest expedient",
  monitor_unavailable: "No està disponible el control de bloqueig del sistema",
  directory: "No es pot preparar el directori privat",
  phrase_policy:
    "Revisa la frase i la seva confirmació ({min_chars} caràcters a {max_bytes} bytes)",
  demo_not_granted: "Autoritza primer el context fictici",
  demo_verifier: "L'assaig no ha conservat la lectura vàlida",
  format: "No es pot llegir aquest lliurament",
  version: "Format d'una altra versió",
  limit: "El fitxer supera el límit admès",
  profile: "No s'ha pogut comprovar el perfil",
  internal: "No s'ha pogut generar el lliurament. No s'ha creat res",
  signature: "No s'ha pogut comprovar el lliurament",
  unknown_receipt: "Falta el lliurament inicial d'aquest cas",
  receipt_conflict: "La referència difereix de la que conserves",
  compare_mismatch:
    "Els identificadors no coincideixen. Confirma-ho amb la font",
  request_mismatch:
    "No hi ha cap petició pendent que correspongui a aquest missatge",
  already_exposed: "Aquesta posició ja està autoritzada en aquest expedient",
  consent_required: "Confirma que tot el tram quedarà visible",
  filler:
    "Aquesta posició és de farciment: no hi ha cap missatge per compartir",
  import_input: "No s'ha pogut obrir aquest fitxer. Tria un fitxer de conversa",
  import_size:
    "El fitxer supera la mida màxima de {max_mebibytes} MiB. No se n'ha llegit cap part",
  import_encoding: "El fitxer no és text UTF-8 llegible",
  import_header: "El fitxer no té el format d'una conversa exportada",
  import_count: "El fitxer té més de {max_records} registres",
  import_range:
    "Tria un tram continu de 1 a {max_messages} missatges dins del fitxer",
  import_barrier:
    "El tram travessa un esdeveniment, un adjunt o un missatge no apte. Tria uns altres extrems",
  import_participants:
    "El tram té més de {max_participants} participants. Tria'n un de més petit",
  import_review: "La revisió ha canviat. Torna a revisar el tram",
  import_date_order:
    "Indica abans si les dates del fitxer comencen pel dia o pel mes",
  import_json: "El fitxer no és l'exportació d'un xat de Telegram",
  codes_empty: "No hi ha res per mostrar com a codis",
  codes_too_large:
    "Aquesta sortida és massa gran per mostrar-la com a codis. Desa-la com a fitxer",
  codes_frame: "Aquest codi no pertany a un intercanvi de SealedLines",
  codes_version:
    "Els codis fan servir un format d'una altra versió. Fes servir l'intercanvi per fitxer",
  codes_foreign:
    "Aquest codi pertany a un altre enviament. Cancel·la la lectura i torna a començar",
  codes_digest:
    "Els codis llegits no formen un enviament íntegre. La lectura torna a començar",
  codes_image: "No s'ha pogut llegir la imatge de la càmera",
  vault_exists: "El magatzem ja existeix. No s'ha substituït",
  vault_unopenable: "No es pot obrir el magatzem",
  vault_engine: "El xifratge local no està disponible",
  vault_mode: "El magatzem pertany a un altre mode",
  vault_busy: "El magatzem està obert en una altra sessió",
  vault_write: "No s'ha pogut desar l'operació",
  vault_wipe:
    "No s'ha pogut completar l'esborrament. El magatzem pot continuar en aquest equip. Torna-ho a provar",
  vault_wipe_residue:
    "El magatzem ja no es pot obrir, però queden fitxers sense eliminar a la carpeta de dades. Torna-ho a provar o elimina'ls a mà",
  duress_current: "La frase actual del magatzem no és correcta",
  duress_same:
    "La frase de coacció ha de ser diferent de la frase del magatzem",
  duress_write: "No s'ha pogut desar el canvi. No s'ha modificat res",
  finish_draft:
    "Hi ha una conversa o un esborrany a mitges. Acaba'l o descarta'l abans de continuar",
  destination_taken:
    "Ja existeix un fitxer amb aquest nom i no se substitueix. Desa'l amb un altre nom o en una altra carpeta. No s'ha desat res",
};

const rejections: Catalog["core"]["rejections"] = {
  unauthorized_window: "Finestra no autoritzada",
  task_failed: "No s'ha pogut completar l'operació",
  controller_poisoned: "Reinicia l'aplicació",
};

const warnings: Catalog["core"]["warnings"] = {
  continuation: "Missatge amb continuacions: revisa'n els límits",
  ambiguous_date: "Data ambigua: l'ordre de dia i mes l'has indicat tu",
  clock_backwards: "L'hora retrocedeix: es conserva l'ordre del TXT",
  delimiters: "Diversos delimitadors: confirma on comença el cos",
  invisible: "Hi ha caràcters invisibles o bidireccionals",
  similar_labels: "Hi ha etiquetes semblants: no es fusionen participants",
  edited: "Missatge editat: es conserva el text exportat, amb la seva marca",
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
