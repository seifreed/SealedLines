// Textos del núcleo en euskera. Cada clave traduce la entrada de `es/core.ts`
// que el núcleo envía en castellano; los huecos `{nombre}` se conservan.
import type { Messages } from "../messages";

const notices: Messages["core"]["notices"] = {
  locked: "Biltegia blokeatuta. Zirriborroak baztertu egin dira",
  vaultOpen: "Biltegia irekita. Pasaesaldiak ez du urruneko berreskuratzerik",
  caseRemoved:
    "Espedientea biltegi honetatik soilik ezabatu da. Partekatutako kopiek zure kontroletik kanpo jarraitzen dute",
  exportCancelled: "Bertan behera utzita. Ez da fitxategirik sortu",
  requestDenied:
    "Eskaera gailu honetan soilik ukatu da. Ez da erantzunik sortu",
  fileWritten:
    "Fitxategia sortu da. Bidali kanal pribatu baten bidez. Honek ez du jaso izana berresten",
  filePending:
    "Baliteke fitxategia gorde izana. Esportazioa errepika dezakezu irteeretatik",
  deliveryVerified:
    "Sinadura bat dator barnean doan gakoarekin. Oraindik ez duzu hartu-agiria iturriarekin erkatu",
  grantVerified: "{position} mezua bat dator hasierako hartu-agiriarekin",
  alreadyVerified: "Lehendik egiaztatuta zegoen. Espedientea ez da aldatu",
  codesShown:
    "Erakutsi kode hauek beste gailuaren kamerari. Ez da fitxategirik idatzi eta honek ez du jaso izana berresten",
  codesWithdrawn:
    "Kodeak kendu dira. Irteerak erabilgarri jarraitzen du espediente honetan; erakusteak ez du jaso izana berresten",
  scanStarted:
    "Zuzendu kamera beste gailuko kodeetara. Irudiak ez dira gordetzen",
  scanCancelled: "Irakurketa bertan behera utzi da. Kamera itxi egin da",
  scanDone: "Kodeak irakurri dira. Kamera itxi egin da",
  duressSaved:
    "Hertsapen-esaldia gorde da. Norbaitek modu hau irekitzera behartzen bazaitu, idatzi zurearen ordez",
  duressCleared: "Modu honek ez du jada hertsapen-esaldirik",
  demoStarted:
    "Fikziozko elkarrizketa memorian. Ez da gordetzen, ezta esportatzen ere",
  demoOtherReceipt:
    "Egiaztatzaileak beste hartu-agiria baztertu du. Azken baliozko irakurketari eta haren erreferentziari eusten zaie",
  demoTampered:
    "Egiaztatzaileak aldatutako kopia baztertu du. Azken baliozko irakurketari eusten zaio. Lehen sinaduraren aurreko aldaketak egiaztapen honetatik kanpo geratzen dira",
  demoGranted:
    "Zabalkuntzak hasierako hartu-agiri berari eusten dio. {position} soilik gehitzen da",
  demoDenied:
    "Iturriaren erabaki lokala: ez da erantzunik sortu. {position} mezuak pribatu jarraitzen du",
};

