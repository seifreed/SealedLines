// Textos del núcleo en aranés. Cada clave traduce la entrada de `es/core.ts`
// que el núcleo envía en castellano; los huecos `{nombre}` se conservan.
import type { Messages } from "../messages";

const notices: Messages["core"]["notices"] = {
  locked: "Magasèm blocat. Es esbòssi que s'an descartat",
  vaultOpen:
    "Magasèm dubèrt. Era frasa d'accès non a cap de recuperacion remòta",
  caseRemoved:
    "Expedient eliminat sonque d'aguest magasèm. Es còpies compartides que demoren dehòra deth tòn contraròtle",
  exportCancelled: "Anullat. Non s'a creat cap de fichèr",
  requestDenied:
    "Peticion denegada sonque en aguest dispositiu. Non s'a creat cap de responsa",
  fileWritten:
    "Fichèr creat. Envia-lo per un canau privat. Açò non confirme cap era sua recepcion",
  filePending:
    "Eth fichèr dilhèu s'a sauvat. Que pòs repetir era exportacion des des gessudes",
  deliveryVerified:
    "Era signatura que coincidís damb era clau includida. Encara non as comparat eth recebut damb era hònt",
  grantVerified:
    "Eth messatge {position} que coincidís damb eth recebut iniciau",
  alreadyVerified: "Ja s'auie comprovat. Non s'a modificat cap er expedient",
  codesShown:
    "Mòstra aguesti còdis ara camèra der aute aparelh. Non s'a escrit cap de fichèr e açò non confirme cap era sua recepcion",
  codesWithdrawn:
    "Còdis retirats. Era gessuda que seguís disponibla en aguest expedient; mostrar-la non confirme cap era sua recepcion",
  scanStarted:
    "Apunta era camèra entàs còdis der aute aparelh. Es imatges non se sauven cap",
  scanCancelled: "Lectura anullada. Era camèra que s'a barrat",
  scanDone: "Còdis liejuts. Era camèra que s'a barrat",
  duressSaved:
    "Frasa de coaccion sauvada. Se quauquarrés t'obligue a daurir aguest mòde, escriu-la en lòc dera tua",
  duressCleared: "Aguest mòde ja non a cap de frasa de coaccion",
  demoStarted: "Convèrsa fictícia en memòria. Non se sauve ne s'expòrte",
  demoOtherReceipt:
    "Eth verificador qu'a refusat er aute recebut. Que se sauve era darrèra lectura valida e era sua referéncia",
  demoTampered:
    "Eth verificador qu'a refusat era còpia modificada. Que se sauve era darrèra lectura valida. Es cambis anteriors ara prumèra signatura que demoren dehòra d'aguesta comprovacion",
  demoGranted:
    "Era ampliacion que sauve eth madeish recebut iniciau. Sonque s'ahig eth {position}",
  demoDenied:
    "Decision locau dera hònt: non s'a creat cap de responsa. Eth messatge {position} que seguís privat",
};

