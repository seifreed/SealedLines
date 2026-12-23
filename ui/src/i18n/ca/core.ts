// Textos del núcleo en catalán. Cada clave traduce la entrada de `es/core.ts`
// que el núcleo envía en castellano; los huecos `{nombre}` se conservan.
import type { Messages } from "../messages";

const notices: Messages["core"]["notices"] = {
  locked: "Magatzem bloquejat. Els esborranys s'han descartat",
  vaultOpen: "Magatzem obert. La frase no té recuperació remota",
  caseRemoved:
    "Expedient eliminat només d'aquest magatzem. Les còpies compartides continuen fora del teu control",
  exportCancelled: "Cancel·lat. No s'ha creat cap fitxer",
  requestDenied:
    "Petició denegada només en aquest dispositiu. No s'ha creat cap resposta",
  fileWritten:
    "Fitxer creat. Envia'l per un canal privat. Això no en confirma la recepció",
  filePending:
    "Pot ser que el fitxer s'hagi desat. Pots repetir l'exportació des de les sortides",
  deliveryVerified:
    "La signatura coincideix amb la clau inclosa. Encara no has acarat el rebut amb la font",
  grantVerified: "El missatge {position} coincideix amb el rebut inicial",
  alreadyVerified: "Ja s'havia comprovat. L'expedient no s'ha modificat",
  codesShown:
    "Mostra aquests codis a la càmera de l'altre equip. No s'ha escrit cap fitxer i això no en confirma la recepció",
  codesWithdrawn:
    "Codis retirats. La sortida continua disponible en aquest expedient; mostrar-la no en confirma la recepció",
  scanStarted:
    "Apunta la càmera als codis de l'altre equip. Les imatges no es desen",
  scanCancelled: "Lectura cancel·lada. La càmera s'ha tancat",
  scanDone: "Codis llegits. La càmera s'ha tancat",
  duressSaved:
    "Frase de coacció desada. Si algú t'obliga a obrir aquest mode, escriu-la en lloc de la teva",
  duressCleared: "Aquest mode ja no té frase de coacció",
  demoStarted: "Conversa fictícia en memòria. No es desa ni s'exporta",
  demoOtherReceipt:
    "El verificador ha rebutjat l'altre rebut. Es conserva l'última lectura vàlida i la seva referència",
  demoTampered:
    "El verificador ha rebutjat la còpia modificada. Es conserva l'última lectura vàlida. Els canvis anteriors a la primera signatura queden fora d'aquesta comprovació",
  demoGranted:
    "L'ampliació conserva el mateix rebut inicial. Només s'hi afegeix el {position}",
  demoDenied:
    "Decisió local de la font: no s'ha creat cap resposta. El missatge {position} continua privat",
};

