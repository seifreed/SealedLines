// Textos de lo que dice el núcleo, en aranés. Cada entrada es la de la clave
// que el núcleo envía; los huecos `{nombre}` son los datos de esa clave.
import type { Catalog } from "../messages";

const notices: Catalog["core"]["notices"] = {
  locked: "Magasèm blocat. Es esbòssi que s'an descartat",
  vault_open:
    "Magasèm dubèrt. Era frasa d'accès non a cap de recuperacion remòta",
  case_removed:
    "Expedient eliminat sonque d'aguest magasèm. Es còpies compartides que demoren dehòra deth tòn contraròtle",
  export_cancelled: "Anullat. Non s'a creat cap de fichèr",
  request_denied:
    "Peticion denegada sonque en aguest dispositiu. Non s'a creat cap de responsa",
  file_written:
    "Fichèr creat. Envia-lo per un canau privat. Açò non confirme cap era sua recepcion",
  file_pending:
    "Eth fichèr dilhèu s'a sauvat. Que pòs repetir era exportacion des des gessudes",
  delivery_verified:
    "Era signatura que coincidís damb era clau includida. Encara non as comparat eth recebut damb era hònt",
  grant_verified:
    "Eth messatge {position} que coincidís damb eth recebut iniciau",
  already_verified: "Ja s'auie comprovat. Non s'a modificat cap er expedient",
  codes_shown:
    "Mòstra aguesti còdis ara camèra der aute aparelh. Non s'a escrit cap de fichèr e açò non confirme cap era sua recepcion",
  codes_withdrawn:
    "Còdis retirats. Era gessuda que seguís disponibla en aguest expedient; mostrar-la non confirme cap era sua recepcion",
  scan_started:
    "Apunta era camèra entàs còdis der aute aparelh. Es imatges non se sauven cap",
  scan_cancelled: "Lectura anullada. Era camèra que s'a barrat",
  scan_done: "Còdis liejuts. Era camèra que s'a barrat",
  duress_saved:
    "Frasa de coaccion sauvada. Se quauquarrés t'obligue a daurir aguest mòde, escriu-la en lòc dera tua",
  duress_cleared: "Aguest mòde ja non a cap de frasa de coaccion",
  wipe_unfinished:
    "Que i a un esfaçament de panic sense completar: çò que demanères de destrusir que pòt seguir en aguest aparelh. Repetís er esfaçament",
  demo_started: "Convèrsa fictícia en memòria. Non se sauve ne s'expòrte",
  demo_other_receipt:
    "Eth verificador qu'a refusat er aute recebut. Que se sauve era darrèra lectura valida e era sua referéncia",
  demo_tampered:
    "Eth verificador qu'a refusat era còpia modificada. Que se sauve era darrèra lectura valida. Es cambis anteriors ara prumèra signatura que demoren dehòra d'aguesta comprovacion",
  demo_granted:
    "Era ampliacion que sauve eth madeish recebut iniciau. Sonque s'ahig eth {position}",
  demo_denied:
    "Decision locau dera hònt: non s'a creat cap de responsa. Eth messatge {position} que seguís privat",
};