const failures: Messages["core"]["failures"] = {
  noMode: "Tria un mòde",
  otherMode: "Aguesta operacion que perten ar aute mòde",
  unlockFirst: "Desblòca eth magasèm",
  lockFirst: "Blòca eth magasèm abans de daurir-ne un aute",
  noImport: "Impòrta ua convèrsa",
  noDemo: "Daurís er exemple fictiu",
  noCase: "Daurís un expedient",
  noRange: "Prepara un tram",
  noCodes: "Non i a cap de còdi en pantalha",
  reviewRange: "Revisa eth tram",
  reviewSelection: "Torna a revisar era seleccion",
  reviewDraft: "Revisa era etiqueta deth destinatari e tria aumens un messatge",
  labelTaken:
    "Ja i a un expedient damb aguesta etiqueta. Emplega'n ua auta entad aguest destinatari",
  reviewRequest: "Revisa era peticion",
  reviewDelivery: "Revisa eth liurament",
  wrongPreview: "Era vista non correspon cap ad aguesta decision",
  reopenScanner: "Torna a daurir eth lector de còdis",
  pageOutOfRange: "Pagina dehòra de limits",
  unreadableFile: "Fichèr incompatible o illegible",
  onlyRequests: "En aguest mòde sonque se daurissen peticions",
  onlyDeliveries: "En aguest mòde sonque se daurissen liuraments o ampliacions",
  repeatPhrase: "Repetís era frasa d'accès entà crear eth magasèm",
  confirmWipe: "Confirma er esfaçament entà contunhar",
  directory: "Non se pòt cap preparar eth repertòri privat",
  phrasePolicy:
    "Revisa era frasa d'accès e era sua confirmacion ({min} caractèrs a {max} bytes)",
  demoNoRequest: "Peticion absenta",
  demoNoDelivery: "Liurament absent",
  demoPrepare: "Er exemple non s'a pogut preparar",
  demoNotGranted: "Autoriza prumèr eth contèxte fictiu",
  demoVerifier: "Er assag non a cap sauvat era lectura valida",
  format: "Non se pòt cap liéger aguest liurament",
  version: "Format d'ua auta version",
  limit: "Eth fichèr que depasse eth limit admetut",
  profile: "Non s'a pogut comprovar eth perfil",
  internal: "Non s'a pogut generar eth liurament. Non s'a creat arren",
  signature: "Non s'a pogut comprovar eth liurament",
  unknownReceipt: "Que manque eth liurament iniciau d'aguest cas",
  receiptConflict: "Era referéncia qu'ei diferenta dera que sauves",
  compareMismatch:
    "Es identificadors non coincidissen cap. Confirma-ac damb era hònt",
  requestMismatch:
    "Non i a cap de peticion pendenta que corresponge ad aguest messatge",
  alreadyExposed: "Aguesta posicion ja ei autorizada en aguest expedient",
  consentRequired: "Confirma que tot eth tram demorarà visible",
  filler:
    "Aguesta posicion qu'ei de plenatge: non i a cap de messatge entà compartir",
  importInput: "Non s'a pogut daurir aguest fichèr. Tria un fichèr de convèrsa",
  importSize:
    "Eth fichèr que depasse era mida maxima de {size} MiB. Non se n'a liejut cap de part",
  importEncoding: "Eth fichèr non ei cap tèxte UTF-8 legible",
  importHeader: "Eth fichèr non a cap eth format d'ua convèrsa exportada",
  importCount: "Eth fichèr qu'a mès de {count} registres",
  importRange:
    "Tria un tram contunh de {min} a {max} messatges laguens deth fichèr",
  importBarrier:
    "Eth tram que crotze un eveniment, un adjunt o un messatge non apte. Tria uns auti extrèms",
  importParticipants:
    "Eth tram qu'a mès de {count} participants. Tria-ne un de mès petit",
  importReview: "Era revision qu'a cambiat. Torna a revisar eth tram",
  importDateOrder:
    "Indica abans s'es dates deth fichèr comencen peth dia o peth mes",
  importJson: "Eth fichèr non ei cap era exportacion d'un chat de Telegram",
  codesEmpty: "Non i a arren entà mostrar coma còdis",
  codesTooLarge:
    "Aguesta gessuda qu'ei massa grana entà mostrar-la coma còdis. Sauva-la coma fichèr",
  codesFrame: "Aguest còdi non perten cap a un escambi de SealedLines",
  codesVersion:
    "Es còdis que tien un format d'ua auta version. Tie er escambi per fichèr",
  codesForeign:
    "Aguest còdi que perten a un aute enviament. Anulla era lectura e torna a començar",
  codesDigest:
    "Es còdis liejuts non formen cap un enviament intègre. Era lectura que torne a començar",
  codesImage: "Non s'a pogut liéger era imatge dera camèra",
  vaultExists: "Eth magasèm ja existís. Non s'a cap substituït",
  vaultUnopenable: "Non se pòt cap daurir eth magasèm",
  vaultEngine: "Eth chifratge locau non ei cap disponible",
  vaultMode: "Eth magasèm que perten a un aute mòde",
  vaultBusy: "Eth magasèm qu'ei dubèrt en ua auta session",
  vaultWrite: "Non s'a pogut sauvar era operacion",
  vaultWipe:
    "Non s'a pogut completar er esfaçament. Eth magasèm que pòt seguir en aguest aparelh. Torna a sajar-ac",
  vaultWipeResidue:
    "Eth magasèm ja non se pòt cap daurir, mès que demoren fichèrs sense eliminar en dossièr de donades. Torna a sajar-ac o elimina-les a man",
  duressCurrent: "Era frasa d'accès actuau deth magasèm non ei cap corrècta",
  duressSame:
    "Era frasa de coaccion que li cau èster diferenta dera frasa d'accès deth magasèm",
  duressWrite: "Non s'a pogut sauvar eth cambi. Non s'a modificat arren",
  bridgeWindow: "Hièstra non autorizada",
  bridgeTask: "Non s'a pogut completar era operacion",
  bridgeRestart: "Reinicia era aplicacion",
  bridgeMonitor:
    "Non ei cap disponible eth contraròtle de blocatge deth sistèma",
};

const warnings: Messages["core"]["warnings"] = {
  continuation: "Messatge damb continuacions: revisa es sòns limits",
  ambiguousDate: "Data ambigua: er orde de dia e mes que l'as indicat tu",
  clockBackwards: "Era ora que recule: que se sauve er orde deth TXT",
  delimiters: "Diuèrsi delimitadors: confirma a on comence eth còs",
  invisible: "Que i a caractèrs invisibles o bidireccionaus",
  similarLabels:
    "Que i a etiquetes semblantes: non se fusionen cap es participants",
  edited:
    "Messatge editat: que se sauve eth tèxte exportat, damb era sua mèrca",
  forwarded: "Messatge reenviat: er alias qu'ei de qui lo reenvièc",
};

const labels: Messages["core"]["labels"] = {
  receipt: "Recebut {short}…",
};

export const core: Messages["core"] = { notices, failures, warnings, labels };
