// Aranés. Mismas claves que el castellano (`es.mjs`) y la terminología de `ui/src/i18n/oc-aranes/`.

/** @import { Texts } from "./es.mjs" */

/** @type {Texts} */
const ocAranes = {
  language: "Lengua",
  noscript:
    "Aguesta pagina qu'a de besonh JavaScript entà comprovar eth recebut. Non utilize cap eth hilat.",
  cannotRun:
    "Aguest navigador non pòt cap executar eth verificador. Daurís aguest fichèr damb ua version recenta de Firefox, Chrome, Edge o Safari, o compròva eth recebut damb eth verificador de linha de comandes.",
  title: "Comprovar un recebut de SealedLines",
  lead: "Compròva ací eth fichèr que t'an enviat. Non cau cap installar arren.",
  offline:
    "Aguesta pagina que foncione sense connexion: eth fichèr non ges cap deth tòn equipament e non s'envie enlòc.",
  unsupported:
    "Aguest navigador non pòt cap comprovar recebuts. Daurís aguest fichèr damb ua version recenta de Firefox, Chrome, Edge o Safari.",
  step1: "Tria eth fichèr",
  step2: "Compròva",
  step3: "Lieg eth resultat",
  initialLabel: "Fichèr qu'as recebut (.slines)",
  dropHint: "Tanben lo pòs arrossegar e deishar anar ací.",
  chosen: "Fichèr triat: {name}",
  chosenAmongSeveral:
    "Fichèr triat: {name}. As deishat anar diuèrsi fichèrs: sonque s'a cuelhut aguest e es auti non s'an liejut.",
  moreSummary: "Qu'è tanben ua ampliacion o ua referéncia entà comparar",
  moreHelp:
    "Se dempús demanères mès contèxte, ahig era peticion qu'envières e era ampliacion que recebères. Que cau es dues.",
  requestLabel: "Peticion qu'envières (.slines)",
  grantLabel: "Ampliacion que recebères (.slines)",
  expectedLabel: "Referéncia deth recebut que te dèren per un aute mejan",
  expectedHelp:
    "Se qui t'envièc eth fichèr te dictèc o te mostrèc era referéncia en persona o per un aute canau, escriu-la entà comparar-la.",
  check: "Comprovar",
  checking: "Que s'ei comprovant…",
  reset: "Tornar a començar",
  noResult: "Encara non as comprovat cap de fichèr.",
  validTitle: "Valid",
  validText:
    "Es signatures que son corrèctes e çò que se mòstre que coincidís exactament damb çò que se signèc.",
  invalidTitle: "Non valid",
  invalidText:
    "Eth fichèr non supère cap era comprovacion. Non te hides cap deth sòn contengut.",
  failedTitle: "Non s'a pogut comprovar",
  failedText:
    "Era comprovacion non a cap acabat. Non ei cap un resultat sus eth recebut.",
  noContent: "Non se mòstre cap de contengut.",
  errorCode: "Còdi: {code}",
  errorFile: "Fichèr: {file}",
  /** Por orden: archivo inicial, petición y ampliación. */
  files: ["eth fichèr qu'as recebut", "era peticion", "era ampliacion"],
  detailsTitle: "Donades deth recebut",
  format: "Format",
  receiptId: "Referéncia deth recebut",
  comparison: "Comparason dera referéncia",
  comparisonPending:
    "Pendent: non as indicat cap de referéncia damb era que comparar-la.",
  comparisonMatch: "Que coincidís damb era referéncia qu'as escrit.",
  signerTitle: "Qui signe",
  signerText:
    "Eth fichèr que pòrte era sua pròpria clau publica: era signatura que demòstre que tot proven de qui creèc aguest recebut, non qui ei aguesta persona. Entà saber-lo, compare era referéncia deth recebut damb era que te dongue aguesta persona per un aute mejan.",
  linesTitle: "Messatges e uets",
  revealedOne: "Que se revèle 1 messatge.",
  revealedMany: "Que se revèlen {n} messatges.",
  privateOne: "1 posicion non se revèle cap.",
  privateMany: "{n} posicions non se revèlen cap.",
  showText: "Mostrar es messatges revelats",
  hideText: "Amagar es messatges revelats",
  position: "Posicion {n}",
  revealed: "Messatge revelat",
  hiddenUntilShown: "Messatge revelat (tèxte amagat)",
  gapOne: "Posicion {from}: non revelada",
  gapMany: "Posicions {from} a {to}: non revelades",
  noticesTitle: "Qué vò díder e qué non",
  scope:
    "Valid que vò díder qu'eth fichèr ei coerent damb çò que se signèc. Non ei cap un certificat d'autenticitat de WhatsApp: non acredite cap qui escriuec es messatges, era identitat d'arrés, es dates, era origina ne qu'eth chat sigue complet.",
  gaps: "Es uets que son messatges que qui envie a decidit de non revelar. Non se pòt cap saber qué diden.",
  padding:
    "Format 2: eth nombre de posicions qu'ei ua mesura fixa e ua posicion non revelada que pòt èster farciment sense messatge. Non indique cap guaires messatges a era convèrsa.",
  errors: {
    E_USAGE:
      "Entà comprovar ua ampliacion que cau es dus fichèrs: era peticion e era ampliacion.",
    E_READ: "Non s'a pogut liéger eth fichèr. Torna-lo a triar.",
    E_SIZE: "Eth fichèr qu'ei uet o ei massa gran entà èster un recebut.",
    E_ENCODING: "Eth fichèr non ei cap tèxte valid. Que pòt èster damnatjat.",
    E_JSON:
      "Eth fichèr non a cap eth format d'un recebut. Que pòt èster damnatjat.",
    E_SCHEMA:
      "Eth fichèr non a cap era estructura d'un recebut de SealedLines o ei d'ua version qu'aguesta pagina non coneish.",
    E_KIND:
      "Eth fichèr non ei cap deth tipe demorat en aguest lòc. Compròva qu'as metut cada fichèr en sòn lòc.",
    E_KEY: "Era clau publica que pòrte eth fichèr non ei cap valida.",
    E_OUTER_SIGNATURE:
      "Era signatura deth liurament non ei cap corrècta: eth fichèr s'a modificat o ei damnatjat.",
    E_RECEIPT_SIGNATURE:
      "Era signatura deth recebut non ei cap corrècta: eth fichèr s'a modificat o ei damnatjat.",
    E_PROFILE: "Eth contengut signat non complís cap es règles deth format.",
    E_RECEIPT_ID:
      "Era referéncia declarada non correspon cap ath recebut que conten.",
    E_SD_JWT:
      "Çò revelat non correspon cap a çò signat: eth fichèr s'a modificat.",
    E_DISCLOSURE: "Un messatge revelat non ei cap valid o ei repetit.",
    E_POSITION:
      "Es posicions declarades non coincidissen cap damb es revelades, o era peticion demane ua posicion que ja ère revelada.",
    E_CHAIN: "Era peticion o era ampliacion que pertanhen a un aute recebut.",
    E_REQUEST_MISMATCH: "Era ampliacion non respon cap ad aguesta peticion.",
    E_RECEIPT_MISMATCH:
      "Era referéncia deth recebut non coincidís cap damb era qu'as escrit. Que pòt non èster eth recebut que demoraues.",
    E_SCHEMAS_UNAVAILABLE:
      "Aguesta pagina qu'ei incompleta. Torna-la a descargar.",
    E_DEPENDENCIES: "Aguesta pagina qu'ei incompleta. Torna-la a descargar.",
    E_INTERNAL: "Que i a agut ua errada inesperada ena pagina.",
  },
};

export default ocAranes;
