// Textos del núcleo en gallego. Cada clave traduce la entrada de `es/core.ts`
// que el núcleo envía en castellano; los huecos `{nombre}` se conservan.
import type { Messages } from "../messages";

const notices: Messages["core"]["notices"] = {
  locked: "Almacén bloqueado. Descartáronse os borradores",
  vaultOpen: "Almacén aberto. A frase non ten recuperación remota",
  caseRemoved:
    "Expediente eliminado só deste almacén. As copias compartidas permanecen fóra do teu control",
  exportCancelled: "Cancelado. Non se creou ningún ficheiro",
  requestDenied:
    "Petición denegada só neste dispositivo. Non se creou ningunha resposta",
  fileWritten:
    "Ficheiro creado. Envíao por unha canle privada. Isto non confirma a súa recepción",
  filePending:
    "O ficheiro podería terse gardado. Podes repetir a exportación desde as saídas",
  deliveryVerified:
    "A sinatura coincide coa clave incluída. Aínda non cotexaches o recibo coa fonte",
  grantVerified: "A mensaxe {position} coincide co recibo inicial",
  alreadyVerified: "Xa se comprobara. Non se modificou o expediente",
  codesShown:
    "Amosa estes códigos á cámara do outro equipo. Non se escribiu ningún ficheiro e isto non confirma a súa recepción",
  codesWithdrawn:
    "Códigos retirados. A saída segue dispoñible neste expediente; amosala non confirma a súa recepción",
  scanStarted:
    "Apunta a cámara aos códigos do outro equipo. As imaxes non se gardan",
  scanCancelled: "Lectura cancelada. Pechouse a cámara",
  scanDone: "Códigos lidos. Pechouse a cámara",
  duressSaved:
    "Frase de coacción gardada. Se alguén te obriga a abrir este modo, escríbea en lugar da túa",
  duressCleared: "Este modo xa non ten frase de coacción",
  demoStarted: "Conversa ficticia en memoria. Non se garda nin se exporta",
  demoOtherReceipt:
    "O verificador rexeitou o outro recibo. Consérvase a última lectura válida e a súa referencia",
  demoTampered:
    "O verificador rexeitou a copia modificada. Consérvase a última lectura válida. Os cambios anteriores á primeira sinatura quedan fóra desta comprobación",
  demoGranted:
    "A ampliación conserva o mesmo recibo inicial. Só se engade a {position}",
  demoDenied:
    "Decisión local da fonte: non se creou ningunha resposta. A mensaxe {position} segue privada",
};