const failures: Messages["core"]["failures"] = {
  noMode: "Tria un mode",
  otherMode: "Aquesta operació pertany a l'altre mode",
  unlockFirst: "Desbloqueja el magatzem",
  lockFirst: "Bloqueja el magatzem abans d'obrir-ne un altre",
  noImport: "Importa una conversa",
  noDemo: "Obre l'exemple fictici",
  noCase: "Obre un expedient",
  noRange: "Prepara un tram",
  noCodes: "No hi ha codis en pantalla",
  reviewRange: "Revisa el tram",
  reviewSelection: "Torna a revisar la selecció",
  reviewDraft: "Revisa l'etiqueta del destinatari i tria almenys un missatge",
  labelTaken:
    "Ja hi ha un expedient amb aquesta etiqueta. Fes-ne servir una altra per a aquest destinatari",
  reviewRequest: "Revisa la petició",
  reviewDelivery: "Revisa el lliurament",
  wrongPreview: "La vista no correspon a aquesta decisió",
  reopenScanner: "Torna a obrir el lector de codis",
  pageOutOfRange: "Pàgina fora de límits",
  unreadableFile: "Fitxer incompatible o il·legible",
  onlyRequests: "En aquest mode només s'obren peticions",
  onlyDeliveries: "En aquest mode només s'obren lliuraments o ampliacions",
  repeatPhrase: "Repeteix la frase per crear el magatzem",
  confirmWipe: "Confirma l'esborrament per continuar",
  directory: "No es pot preparar el directori privat",
  phrasePolicy:
    "Revisa la frase i la seva confirmació ({min} caràcters a {max} bytes)",
  demoNoRequest: "Falta la petició",
  demoNoDelivery: "Falta el lliurament",
  demoPrepare: "L'exemple no s'ha pogut preparar",
  demoNotGranted: "Autoritza primer el context fictici",
  demoVerifier: "L'assaig no ha conservat la lectura vàlida",
  format: "No es pot llegir aquest lliurament",
  version: "Format d'una altra versió",
  limit: "El fitxer supera el límit admès",
  profile: "No s'ha pogut comprovar el perfil",
  internal: "No s'ha pogut generar el lliurament. No s'ha creat res",
  signature: "No s'ha pogut comprovar el lliurament",
  unknownReceipt: "Falta el lliurament inicial d'aquest cas",
  receiptConflict: "La referència difereix de la que conserves",
  compareMismatch:
    "Els identificadors no coincideixen. Confirma-ho amb la font",
  requestMismatch:
    "No hi ha cap petició pendent que correspongui a aquest missatge",
  alreadyExposed: "Aquesta posició ja està autoritzada en aquest expedient",
  consentRequired: "Confirma que tot el tram quedarà visible",
  filler:
    "Aquesta posició és de farciment: no hi ha cap missatge per compartir",
  importInput: "No s'ha pogut obrir aquest fitxer. Tria un fitxer de conversa",
  importSize:
    "El fitxer supera la mida màxima de {size} MiB. No se n'ha llegit cap part",
  importEncoding: "El fitxer no és text UTF-8 llegible",
  importHeader: "El fitxer no té el format d'una conversa exportada",
  importCount: "El fitxer té més de {count} registres",
  importRange:
    "Tria un tram continu de {min} a {max} missatges dins del fitxer",
  importBarrier:
    "El tram travessa un esdeveniment, un adjunt o un missatge no apte. Tria uns altres extrems",
  importParticipants:
    "El tram té més de {count} participants. Tria'n un de més petit",
  importReview: "La revisió ha canviat. Torna a revisar el tram",
  importDateOrder:
    "Indica abans si les dates del fitxer comencen pel dia o pel mes",
  importJson: "El fitxer no és l'exportació d'un xat de Telegram",
  codesEmpty: "No hi ha res per mostrar com a codis",
  codesTooLarge:
    "Aquesta sortida és massa gran per mostrar-la com a codis. Desa-la com a fitxer",
  codesFrame: "Aquest codi no pertany a un intercanvi de SealedLines",
  codesVersion:
    "Els codis fan servir un format d'una altra versió. Fes servir l'intercanvi per fitxer",
  codesForeign:
    "Aquest codi pertany a un altre enviament. Cancel·la la lectura i torna a començar",
  codesDigest:
    "Els codis llegits no formen un enviament íntegre. La lectura torna a començar",
  codesImage: "No s'ha pogut llegir la imatge de la càmera",
  vaultExists: "El magatzem ja existeix. No s'ha substituït",
  vaultUnopenable: "No es pot obrir el magatzem",
  vaultEngine: "El xifratge local no està disponible",
  vaultMode: "El magatzem pertany a un altre mode",
  vaultBusy: "El magatzem està obert en una altra sessió",
  vaultWrite: "No s'ha pogut desar l'operació",
  vaultWipe:
    "No s'ha pogut completar l'esborrament. El magatzem pot continuar en aquest equip. Torna-ho a provar",
  vaultWipeResidue:
    "El magatzem ja no es pot obrir, però queden fitxers sense eliminar a la carpeta de dades. Torna-ho a provar o elimina'ls a mà",
  duressCurrent: "La frase actual del magatzem no és correcta",
  duressSame: "La frase de coacció ha de ser diferent de la frase del magatzem",
  duressWrite: "No s'ha pogut desar el canvi. No s'ha modificat res",
  bridgeWindow: "Finestra no autoritzada",
  bridgeTask: "No s'ha pogut completar l'operació",
  bridgeRestart: "Reinicia l'aplicació",
  bridgeMonitor: "No està disponible el control de bloqueig del sistema",
};

const warnings: Messages["core"]["warnings"] = {
  continuation: "Missatge amb continuacions: revisa'n els límits",
  ambiguousDate: "Data ambigua: l'ordre de dia i mes l'has indicat tu",
  clockBackwards: "L'hora retrocedeix: es conserva l'ordre del TXT",
  delimiters: "Diversos delimitadors: confirma on comença el cos",
  invisible: "Hi ha caràcters invisibles o bidireccionals",
  similarLabels: "Hi ha etiquetes semblants: no es fusionen participants",
  edited: "Missatge editat: es conserva el text exportat, amb la seva marca",
  forwarded: "Missatge reenviat: l'àlies és de qui el va reenviar",
};

const labels: Messages["core"]["labels"] = {
  receipt: "Rebut {short}…",
};

export const core: Messages["core"] = { notices, failures, warnings, labels };