const refusals: Catalog["core"]["refusals"] = {
  no_mode: "Tria un mòde",
  other_mode: "Aguesta operacion que perten ar aute mòde",
  unlock_first: "Desblòca eth magasèm",
  lock_first: "Blòca eth magasèm abans de daurir-ne un aute",
  no_import: "Impòrta ua convèrsa",
  no_demo: "Daurís er exemple fictiu",
  no_case: "Daurís un expedient",
  no_draft: "Prepara un tram",
  no_codes: "Non i a cap de còdi en pantalha",
  review_range: "Revisa eth tram",
  review_selection: "Torna a revisar era seleccion",
  review_draft:
    "Revisa era etiqueta deth destinatari e tria aumens un messatge",
  label_taken:
    "Ja i a un expedient damb aguesta etiqueta. Emplega'n ua auta entad aguest destinatari",
  review_request: "Revisa era peticion",
  review_delivery: "Revisa eth liurament",
  wrong_preview: "Era vista non correspon cap ad aguesta decision",
  reopen_scanner: "Torna a daurir eth lector de còdis",
  page_out_of_range: "Pagina dehòra de limits",
  unreadable_file: "Fichèr incompatible o illegible",
  only_requests: "En aguest mòde sonque se daurissen peticions",
  only_deliveries:
    "En aguest mòde sonque se daurissen liuraments o ampliacions",
  repeat_phrase: "Repetís era frasa d'accès entà crear eth magasèm",
  confirm_wipe: "Confirma er esfaçament entà contunhar",
  confirm_delete: "Confirma que vòs esfaçar aguest expedient",
  monitor_unavailable:
    "Non ei cap disponible eth contraròtle de blocatge deth sistèma",
  directory: "Non se pòt cap preparar eth repertòri privat",
  phrase_policy:
    "Revisa era frasa d'accès e era sua confirmacion ({min_chars} caractèrs a {max_bytes} bytes)",
  demo_not_granted: "Autoriza prumèr eth contèxte fictiu",
  demo_verifier: "Er assag non a cap sauvat era lectura valida",
  format: "Non se pòt cap liéger aguest liurament",
  version: "Format d'ua auta version",
  limit: "Eth fichèr que depasse eth limit admetut",
  profile: "Non s'a pogut comprovar eth perfil",
  internal: "Non s'a pogut generar eth liurament. Non s'a creat arren",
  signature: "Non s'a pogut comprovar eth liurament",
  unknown_receipt: "Que manque eth liurament iniciau d'aguest cas",
  receipt_conflict: "Era referéncia qu'ei diferenta dera que sauves",
  compare_mismatch:
    "Es identificadors non coincidissen cap. Confirma-ac damb era hònt",
  request_mismatch:
    "Non i a cap de peticion pendenta que corresponge ad aguest messatge",
  already_exposed: "Aguesta posicion ja ei autorizada en aguest expedient",
  consent_required: "Confirma que tot eth tram demorarà visible",
  filler:
    "Aguesta posicion qu'ei de plenatge: non i a cap de messatge entà compartir",
  import_input:
    "Non s'a pogut daurir aguest fichèr. Tria un fichèr de convèrsa",
  import_size:
    "Eth fichèr que depasse era mida maxima de {max_mebibytes} MiB. Non se n'a liejut cap de part",
  import_encoding: "Eth fichèr non ei cap tèxte UTF-8 legible",
  import_header: "Eth fichèr non a cap eth format d'ua convèrsa exportada",
  import_count: "Eth fichèr qu'a mès de {max_records} registres",
  import_range:
    "Tria un tram contunh de 1 a {max_messages} messatges laguens deth fichèr",
  import_barrier:
    "Eth tram que crotze un eveniment, un adjunt o un messatge non apte. Tria uns auti extrèms",
  import_participants:
    "Eth tram qu'a mès de {max_participants} participants. Tria-ne un de mès petit",
  import_review: "Era revision qu'a cambiat. Torna a revisar eth tram",
  import_date_order:
    "Indica abans s'es dates deth fichèr comencen peth dia o peth mes",
  import_json: "Eth fichèr non ei cap era exportacion d'un chat de Telegram",
  codes_empty: "Non i a arren entà mostrar coma còdis",
  codes_too_large:
    "Aguesta gessuda qu'ei massa grana entà mostrar-la coma còdis. Sauva-la coma fichèr",
  codes_frame: "Aguest còdi non perten cap a un escambi de SealedLines",
  codes_version:
    "Es còdis que tien un format d'ua auta version. Tie er escambi per fichèr",
  codes_foreign:
    "Aguest còdi que perten a un aute enviament. Anulla era lectura e torna a començar",
  codes_digest:
    "Es còdis liejuts non formen cap un enviament intègre. Era lectura que torne a començar",
  codes_image: "Non s'a pogut liéger era imatge dera camèra",
  vault_exists: "Eth magasèm ja existís. Non s'a cap substituït",
  vault_unopenable: "Non se pòt cap daurir eth magasèm",
  vault_engine: "Eth chifratge locau non ei cap disponible",
  vault_mode: "Eth magasèm que perten a un aute mòde",
  vault_busy: "Eth magasèm qu'ei dubèrt en ua auta session",
  vault_write: "Non s'a pogut sauvar era operacion",
  vault_wipe:
    "Non s'a pogut completar er esfaçament. Eth magasèm que pòt seguir en aguest aparelh. Torna a sajar-ac",
  vault_wipe_residue:
    "Eth magasèm ja non se pòt cap daurir, mès que demoren fichèrs sense eliminar en dossièr de donades. Torna a sajar-ac o elimina-les a man",
  duress_current: "Era frasa d'accès actuau deth magasèm non ei cap corrècta",
  duress_same:
    "Era frasa de coaccion que li cau èster diferenta dera frasa d'accès deth magasèm",
  duress_write: "Non s'a pogut sauvar eth cambi. Non s'a modificat arren",
  finish_draft:
    "I a ua convèrsa o un borrador a mieges. Acaba-lo o descarta-lo abans de contunhar",
  destination_taken:
    "Ja i a un fichèr damb aguest nòm e non se substituís. Sauva-lo damb un aute nòm o en ua auta carpeta. Non s'a sauvat arren",
};

const rejections: Catalog["core"]["rejections"] = {
  unauthorized_window: "Hièstra non autorizada",
  task_failed: "Non s'a pogut completar era operacion",
  controller_poisoned: "Reinicia era aplicacion",
};

const warnings: Catalog["core"]["warnings"] = {
  continuation: "Messatge damb continuacions: revisa es sòns limits",
  ambiguous_date: "Data ambigua: er orde de dia e mes que l'as indicat tu",
  clock_backwards: "Era ora que recule: que se sauve er orde deth TXT",
  delimiters: "Diuèrsi delimitadors: confirma a on comence eth còs",
  invisible: "Que i a caractèrs invisibles o bidireccionaus",
  similar_labels:
    "Que i a etiquetes semblantes: non se fusionen cap es participants",
  edited:
    "Messatge editat: que se sauve eth tèxte exportat, damb era sua mèrca",
  forwarded: "Messatge reenviat: er alias qu'ei de qui lo reenvièc",
};

const labels: Catalog["core"]["labels"] = {
  receipt: "Recebut {short_id}…",
};

export const core: Catalog["core"] = {
  notices,
  refusals,
  rejections,
  warnings,
  labels,
};