const failures: Messages["core"]["failures"] = {
  noMode: "Elixe un modo",
  otherMode: "Esta operación pertence ao outro modo",
  unlockFirst: "Desbloquea o almacén",
  lockFirst: "Bloquea o almacén antes de abrir outro",
  noImport: "Importa unha conversa",
  noDemo: "Abre o exemplo ficticio",
  noCase: "Abre un expediente",
  noRange: "Prepara un tramo",
  noCodes: "Non hai códigos na pantalla",
  reviewRange: "Revisa o tramo",
  reviewSelection: "Volve revisar a selección",
  reviewDraft:
    "Revisa a etiqueta do destinatario e elixe polo menos unha mensaxe",
  labelTaken:
    "Xa hai un expediente con esa etiqueta. Usa outra para este destinatario",
  reviewRequest: "Revisa a petición",
  reviewDelivery: "Revisa a entrega",
  wrongPreview: "A vista non corresponde a esta decisión",
  reopenScanner: "Abre de novo o lector de códigos",
  pageOutOfRange: "Páxina fóra dos límites",
  unreadableFile: "Ficheiro incompatible ou ilexible",
  onlyRequests: "Neste modo só se abren peticións",
  onlyDeliveries: "Neste modo só se abren entregas ou ampliacións",
  repeatPhrase: "Repite a frase para crear o almacén",
  confirmWipe: "Confirma o borrado para continuar",
  directory: "Non se pode preparar o directorio privado",
  phrasePolicy:
    "Revisa a frase e a súa confirmación ({min} caracteres a {max} bytes)",
  demoNoRequest: "Falta a petición",
  demoNoDelivery: "Falta a entrega",
  demoPrepare: "O exemplo non se puido preparar",
  demoNotGranted: "Autoriza primeiro o contexto ficticio",
  demoVerifier: "O ensaio non conservou a lectura válida",
  format: "Non se pode ler esta entrega",
  version: "Formato doutra versión",
  limit: "O ficheiro supera o límite admitido",
  profile: "Non se puido comprobar o perfil",
  internal: "Non se puido xerar a entrega. Non se creou nada",
  signature: "Non se puido comprobar a entrega",
  unknownReceipt: "Falta a entrega inicial deste caso",
  receiptConflict: "A referencia difire da que conservas",
  compareMismatch: "Os identificadores non coinciden. Confírmao coa fonte",
  requestMismatch:
    "Non hai ningunha petición pendente que corresponda a esta mensaxe",
  alreadyExposed: "Esa posición xa está autorizada neste expediente",
  consentRequired: "Confirma que todo o tramo quedará visible",
  filler: "Esa posición é de recheo: non hai ningunha mensaxe que compartir",
  importInput: "Non se puido abrir ese ficheiro. Elixe un ficheiro de conversa",
  importSize:
    "O ficheiro supera o tamaño máximo de {size} MiB. Non se leu ningunha parte",
  importEncoding: "O ficheiro non é texto UTF-8 lexible",
  importHeader: "O ficheiro non ten o formato dunha conversa exportada",
  importCount: "O ficheiro ten máis de {count} rexistros",
  importRange:
    "Elixe un tramo continuo de {min} a {max} mensaxes dentro do ficheiro",
  importBarrier:
    "O tramo cruza un evento, un anexo ou unha mensaxe non apta. Elixe outros extremos",
  importParticipants:
    "O tramo ten máis de {count} participantes. Elixe un menor",
  importReview: "A revisión cambiou. Volve revisar o tramo",
  importDateOrder:
    "Indica antes se as datas do ficheiro comezan polo día ou polo mes",
  importJson: "O ficheiro non é a exportación dun chat de Telegram",
  codesEmpty: "Non hai nada que amosar como códigos",
  codesTooLarge:
    "Esta saída é demasiado grande para amosala como códigos. Gárdaa como ficheiro",
  codesFrame: "Ese código non pertence a un intercambio de SealedLines",
  codesVersion:
    "Os códigos usan un formato doutra versión. Usa o intercambio por ficheiro",
  codesForeign:
    "Ese código pertence a outro envío. Cancela a lectura e volve comezar",
  codesDigest:
    "Os códigos lidos non forman un envío íntegro. A lectura comeza de novo",
  codesImage: "Non se puido ler a imaxe da cámara",
  vaultExists: "O almacén xa existe. Non se substituíu",
  vaultUnopenable: "Non se pode abrir o almacén",
  vaultEngine: "O cifrado local non está dispoñible",
  vaultMode: "O almacén pertence a outro modo",
  vaultBusy: "O almacén está aberto noutra sesión",
  vaultWrite: "Non se puido gardar a operación",
  vaultWipe:
    "Non se puido completar o borrado. O almacén pode seguir neste equipo. Téntao de novo",
  vaultWipeResidue:
    "O almacén xa non se pode abrir, pero quedan ficheiros sen eliminar no cartafol de datos. Téntao de novo ou elimínaos á man",
  duressCurrent: "A frase actual do almacén non é correcta",
  duressSame: "A frase de coacción debe ser distinta da frase do almacén",
  duressWrite: "Non se puido gardar o cambio. Non se modificou nada",
  bridgeWindow: "Xanela non autorizada",
  bridgeTask: "Non se puido completar a operación",
  bridgeRestart: "Reinicia a aplicación",
  bridgeMonitor: "Non está dispoñible o control de bloqueo do sistema",
};

const warnings: Messages["core"]["warnings"] = {
  continuation: "Mensaxe con continuacións: revisa os seus límites",
  ambiguousDate: "Data ambigua: a orde de día e mes indicáchela ti",
  clockBackwards: "A hora retrocede: consérvase a orde do TXT",
  delimiters: "Varios delimitadores: confirma onde comeza o corpo",
  invisible: "Hai caracteres invisibles ou bidireccionais",
  similarLabels: "Hai etiquetas parecidas: non se fusionan participantes",
  edited: "Mensaxe editada: consérvase o texto exportado, coa súa marca",
  forwarded: "Mensaxe reenviada: o alias é de quen a reenviou",
};

const labels: Messages["core"]["labels"] = {
  receipt: "Recibo {short}…",
};

export const core: Messages["core"] = { notices, failures, warnings, labels };