const failures: Messages["core"]["failures"] = {
  noMode: "Aukeratu modu bat",
  otherMode: "Eragiketa hau beste moduari dagokio",
  unlockFirst: "Desblokeatu biltegia",
  lockFirst: "Blokeatu biltegia beste bat ireki aurretik",
  noImport: "Inportatu elkarrizketa bat",
  noDemo: "Ireki fikziozko adibidea",
  noCase: "Ireki espediente bat",
  noRange: "Prestatu tarte bat",
  noCodes: "Ez dago koderik pantailan",
  reviewRange: "Berrikusi tartea",
  reviewSelection: "Berrikusi berriro hautapena",
  reviewDraft:
    "Berrikusi hartzailearen etiketa eta aukeratu gutxienez mezu bat",
  labelTaken:
    "Badago etiketa hori duen espediente bat. Erabili beste bat hartzaile honentzat",
  reviewRequest: "Berrikusi eskaera",
  reviewDelivery: "Berrikusi entrega",
  wrongPreview: "Ikuspegia ez dagokio erabaki honi",
  reopenScanner: "Ireki berriro kode-irakurgailua",
  pageOutOfRange: "Orrialdea mugetatik kanpo",
  unreadableFile: "Fitxategi bateraezina edo irakurtezina",
  onlyRequests: "Modu honetan eskaerak soilik irekitzen dira",
  onlyDeliveries:
    "Modu honetan entregak edo zabalkuntzak soilik irekitzen dira",
  repeatPhrase: "Errepikatu pasaesaldia biltegia sortzeko",
  confirmWipe: "Berretsi ezabaketa jarraitzeko",
  directory: "Ezin da direktorio pribatua prestatu",
  phrasePolicy:
    "Berrikusi pasaesaldia eta haren berrespena ({min} karakteretik {max} bytera)",
  demoNoRequest: "Eskaera falta da",
  demoNoDelivery: "Entrega falta da",
  demoPrepare: "Ezin izan da adibidea prestatu",
  demoNotGranted: "Baimendu lehenik fikziozko testuingurua",
  demoVerifier: "Saiakuntzak ez dio baliozko irakurketari eutsi",
  format: "Ezin da entrega hau irakurri",
  version: "Beste bertsio bateko formatua",
  limit: "Fitxategiak onartutako muga gainditzen du",
  profile: "Ezin izan da profila egiaztatu",
  internal: "Ezin izan da entrega sortu. Ez da ezer sortu",
  signature: "Ezin izan da entrega egiaztatu",
  unknownReceipt: "Kasu honen hasierako entrega falta da",
  receiptConflict: "Erreferentzia ez dator bat gordeta duzunarekin",
  compareMismatch: "Identifikatzaileak ez datoz bat. Berretsi iturriarekin",
  requestMismatch: "Ez dago mezu honi dagokion eskaerarik zain",
  alreadyExposed: "Posizio hori dagoeneko baimenduta dago espediente honetan",
  consentRequired: "Berretsi tarte osoa ikusgai geratuko dela",
  filler: "Posizio hori betegarria da: ez dago partekatzeko mezurik",
  importInput:
    "Ezin izan da fitxategi hori ireki. Aukeratu elkarrizketa-fitxategi bat",
  importSize:
    "Fitxategiak {size} MiB-ko gehieneko tamaina gainditzen du. Ez da zatirik irakurri",
  importEncoding: "Fitxategia ez da UTF-8 testu irakurgarria",
  importHeader: "Fitxategiak ez du esportatutako elkarrizketa baten formatua",
  importCount: "Fitxategiak {count} erregistro baino gehiago ditu",
  importRange:
    "Aukeratu fitxategiaren barruko tarte jarraitu bat, {min} eta {max} mezu artekoa",
  importBarrier:
    "Tarteak gertaera bat, eranskin bat edo mezu desegoki bat zeharkatzen du. Aukeratu beste mutur batzuk",
  importParticipants:
    "Tarteak {count} parte-hartzaile baino gehiago ditu. Aukeratu txikiago bat",
  importReview: "Berrikuspena aldatu egin da. Berrikusi berriro tartea",
  importDateOrder:
    "Adierazi lehenik fitxategiko datak egunarekin ala hilabetearekin hasten diren",
  importJson: "Fitxategia ez da Telegrameko txat baten esportazioa",
  codesEmpty: "Ez dago kode gisa erakusteko ezer",
  codesTooLarge:
    "Irteera hau handiegia da kode gisa erakusteko. Gorde fitxategi gisa",
  codesFrame: "Kode hori ez dagokio SealedLinesen truke bati",
  codesVersion:
    "Kodeek beste bertsio bateko formatua darabilte. Erabili fitxategi bidezko trukea",
  codesForeign:
    "Kode hori beste bidalketa bati dagokio. Utzi irakurketa bertan behera eta hasi berriro",
  codesDigest:
    "Irakurritako kodeek ez dute bidalketa oso bat osatzen. Irakurketa berriro hasten da",
  codesImage: "Ezin izan da kameraren irudia irakurri",
  vaultExists: "Biltegia badago lehendik. Ez da ordezkatu",
  vaultUnopenable: "Ezin da biltegia ireki",
  vaultEngine: "Zifratze lokala ez dago erabilgarri",
  vaultMode: "Biltegia beste modu batena da",
  vaultBusy: "Biltegia beste saio batean irekita dago",
  vaultWrite: "Ezin izan da eragiketa gorde",
  vaultWipe:
    "Ezin izan da ezabaketa osatu. Baliteke biltegiak gailu honetan jarraitzea. Saiatu berriro",
  vaultWipeResidue:
    "Biltegia ezin da jada ireki, baina ezabatu gabeko fitxategiak geratzen dira datuen karpetan. Saiatu berriro edo ezabatu eskuz",
  duressCurrent: "Biltegiaren uneko pasaesaldia ez da zuzena",
  duressSame:
    "Hertsapen-esaldiak biltegiaren pasaesaldia ez bezalakoa izan behar du",
  duressWrite: "Ezin izan da aldaketa gorde. Ez da ezer aldatu",
  bridgeWindow: "Baimenik gabeko leihoa",
  bridgeTask: "Ezin izan da eragiketa osatu",
  bridgeRestart: "Berrabiarazi aplikazioa",
  bridgeMonitor: "Sistemaren blokeoaren kontrola ez dago erabilgarri",
};

const warnings: Messages["core"]["warnings"] = {
  continuation: "Jarraipenak dituen mezua: berrikusi haren mugak",
  ambiguousDate:
    "Data anbiguoa: egunaren eta hilabetearen ordena zuk adierazi duzu",
  clockBackwards: "Ordua atzera doa: TXT fitxategiaren ordenari eusten zaio",
  delimiters: "Hainbat mugatzaile: berretsi gorputza non hasten den",
  invisible: "Karaktere ikusezinak edo bi norabidekoak daude",
  similarLabels: "Antzeko etiketak daude: parte-hartzaileak ez dira bateratzen",
  edited:
    "Editatutako mezua: esportatutako testuari eusten zaio, bere markarekin",
  forwarded: "Birbidalitako mezua: ezizena birbidali zuenarena da",
};

const labels: Messages["core"]["labels"] = {
  receipt: "Hartu-agiria: {short}…",
};

export const core: Messages["core"] = { notices, failures, warnings, labels };
